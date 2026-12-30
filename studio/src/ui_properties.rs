//! The settings of a project that say how it runs.

use super::*;
use openguitest_studio::properties::Group;

/// Its name here, its unit and what it does.
fn about(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "Playback_Runtime_AutoWaitTimeout" => (t!("Longest wait"), "ms", t!("The longest wait for a window or a control to appear")),
        "Playback_Runtime_DelayBetweenEvents" => (t!("Pause between actions"), "ms", t!("The wait after each click, key or change of a window")),
        "Playback_ErrHandling_OnError" => (t!("When a step fails"), "", t!("What is done with the rest of the test and of the project")),
        "Playback_ErrHandling_OnObjectRecognitionError" => (t!("When an object is not found"), "", t!("The same, if an object does not appear. For now, what \"When a step fails\" says is done")),
        "Playback_UnexpectedWndHandling_IgnoreUnexpectedWindow" => (t!("Ignore an unexpected window"), "", t!("If not checked, when a modal window prevents an action it is an error and, if the run does not have to stop, it is closed")),
        "Playback_UnexpectedWndHandling_StopExecution" => (t!("Stop if an unexpected window appears"), "", t!("Stops running instead of going on after closing it")),
        "Playback_OverlappingWindow_IgnoreOverlappingWindow" => (t!("Ignore a window that covers another one"), "", t!("If not checked, when something covers the place to be clicked it is an error and the run stops")),
        openguitest_studio::properties::EXAMPLES_ARE_TESTS => (t!("Each example is a test"), "", t!("In the summary, instead of one for the whole scenario")),
        openguitest_studio::properties::STOP_OUTLINE => (t!("An example that fails stops the others"), "", t!("When the project stops the test with an error. If not checked, the next examples run all the same")),
        _ => ("", "", ""),
    }
}

const GROUPS: [(Group, &str); 5] = [(Group::Runtime, n!("During the run")), (Group::Errors, n!("If something fails")), (Group::Unexpected, n!("Unexpected windows")), (Group::Overlapping, n!("Windows that cover others")), (Group::Scenarios, "Scenarios")];

impl Studio {
    pub(super) fn properties_view(&mut self, ui: &mut Ui, p: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let (name, file) = (project.name.clone(), project.path.clone());
        let list: Vec<_> = project.properties.iter().enumerate().map(|(i, p)| (i, p.known, p.field.format, p.field.value == "True")).collect();
        let locked = self.session.locked(&file);
        heading(ui, icon::PROJECT, look().warn, &name, self.session.is_modified(&file), "", |_| {});
        ui.label(RichText::new(t!("How this project runs")).small().color(look().dim));
        ScrollArea::vertical().id_salt("properties").auto_shrink(false).show(ui, |ui| {
            if list.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(t!("This project has no settings")).color(look().dim));
            }
            for (group, title) in GROUPS {
                if !list.iter().any(|x| x.1.group == group) {
                    continue;
                }
                ui.add_space(14.0);
                ui.label(RichText::new(t!(title)).font(FontId::new(14.0, theme::bold())).color(look().strong));
                ui.separator();
                for (i, known, format, on) in list.iter().filter(|x| x.1.group == group) {
                    let (title, unit, what) = about(known.id);
                    let place = Place::Property(file.clone(), *i);
                    ui.horizontal(|ui| {
                        ui.set_min_height(44.0);
                        ui.allocate_ui_with_layout(egui::vec2(330.0, 40.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(330.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(title).color(look().text));
                            ui.label(RichText::new(known.name).small().color(look().faint));
                        });
                        ui.allocate_ui_with_layout(egui::vec2(230.0, 40.0), Layout::left_to_right(Align::Center), |ui| {
                            ui.set_width(230.0);
                            if *format == Format::Bool {
                                let mut now = *on;
                                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.0, look().faint);
                                if ui.add_enabled(!locked, egui::Checkbox::without_text(&mut now)).changed() && self.set_aside() {
                                    if let Err(e) = self.set(&place, if now { "True" } else { "False" }) {
                                        self.message = Some((false, e));
                                    }
                                }
                            } else {
                                self.input(ui, &place, if unit.is_empty() { 210.0 } else { 90.0 });
                                ui.label(RichText::new(unit).color(look().dim));
                            }
                        });
                        ui.label(RichText::new(what).color(look().dim));
                    });
                }
            }
        });
    }
}
