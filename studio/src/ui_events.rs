//! Events of a project: the test or the routine that answers each one.

use super::*;
use eframe::egui::{Rect, Stroke, pos2, vec2};
use openguitest_studio::events::{self, Control, Known};
use openguitest_studio::session::answers::{By, by_routine, by_test};

/// What was read of a project, as the session was then.
#[derive(Default)]
pub(super) struct Answers {
    read: Option<(PathBuf, u64, Vec<Control>, Vec<openguitest_studio::steps::Routine>)>,
    /// The window with those that can be added.
    adding: Option<AddingEvents>,
}

struct AddingEvents {
    project: usize,
    search: String,
    marked: Vec<&'static str>,
    fresh: bool,
}

impl Answers {
    pub(super) fn is_asking(&self) -> bool {
        self.adding.is_some()
    }
}

enum Do {
    By(By),
    New(usize),
    Nothing,
    Remove,
    See(usize),
    Open(String, String),
}

fn about(event: &str) -> &'static str {
    match event {
        "OnStartTest" => t!("A test of the plan begins"),
        "OnStopTest" => t!("A test of the plan ends, also when it fails"),
        "OnStartTestCase" => t!("A test case begins: a test of the plan, or aqTestCase.Begin"),
        "OnStopTestCase" => t!("A test case ends: its result and its first error are given"),
        "OnLogMessage" => t!("A message is going to be written in the log"),
        "OnLogEvent" => t!("Something done in the program is going to be written in the log"),
        "OnLogWarning" => t!("A warning is going to be written in the log"),
        "OnLogError" => t!("An error is going to be written in the log"),
        "OnLogCheckpoint" => t!("A check that has gone well is going to be written in the log"),
        "OnLogPicture" => t!("A picture is going to be put in the log"),
        "OnLogFile" => t!("A file is going to be put in the log"),
        "OnLogLink" => t!("A link is going to be put in the log"),
        "OnLogCreateNode" => t!("A folder of the log is going to be opened"),
        "OnLogCloseNode" => t!("A folder of the log is going to be closed"),
        "OnUnexpectedWindow" => t!("A window that nobody expected is in the way"),
        "OnOverlappingWindow" => t!("Another window covers the control that is needed"),
        "OnTimeout" => t!("The time of a test or of the project is over"),
        _ => "",
    }
}

impl Studio {
    /// `Events`, for a project that does not have it yet.
    pub(super) fn open_events(&mut self, p: usize) {
        self.message = None;
        if let Err(e) = self.rearrange(|s| s.session.create_events(p)) {
            self.message = Some((false, e));
            return;
        }
        if let Some(e) = self.projects().get(p).and_then(|x| x.extras.iter().position(|x| x.kind == suite::ExtraKind::Events)) {
            self.choose(Chosen::Extra(p, e));
        }
    }

    pub(super) fn ask_events(&mut self, p: usize) {
        self.answers.adding = Some(AddingEvents { project: p, search: String::new(), marked: vec![], fresh: true });
    }

