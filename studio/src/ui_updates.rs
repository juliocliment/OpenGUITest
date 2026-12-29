//! Later versions: once a day, unless the settings say no, and when it is asked for in the window of the program. It only says it.

use super::*;
use openguitest_studio::updates::{self, Answer};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub(super) struct Updates {
    work: Option<Receiver<Answer>>,
    /// What was said since the program is open.
    answer: Option<Answer>,
    /// It was asked by hand, or when the program was opened: a later version opens its window.
    shows: bool,
    /// It has already been looked at whether it had to be asked when it was opened.
    begun: bool,
    /// Another one in the tests, that do not go out.
    pub ask: fn(bool) -> Answer,
    /// The version of this program. Another one in the tests.
    pub own: &'static str,
}

impl Default for Updates {
    fn default() -> Updates {
        Updates { work: None, answer: None, shows: false, begun: false, ask: if cfg!(test) { |_| Answer::Nothing } else { updates::ask }, own: env!("OPENGUITEST_VERSION") }
    }
}

impl Studio {
    /// By hand: it is asked now, whatever has been known before, and its window says it.
    pub(super) fn look_for_updates(&mut self, ctx: &egui::Context) {
        if self.updates.work.is_none() {
            self.ask_updates(ctx);
        }
        self.menus.help = Some(menu_ui::Help::Updates);
    }

    fn ask_updates(&mut self, ctx: &egui::Context) {
        // A release is only compared with the others, and one of develop with those of develop.
        let ((send, receive), ctx, ask, develop) = (channel(), ctx.clone(), self.updates.ask, updates::is_of_develop(self.updates.own));
        std::thread::spawn(move || {
            let _ = send.send(ask(develop));
            ctx.request_repaint();
        });
        self.updates.work = Some(receive);
    }

    /// Every frame.
    pub(super) fn follow_updates(&mut self, ctx: &egui::Context) {
        let opening = !std::mem::replace(&mut self.updates.begun, true);
        if self.recent.updates && self.updates.work.is_none() && self.recent.checked != Some(updates::today()) {
            // Written before knowing the answer: without a network, it is not tried again until tomorrow.
            self.recent.checked = Some(updates::today());
            self.recent.save();
            // With the program open since yesterday, a window would be in the way of what is being done.
            self.updates.shows = opening && !self.recent.no_update_window;
            self.ask_updates(ctx);
        }
        let answer = match self.updates.work.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(a)) => a,
            Some(Err(TryRecvError::Disconnected)) => Answer::Failed(t!("the answer is not understood").into()),
        };
        self.updates.work = None;
        if let Answer::Version(v, _) = &answer {
            self.recent.newest = Some(v.clone()).filter(|v| updates::is_later(v, self.updates.own));
            self.recent.save();
        }
        if std::mem::take(&mut self.updates.shows) && matches!(&answer, Answer::Version(v, _) if updates::is_later(v, self.updates.own)) {
            self.menus.help = Some(menu_ui::Help::Updates);
        }
        self.updates.answer = Some(answer);
    }

    /// The later version that is known, also from another day.
    fn newest(&self) -> Option<String> {
        // What one of develop has found is not for a release that is opened later, nor the other way.
        let own = self.updates.own;
        self.recent.newest.clone().filter(|v| updates::is_later(v, own) && updates::is_of_develop(own) == updates::is_of_develop(v))
    }

    /// At the right of the bar at the bottom, when there is one, unless it is chosen not to be told.
    pub(super) fn update_notice(&self, ui: &mut Ui) {
        if let Some(v) = self.newest().filter(|_| self.recent.updates) {
            version_link(ui, &v);
            ui.label(theme::symbol(icon::DOWNLOAD, 13.0, look().accent));
            ui.add_space(8.0);
        }
    }

    /// In the window of the program.
    pub(super) fn update_row(&mut self, ui: &mut Ui) {
        if self.updates.work.is_some() {
            ui.label(RichText::new(t!("Asking…")).color(look().dim));
        } else if let Some(v) = self.newest().filter(|_| !matches!(self.updates.answer, Some(Answer::Failed(_)))) {
            if ui.link(tf!("Version {} is available", v)).on_hover_text(t!("See what is new in it")).clicked() {
                self.look_for_updates(ui.ctx());
            }
        } else {
            let (text, shade) = match &self.updates.answer {
                None => {
                    if ui.link(t!("Check for updates")).on_hover_text(t!("Asks GitHub which one is the last version. Nothing is downloaded")).clicked() {
                        self.updates.shows = true;
                        self.ask_updates(ui.ctx());
                    }
                    return;
                }
                Some(Answer::Version(..)) => (t!("This is the last version").to_string(), look().good),
                Some(Answer::Nothing) => (t!("No version has been published yet").into(), look().dim),
                Some(Answer::Failed(e)) => (tf!("Not known: {}", e), look().bad),
            };
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(text).color(shade)).truncate());
                if theme::tool(ui, icon::REDO, t!("Check again"), "", true) {
                    self.updates.shows = true;
                    self.ask_updates(ui.ctx());
                }
            });
        }
    }
}

