//! Files and XML documents that others are compared with: their names, where they are, who uses them and how they are compared.

use super::*;
use openguitest_studio::{regions, xmls};
use openguitest_studio::session::Use;

/// Who uses each file, as the session was then.
#[derive(Default)]
pub(super) struct StoredFiles {
    uses: Option<(PathBuf, u64, Vec<Vec<Use>>)>,
    /// The one that is chosen in the tree has to be seen.
    follow: bool,
    /// The line of a file that has to be seen.
    pub(super) go: Option<(PathBuf, usize)>,
    /// The one whose content is seen.
    pub(super) seen: Option<document_ui::Seen>,
    /// The texts of the PDF that are open, of the same moment.
    texts: (u64, HashMap<PathBuf, Option<openguitest_studio::pdf::Content>>),
}

impl Studio {
    /// Shows one of the pictures, files or documents, that has been chosen in the tree.
    pub(super) fn see_stored(&mut self, p: usize, e: usize, i: usize) {
        let Some(extra) = self.projects().get(p).and_then(|x| x.extras.get(e)) else { return };
        let (list, kind) = (extra.path.clone(), extra.kind);
        if kind == suite::ExtraKind::Scenarios {
            // In its tab.
            self.stored.follow = true;
            if self.chosen != Some(Chosen::Extra(p, e)) || self.stored_at != Some((p, e, i)) {
                self.going = Some((p, e, i));
                self.choose(Chosen::Extra(p, e));
            }
            return;
        }
        self.stored_at = Some((p, e, i));
        self.stored.follow = true;
        if kind == suite::ExtraKind::Regions {
            self.regions.see(list, i);
        }
        if kind == suite::ExtraKind::Images {
            self.images.see(i);
        }
    }