    pub(super) fn events_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(list) = project.extras.get(e).map(|x| x.path.clone()) else { return };
        let (locked, modified, version) = (self.session.locked(&list), self.session.is_modified(&list), self.session.version);
        if self.answers.read.as_ref().is_none_or(|r| r.0 != list || r.1 != version) {
            self.answers.read = Some((list.clone(), version, self.session.events_of(project), self.session.catalog(project).routines));
        }
        let Some((_, _, controls, routines)) = &self.answers.read else { return };
        // Those of other things that TestComplete can have here are only shown.
        let names = events::names(controls);
        let count = plan_ui::count(names.len(), t!("event"), t!("events"));
        heading(ui, icon::ACT, look().accent, "Events", modified, &count, |ui| {
            beside(ui, &count, look().dim);
        });
        ui.label(RichText::new(t!("While the project runs, the test or the routine of each event is called when it happens. It can change what goes to the log, or keep it out")).color(look().dim));
        ui.add_space(8.0);
        let mut todo: Option<(String, Do)> = None;
        let mut add = false;
        if !locked {
            let left = events::EVENTS.iter().any(|k| !names.iter().any(|n| n.eq_ignore_ascii_case(k.name)));
            add = ui.add_enabled(left, theme::button(icon::ADD, t!("Add events…"))).on_disabled_hover_text(t!("All of them are already here")).clicked();
            ui.add_space(8.0);
        }
        // The columns: the event, when it happens and what answers it, with room at the end to take it out.
        let whole = ui.available_width() - 14.0;
        let (first, last) = ((whole * 0.24).clamp(150.0, 230.0), 34.0);
        let second = (whole - first - last) * 0.5;
        let starts = [10.0, first, first + second, whole - last];
        const HIGH: f32 = 38.0;
        let line = |ui: &mut Ui, high: f32| ui.allocate_exact_size(vec2(whole, high), egui::Sense::hover());
        let cell = |rect: Rect, i: usize| Rect::from_min_max(pos2(rect.left() + starts[i], rect.top()), pos2(rect.left() + starts.get(i + 1).map_or(whole, |x| x - 8.0), rect.bottom()));
        let inside = |ui: &mut Ui, rect: Rect, add: &mut dyn FnMut(&mut Ui)| {
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            add(&mut ui);
        };
        if names.is_empty() {
            ui.label(RichText::new(t!("There are no events yet. Add those that have to call a test or a routine")).color(look().dim));
        } else {
            // The same band as the other tables.
            let (rect, _) = line(ui, 22.0);
            ui.painter().rect_filled(rect, 0.0, look().raised);
            for (i, title) in [t!("Event"), t!("When it happens"), t!("What answers it")].into_iter().enumerate() {
                inside(ui, cell(rect, i), &mut |ui| drop(ui.label(RichText::new(title).small().color(look().dim))));
            }
            [first, first + second].into_iter().for_each(|x| { ui.painter().vline(rect.left() + x - 6.0, rect.y_range(), Stroke::new(1.0, look().line)); });
        }
        ScrollArea::vertical().id_salt(("events", &list)).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for name in names.iter().map(String::as_str) {
                let known = events::find(name);
                let all: Vec<(&Control, &events::Handler)> = controls.iter().flat_map(|c| c.handlers.iter().map(move |h| (c, h))).filter(|(_, h)| h.event.eq_ignore_ascii_case(name)).collect();
                // One more line for each other control that answers it too.
                let (rect, r) = line(ui, HIGH * all.len().max(1) as f32);
                if r.contains_pointer() {
                    ui.painter().rect_filled(rect, 4.0, look().hover);
                }
                ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look().line.gamma_multiply(0.5)));
                inside(ui, cell(rect, 0), &mut |ui| {
                    ui.label(RichText::new(name).color(look().strong));
                    if known.is_none_or(|k| !k.told) {
                        ui.label(theme::symbol(icon::WARNING, 13.0, look().warn)).on_hover_text(t!("It is not told yet when the suite is run without TestComplete"));
                    }
                });
                inside(ui, cell(rect, 1), &mut |ui| drop(ui.label(RichText::new(about(name)).small().color(look().dim)).on_hover_text(about(name))));
                let place = cell(rect, 2);
                for (i, (c, h)) in all.iter().enumerate() {
                    let part = Rect::from_min_size(pos2(place.left(), place.top() + HIGH * i as f32), vec2(place.width(), HIGH));
                    inside(ui, part, &mut |ui| {
                        // Only the one that would be changed: the first.
                        if let Some(known) = known.filter(|_| !locked && i == 0) {
                            ui.menu_button(theme::symbol(icon::EDIT, 13.0, look().text), |ui| {
                                if let Some(d) = choices(ui, project, routines, known, true) {
                                    todo = Some((name.into(), d));
                                    ui.close();
                                }
                            }).response.on_hover_text(t!("Change what answers it"));
                        }
                        let there = self.session.answers(project, h, routines);
                        let (symbol, shade, text, to) = match project.target_of(&h.moniker) {
                            Some(suite::Target::Keyword(k)) => (icon::TEST, look().accent, k.name.clone(), project.keywords.iter().position(|x| x.key == k.key).map(Do::See)),
                            Some(suite::Target::Routine(s, r)) => (icon::CODE, look().violet, format!("{}.{r}", s.name), Some(Do::Open(s.name.clone(), r.into()))),
                            Some(suite::Target::Tags(_) | suite::Target::Scenarios(..)) | None => (icon::WARNING, look().warn, h.name.clone(), None),
                        };
                        ui.label(theme::symbol(if there { symbol } else { icon::WARNING }, 13.0, if there { shade } else { look().warn }));
                        if there {
                            if ui.link(&text).on_hover_text(tf!("Go to {}", text)).clicked() {
                                todo = to.map(|t| (name.into(), t));
                            }
                        } else {
                            ui.label(RichText::new(tf!("{text} is no longer in the project"; text = text)).color(look().warn));
                        }
                        if controls.len() > 1 {
                            ui.label(RichText::new(&c.name).small().color(look().faint));
                        }
                    });
                }
                if all.is_empty() {
                    inside(ui, place, &mut |ui| match known.filter(|_| !locked) {
                        Some(known) => drop(ui.menu_button(t!("Answer it with…"), |ui| {
                            if let Some(d) = choices(ui, project, routines, known, false) {
                                todo = Some((name.into(), d));
                                ui.close();
                            }
                        })),
                        None => drop(ui.label(RichText::new(t!("Nobody answers it")).color(look().faint))),
                    });
                }
                if !locked {
                    inside(ui, Rect::from_min_size(cell(rect, 3).min, vec2(last, HIGH)), &mut |ui| {
                        if theme::tool(ui, icon::DELETE, &tf!("Take {} out", name), "", true) {
                            todo = Some((name.into(), Do::Remove));
                        }
                    });
                }
            }
        });
        if add && self.set_aside() {
            self.ask_events(p);
            return;
        }
        let Some((event, what)) = todo.filter(|_| self.set_aside()) else { return };
        self.message = None;
        let done = match what {
            Do::By(by) => self.session.answer(p, &event, Some(&by)),
            Do::Nothing => self.session.answer(p, &event, None),
            Do::Remove => {
                let at = self.projects()[p].extras.get(e).and_then(|x| x.entries.iter().position(|n| n.name.eq_ignore_ascii_case(&event)));
                if let Some(i) = at {
                    self.ask_to_remove(Node::Stored(p, e, i));
                }
                Ok(())
            }
            Do::New(script) => {
                let unit = self.projects()[p].scripts[script].name.clone();
                // Straight to it: it has nothing inside yet.
                self.session.answer_with_new(p, &event, script).map(|name| self.open_routine(p, &unit, &name))
            }
            Do::Open(unit, routine) => {
                self.open_routine(p, &unit, &routine);
                Ok(())
            }
            Do::See(test) => {
                self.choose(Chosen::Keyword(p, test));
                Ok(())
            }
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }
}