impl Studio {
    /// What `look_for_updates` has found.
    pub(super) fn updates_window(&mut self, ctx: &egui::Context) {
        let own = self.updates.own;
        let found = match &self.updates.answer {
            Some(Answer::Version(v, notes)) if self.updates.work.is_none() && updates::is_later(v, own) => Some((v.clone(), openguitest_studio::guide::notes(notes))),
            _ => None,
        };
        let head = dialog_ui::Head { icon: icon::DOWNLOAD, shade: look().accent, title: if found.is_some() { t!("There is a later version") } else { t!("Updates") }, about: "" };
        let (mut close, mut to) = (false, None);
        let (_, leave) = dialog_ui::dialog(ctx, "updates", if found.is_some() { 720.0 } else { 460.0 }, head, |ui| {
            egui::Grid::new("versions").num_columns(2).min_col_width(110.0).spacing([14.0, 9.0]).show(ui, |ui| {
                let mut row = |name: &str, what: &str, shade: Color32| {
                    ui.label(RichText::new(name).color(look().dim));
                    ui.add(egui::Label::new(RichText::new(what).color(shade)).selectable(true));
                    ui.end_row();
                };
                row(t!("This version"), own, look().text);
                if let Some((v, _)) = &found {
                    row(t!("The new one"), v, look().good);
                    let address = updates::page(v);
                    ui.label(RichText::new(t!("Download")).color(look().dim));
                    let link = egui::Label::new(RichText::new(&address).color(look().accent)).truncate().selectable(false).sense(egui::Sense::click());
                    if ui.add(link).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t!("Open in the browser")).clicked() {
                        run_ui::open_outside(Path::new(&address));
                    }
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            match &found {
                Some((_, notes)) => {
                    ui.label(RichText::new(t!("What is new")).font(FontId::new(14.0, theme::bold())).color(look().text)).on_hover_text(t!("It is only in English"));
                    ui.add_space(4.0);
                    Frame::new().fill(look().field).corner_radius(6.0).stroke(egui::Stroke::new(1.0, look().line)).inner_margin(Margin::same(12)).show(ui, |ui| {
                        ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 360.0).clamp(120.0, 420.0)).auto_shrink([false, true]).show(ui, |ui| {
                            ui.set_max_width(ui.available_width() - 14.0);
                            if notes.is_empty() {
                                ui.label(RichText::new(t!("Its page does not say anything")).color(look().dim));
                            }
                            guide_ui::paint(ui, notes, None, &mut to);
                        });
                    });
                }
                None => {
                    ui.horizontal(|ui| self.update_row(ui));
                }
            }
            dialog_ui::foot(ui, |ui| {
                if found.is_some() && ui.checkbox(&mut self.recent.no_update_window, t!("Do not show it again")).on_hover_text(t!("It will only be said at the bottom of the window. It can be changed in the settings")).changed() {
                    self.recent.save();
                }
            }, |ui| {
                close = ui.add(dialog_ui::main(t!("Close¦button"))).clicked();
                if let Some((v, _)) = &found && ui.add(theme::button(icon::DOWNLOAD, t!("Go to the download"))).clicked() {
                    run_ui::open_outside(Path::new(&updates::page(v)));
                }
            });
        });
        // The text comes from outside: only a page of the web is opened.
        if let Some(openguitest_studio::guide::To::Web(address)) = to.filter(|t| matches!(t, openguitest_studio::guide::To::Web(a) if a.starts_with("https://"))) {
            run_ui::open_outside(Path::new(&address));
        }
        if close || leave {
            self.menus.help = None;
        }
    }
}

fn version_link(ui: &mut Ui, version: &str) {
    if ui.link(tf!("Version {} is available", version)).on_hover_text(t!("See it in the browser")).clicked() {
        run_ui::open_outside(Path::new(&updates::page(version)));
    }
}