    pub(super) fn files_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        // With room, the others stay beside the one that is seen, to go from one to another.
        const LIST: f32 = 230.0;
        let names: Vec<String> = self.projects().get(p).and_then(|x| x.extras.get(e)).map(|x| x.entries.iter().map(|n| n.name.clone()).collect()).unwrap_or_default();
        let now = self.stored_at.filter(|s| (s.0, s.1) == (p, e) && s.2 < names.len()).map(|s| s.2);
        let area = ui.available_rect_before_wrap();
        let Some(now) = now.filter(|_| names.len() > 1 && area.width() > 820.0) else { return self.files_inside(ui, p, e) };
        let middle = area.left() + LIST;
        let mut see = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(area.min, egui::pos2(middle - 10.0, area.bottom()))), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let follow = std::mem::take(&mut self.stored.follow);
            ScrollArea::vertical().id_salt(("file list", p, e)).auto_shrink(false).show_rows(ui, ROW, names.len(), |ui, range| {
                if follow {
                    theme::show_row(ui, now, range.start);
                }
                for i in range {
                    let mut line = Line::default();
                    line.plain(&names[i], look().text);
                    if theme::row(ui, Row { selected: i == now, tight: true, ..Row::flat(icon::PAGE, look().accent, line) }).response.on_hover_text(&names[i]).clicked() && i != now {
                        see = Some(i);
                    }
                }
            });
        });
        ui.painter().vline(middle - 5.0, area.y_range(), egui::Stroke::new(1.0, look().line));
        ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(middle + 5.0, area.top()), area.max)), |ui| self.files_inside(ui, p, e));
        // What is half typed goes before.
        if let Some(i) = see.filter(|_| self.commit_document() && self.set_aside()) {
            self.see_stored(p, e, i);
        }
    }

    fn files_inside(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(extra) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)?.extras.get(e)) else { return };
        let (list, xml) = (extra.path.clone(), extra.kind == suite::ExtraKind::Xml);
        let all: Vec<(String, PathBuf)> = extra.entries.iter().map(|x| (x.name.clone(), x.file.clone().map(|f| if xml { xmls::document(&f) } else { f }).unwrap_or_default())).collect();
        let (locked, modified, version) = (self.session.locked(&list), self.session.is_modified(&list), self.session.version);
        if self.stored.uses.as_ref().is_none_or(|u| u.0 != list || u.1 != version) {
            self.stored.uses = Some((list.clone(), version, {
                let names = all.iter().map(|x| x.0.as_str()).collect::<Vec<_>>();
                if xml { self.session.uses_of_xmls(p, &names) } else { self.session.uses_of_files(p, &names) }
            }));
        }
        if self.stored.texts.0 != version {
            self.stored.texts = (version, HashMap::new());
        }
        let uses = self.stored.uses.as_ref().map(|u| u.2.clone()).unwrap_or_default();
        let about = plan_ui::count(all.len(), t!("file"), t!("files"));
        heading(ui, if xml { icon::CODE } else { icon::PAGE }, look().accent, if xml { "XML" } else { "Files" }, modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Files to compare others with")));
        });
        // One of them, with what it has; or all of them, to see who uses each one.
        let only = self.stored_at.filter(|s| (s.0, s.1) == (p, e) && s.2 < all.len()).map(|s| s.2);
        let (mut add, mut remove, mut go, mut change, mut ignore) = (false, None, None, None, None);
        let mut replace: Option<usize> = None;
        if only.is_some() {
            if ui.add(theme::button(icon::LEFT, t!("All of them"))).clicked() {
                self.stored_at = None;
            }
            ui.add_space(6.0);
        }
        let (mut add_pdf, mut see) = (false, None);
        if !locked && only.is_none() {
            ui.horizontal(|ui| {
                add = ui.add(theme::button(icon::ADD, if xml { t!("Add an XML document…") } else { t!("Add a file…") })).on_hover_text(t!("Copies it next to the others and puts it in the list")).clicked();
                add_pdf = !xml && ui.add(theme::button(icon::ADD, t!("Add the text of a PDF…"))).on_hover_text(t!("For the PDF Checkpoint: only its text is kept")).clicked();
            });
            ui.add_space(6.0);
        }
        // With one, what it has goes below. The text of a PDF is already seen by its parts.
        let parts = only.and_then(|i| all.get(i)).is_some_and(|(_, f)| suite::has_extension(f, "json") && self.session.pdf_text(f).is_some());
        let most = if only.is_some() && !parts { ui.available_height() * 0.45 } else { f32::INFINITY };
        ScrollArea::vertical().id_salt(("files", &list, only)).auto_shrink([false, only.is_some()]).max_height(most).show(ui, |ui| {
            if all.is_empty() {
                ui.label(RichText::new(t!("This project has no files")).color(look().dim));
            }
            for (i, (name, file)) in all.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
                let there = file.is_file();
                let seen = self.stored_at == Some((p, e, i));
                let border = if seen && only.is_none() { egui::Stroke::new(1.5, look().accent) } else { egui::Stroke::NONE };
                // All the card leads to what it has. It is below what is in it, that has its own clicks: that is why it has to be before, where it was painted.
                let back = ui.scope_id().with(("card", i));
                if let Some(rect) = ui.data(|d| d.get_temp::<egui::Rect>(back)).filter(|_| only.is_none() && there)
                    && ui.interact(rect, back.with("click"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    see = Some(i);
                }
                let card = Frame::new().fill(look().panel).stroke(border).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::symbol(if there { icon::PAGE } else { icon::WARNING }, 14.0, if there { look().accent } else { look().warn }));
                        self.input(ui, &Place::App(list.clone(), i, regions::NAME), 320.0);
                        if only.is_none() && theme::tool(ui, icon::LOOK, t!("See what it has"), "", there) {
                            see = Some(i);
                        }
                        if theme::tool(ui, icon::OPEN, t!("Open the file"), "", there) {
                            run_ui::open_outside(file);
                        }
                        if theme::tool(ui, icon::FOLDER, t!("See the folder"), "", there) {
                            run_ui::show_in_folder(file);
                        }
                        if theme::tool(ui, icon::REPEAT, t!("Put another file in its place…"), "", true) {
                            replace = Some(i);
                        }
                        if !locked && theme::tool(ui, icon::DELETE, t!("Remove it from the list"), "", true) {
                            remove = Some(i);
                        }
                    });
                    let path = file.display().to_string();
                    let r = ui.add(egui::Label::new(RichText::new(if there { path.clone() } else { tf!("The file {} is missing", path) }).monospace().small().color(if there { look().dim } else { look().warn })).truncate().sense(egui::Sense::click())).on_hover_text(&path);
                    if only.is_none() && there && r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        see = Some(i);
                    }
                    if xml {
                        let checkpoint = file.with_extension("tcXmlCheckpoint");
                        let options = self.session.xml_options(&checkpoint);
                        ui.horizontal_wrapped(|ui| {
                            // What makes the log longer is not followed here.
                            for (n, text) in [t!("In any order"), t!("Without attributes"), t!("Without namespace declarations"), t!("Without prefixes"), t!("Only a part of the other one")].into_iter().enumerate() {
                                let Some(o) = options.get(n) else { continue };
                                let mut on = o.value == "True";
                                if ui.add_enabled(o.editable() && !self.session.locked(&checkpoint), theme::Check::new(&mut on, text)).changed() {
                                    change = Some((checkpoint.clone(), n, on));
                                }
                            }
                        });
                    }
                    if there && suite::has_extension(file, "json") {
                        let session = &self.session;
                        if let Some(content) = self.stored.texts.1.entry(file.clone()).or_insert_with(|| session.pdf_text(file)) {
                            let hidden = content.entries.iter().filter(|e| e.ignored).count();
                            let title = tf!("Text of a PDF: {}, {} not compared", plan_ui::count(content.entries.len(), t!("part"), t!("parts")), hidden);
                            egui::CollapsingHeader::new(RichText::new(title).color(look().dim)).id_salt(("pdf", file, only)).default_open(only.is_some()).show(ui, |ui| {
                                let locked = session.locked(file);
                                for (n, e) in content.entries.iter().enumerate() {
                                    let mut on = !e.ignored;
                                    let text = RichText::new(&e.text).color(if on { look().text } else { look().off });
                                    ui.horizontal(|ui| {
                                        if ui.add_enabled(!locked, theme::Check::new(&mut on, text)).on_hover_text(t!("If not checked, it may be another one")).changed() {
                                            ignore = Some((file.clone(), n, !on));
                                        }
                                        ui.label(RichText::new(tf!("page {}, ({}, {})", e.page, e.x, e.y)).small().color(look().faint));
                                    });
                                }
                            });
                        }
                    }
                    let users = uses.get(i).map(Vec::as_slice).unwrap_or_default();
                    if users.is_empty() {
                        ui.label(RichText::new(tf!("Nobody in this project: no step or script names {name}"; name = name)).small().color(look().faint));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for u in users {
                            if ui.link(RichText::new(&u.name).small()).on_hover_text(t!("Go there")).clicked() {
                                go = Some(u.clone());
                            }
                        }
                    });
                });
                ui.data_mut(|d| d.insert_temp(ui.scope_id().with(("card", i)), card.response.rect));
                if seen && std::mem::take(&mut self.stored.follow) && only.is_none() {
                    card.response.scroll_to_me(Some(Align::Center));
                }
                if only.is_none() {
                    ui.add_space(6.0);
                }
            }
        });
        if let Some((_, file)) = only.and_then(|i| all.get(i)).filter(|_| !parts) {
            ui.add_space(8.0);
            self.document_view(ui, file);
        }
        if let Some(i) = see {
            self.see_stored(p, e, i);
        }
        if !(add || add_pdf || replace.is_some() || ignore.is_some() || remove.is_some() || go.is_some() || change.is_some()) || !self.set_aside() {
            return;
        }
        self.message = None;
        let done = if let Some((checkpoint, option, on)) = change {
            self.session.set_xml_option(&checkpoint, option, on)
        } else if let Some((file, n, on)) = ignore {
            self.session.ignore_text(&file, n, on)
        } else if let Some(i) = replace {
            let ending = if xml { "xml".into() } else { all[i].1.extension().map_or("*".into(), |e| e.to_string_lossy().into_owned()) };
            match files::choose_existing(t!("The file that takes its place"), &[(&ending.to_uppercase(), &ending)], self.session.home().as_deref()).into_iter().next() {
                Some(f) => self.session.replace_stored(&list, i, &f).map(|()| self.message = Some((true, tf!("{} has the new file. The old one is in the Recycle Bin", all[i].0)))),
                None => Ok(()),
            }
        } else if add_pdf {
            match files::choose_pdf(t!("PDF whose text is right"), self.session.home().as_deref()) {
                Some(f) => self.session.add_pdf(p, &f).map(|(_, name)| self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)))),
                None => Ok(()),
            }
        } else if add && xml {
            match files::choose_existing(t!("Add an XML document"), &[("XML", "xml")], self.session.home().as_deref()).into_iter().next() {
                Some(f) => self.session.add_xml(p, &f).map(|(_, name)| self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)))),
                None => Ok(()),
            }
        } else if add {
            match files::choose_any(t!("Add a file"), self.session.home().as_deref()) {
                Some(f) => self.session.add_file(p, &f).map(|(_, name)| self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)))),
                None => Ok(()),
            }
        } else if let Some(i) = remove {
            self.ask_to_remove(Node::Stored(p, e, i));
            Ok(())
        } else {
            go.iter().for_each(|u| self.go_to_use(u));
            Ok(())
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }
}