impl Studio {
    /// The events that the project does not have yet, with what each one is, to mark one or several.
    pub(super) fn add_events_window(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.answers.adding.take() else { return };
        let Some(project) = self.projects().get(a.project) else { return };
        let has: Vec<String> = self.session.events_of(project).into_iter().flat_map(|c| c.events).collect();
        let title = tf!("Add events to {}", project.name);
        let (mut accept, mut cancel, mut one) = (false, false, None);
        let head = dialog_ui::Head { icon: icon::ACT, shade: look().accent, title: &title, about: t!("Mark those that have to call a test or a routine. Which one is chosen afterwards, in the table") };
        let (_, leave) = dialog_ui::dialog(ctx, "add events", 860.0, head, |ui| {
            let r = ui.add(TextEdit::singleline(&mut a.search).hint_text(t!("Search by name or by what happens")).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            if std::mem::take(&mut a.fresh) {
                r.request_focus();
            }
            ui.add_space(6.0);
            let words: Vec<String> = folded(&a.search).split_whitespace().map(Into::into).collect();
            let free: Vec<&Known> = events::EVENTS.iter().filter(|k| !has.iter().any(|h| h.eq_ignore_ascii_case(k.name))).filter(|k| {
                let text = folded(&format!("{} {}", k.name, about(k.name)));
                words.iter().all(|w| text.contains(w))
            }).collect();
            // The same height with a few as with all of them, so that nothing moves while searching.
            let high = (ctx.content_rect().height() - 300.0).clamp(150.0, theme::ROW * events::EVENTS.len() as f32);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().id_salt("free events").max_height(high).min_scrolled_height(high).auto_shrink([false, false]).show(ui, |ui| {
                    if free.is_empty() {
                        ui.label(RichText::new(t!("None is like that")).color(look().dim));
                    }
                    for k in free {
                        let on = a.marked.contains(&k.name);
                        let mut line = Line::default();
                        line.plain(k.name, look().text);
                        let mut more = Line::default();
                        more.small(about(k.name), look().dim);
                        let mut hint = format!("{}\n{}", about(k.name), given(k));
                        if !k.told {
                            hint = format!("{hint}\n{}", t!("It is not told yet when the suite is run without TestComplete"));
                        }
                        let (symbol, shade) = if k.told { (icon::ACT, look().accent) } else { (icon::WARNING, look().warn) };
                        let done = theme::row(ui, Row { check: Some(on), selected: on, cells: vec![(245.0, more)], ..Row::flat(symbol, shade, line) });
                        let r = done.response.on_hover_text(hint);
                        if r.double_clicked() {
                            one = Some(k.name);
                        } else if r.clicked() || done.check_clicked {
                            if on { a.marked.retain(|m| *m != k.name) } else { a.marked.push(k.name) }
                        }
                    }
                });
            });
            let marked = a.marked.len();
            dialog_ui::foot(ui, |_| {}, |ui| {
                let text = if marked > 1 { tf!("Add {}", marked) } else { t!("Add").to_string() };
                accept = ui.add_enabled(marked > 0, dialog_ui::main(&text)).clicked() || marked > 0 && ui.input(|i| i.key_pressed(Key::Enter));
                cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if let Some(k) = one.filter(|k| !a.marked.contains(k)) {
            a.marked.push(k);
        }
        if accept || one.is_some() {
            // In the order of the list, and not in that of the clicks.
            let all: Vec<&str> = events::EVENTS.iter().map(|k| k.name).filter(|n| a.marked.contains(n)).collect();
            self.message = self.session.add_events(a.project, &all).err().map(|e| (false, e));
        } else if !cancel && !leave {
            self.answers.adding = Some(a);
        }
    }
}

fn given(event: &Known) -> String {
    tf!("It is given {}", if event.parameters.is_empty() { "Sender".into() } else { format!("Sender, {}", event.parameters.replace(';', ",")) })
}

/// What can answer an event: what the project has, or something new.
fn choices(ui: &mut Ui, project: &Project, routines: &[openguitest_studio::steps::Routine], event: &Known, answered: bool) -> Option<Do> {
    let mut out = None;
    let long = |ui: &mut Ui, inside: &mut dyn FnMut(&mut Ui)| {
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| inside(ui));
    };
    ui.label(RichText::new(given(event)).small().color(look().dim));
    ui.add_enabled_ui(!project.scripts.is_empty(), |ui| {
        ui.menu_button(t!("A new routine in"), |ui| long(ui, &mut |ui| {
            for (i, s) in project.scripts.iter().enumerate() {
                if ui.button(&s.name).clicked() {
                    out = Some(Do::New(i));
                }
            }
        }));
    });
    ui.add_enabled_ui(!project.keywords.is_empty(), |ui| {
        ui.menu_button(t!("A test"), |ui| long(ui, &mut |ui| {
            for k in &project.keywords {
                if ui.button(&k.name).clicked() {
                    out = Some(Do::By(by_test(k)));
                }
            }
        }));
    });
    let having: Vec<&suite::Listed> = project.scripts.iter().filter(|s| routines.iter().any(|r| r.unit.eq_ignore_ascii_case(&s.name))).collect();
    ui.add_enabled_ui(!having.is_empty(), |ui| {
        ui.menu_button(t!("A routine"), |ui| long(ui, &mut |ui| {
            for s in &having {
                ui.menu_button(&s.name, |ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for r in routines.iter().filter(|r| r.unit.eq_ignore_ascii_case(&s.name)) {
                        if ui.button(&r.name).clicked() {
                            out = Some(Do::By(by_routine(s, &r.name)));
                        }
                    }
                }));
            }
        }));
    });
    if answered {
        ui.separator();
        if ui.button(t!("Nothing: do not answer it")).clicked() {
            out = Some(Do::Nothing);
        }
    }
    out
}
