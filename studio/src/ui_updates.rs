//! Later versions: once a day when it is chosen in the settings, and when it is asked for in the window of the program. It only says it.

use super::*;
use openguitest_studio::updates::{self, Answer};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub(super) struct Updates {
    work: Option<Receiver<Answer>>,
    /// What was said since the program is open.
    answer: Option<Answer>,
    /// Another one in the tests, that do not go out.
    pub ask: fn(bool) -> Answer,
    /// The version of this program. Another one in the tests.
    pub own: &'static str,
}

impl Default for Updates {
    fn default() -> Updates {
        Updates { work: None, answer: None, ask: updates::ask, own: env!("OPENGUITEST_VERSION") }
    }
}

impl Studio {
    fn ask_updates(&mut self, ctx: &egui::Context) {
        // A release is only compared with the others; one of develop, also with those of develop.
        let ((send, receive), ctx, ask, develop) = (channel(), ctx.clone(), self.updates.ask, updates::is_of_develop(self.updates.own));
        std::thread::spawn(move || {
            let _ = send.send(ask(develop));
            ctx.request_repaint();
        });
        self.updates.work = Some(receive);
    }

    /// Every frame.
    pub(super) fn follow_updates(&mut self, ctx: &egui::Context) {
        let today = || openguitest_studio::log::date(std::time::SystemTime::now()).chars().take(10).collect::<String>();
        if self.recent.updates && self.updates.work.is_none() && self.recent.checked != Some(today()) {
            // Written before knowing the answer: without a network, it is not tried again until tomorrow.
            self.recent.checked = Some(today());
            self.recent.save();
            self.ask_updates(ctx);
        }
        let answer = match self.updates.work.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(a)) => a,
            Some(Err(TryRecvError::Disconnected)) => Answer::Failed(t!("the answer is not understood").into()),
        };
        self.updates.work = None;
        if let Answer::Version(v) = &answer {
            self.recent.newest = Some(v.clone()).filter(|v| updates::is_later(v, self.updates.own));
            self.recent.save();
        }
        self.updates.answer = Some(answer);
    }

    /// The later version that is known, also from another day.
    fn newest(&self) -> Option<String> {
        // What one of develop has found is not for a release that is opened later.
        let own = self.updates.own;
        self.recent.newest.clone().filter(|v| updates::is_later(v, own) && (updates::is_of_develop(own) || !updates::is_of_develop(v)))
    }

    /// At the right of the menus, when there is one and it is chosen to be told.
    pub(super) fn update_notice(&self, ui: &mut Ui) {
        if let Some(v) = self.newest().filter(|_| self.recent.updates) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                version_link(ui, &v);
            });
        }
    }

    /// In the window of the program.
    pub(super) fn update_row(&mut self, ui: &mut Ui) {
        if self.updates.work.is_some() {
            ui.label(RichText::new(t!("Asking…")).color(look().dim));
        } else if let Some(v) = self.newest() {
            version_link(ui, &v);
        } else {
            let (text, shade) = match &self.updates.answer {
                None => {
                    if ui.link(t!("Check for updates")).on_hover_text(t!("Asks GitHub which one is the last version. Nothing is downloaded")).clicked() {
                        self.ask_updates(ui.ctx());
                    }
                    return;
                }
                Some(Answer::Version(_)) => (t!("This is the last version").to_string(), look().good),
                Some(Answer::Nothing) => (t!("No version has been published yet").into(), look().dim),
                Some(Answer::Failed(e)) => (tf!("Not known: {}", e), look().bad),
            };
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(text).color(shade)).truncate());
                if theme::tool(ui, icon::REDO, t!("Check again"), "", true) {
                    self.ask_updates(ui.ctx());
                }
            });
        }
    }
}

fn version_link(ui: &mut Ui, version: &str) {
    if ui.link(tf!("Version {} is available", version)).on_hover_text(t!("See it in the browser")).clicked() {
        run_ui::open_outside(Path::new(&updates::page(version)));
    }
}
