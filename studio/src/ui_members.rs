//! What an object of the open program has: its properties with their values, its methods and its picture. Also in a small window that is
//! always seen, to be used next to the program.

use super::*;

/// How the members are seen.
#[derive(Default)]
pub(super) struct Shown {
    methods: bool,
    /// Everything, and not only what is used in a test.
    all: bool,
    /// Groups that are folded.
    closed: HashSet<String>,
    parts: Vec<f32>,
}

/// Properties of the program that say how a control is, for who writes a test. TestComplete shows less.
const BASIC: [&str; 24] = [
    "Caption", "Checked", "Color", "Date", "Enabled", "Height", "Hint", "ItemIndex", "Items", "Left", "Lines", "MaxLength", "Parent", "Position", "ReadOnly", "RowCount", "ColCount",
    "Showing", "State", "Text", "Top", "Value", "Visible", "Width",
];

enum Item {
    /// Name of a group, and how many it has.
    Group(String, usize),
    /// Something that is said of the control: its name and its value.
    Said(&'static str, String),
    Member(usize),
}

fn copy(ui: &mut Ui, name: &str, text: &str) {
    if ui.button(name).clicked() {
        ui.ctx().copy_text(text.into());
        ui.close();
    }
}

impl Studio {
    /// The two ways of choosing a control with the mouse. Whether it is being done with the second one.
    pub(super) fn pointing_buttons(&mut self, ui: &mut Ui) -> bool {
        self.aim_button(ui, To::Inspector, t!("Drag"));
        let pointing = self.inspecting.pointing.is_some();
        if ui.add(theme::button(icon::POINTER, t!("Point")).selected(pointing)).on_hover_text(t!("Move the mouse over the application and press Ctrl on the control")).clicked() {
            self.inspecting.apart = ui.ctx().viewport_id() != egui::ViewportId::ROOT;
            self.inspecting.pointing = (!pointing).then(Instant::now);
            // Those pressed before do not count.
            let _ = (super::tapped(super::CTRL), super::tapped(super::ESC));
            if pointing { self.end_aim() } else { self.show_program(None) }
        }
        pointing
    }

    pub(super) fn picture_read(&mut self, object: u64, v: &serde_json::Value) {
        let read = inspect::picture(v).and_then(|p| runner::decode(&p)).map(|(w, h, p)| egui::ColorImage::from_rgba_unmultiplied([w, h], &p));
        // As it is, without softening it: small ones are seen much bigger.
        self.inspecting.picture = read.zip(self.inspecting.ctx.as_ref()).map(|(i, ctx)| (object, ctx.load_texture("control", i, egui::TextureOptions::NEAREST)));
    }

    /// The picture of the chosen control, in a height.
    fn control_picture(&self, ui: &mut Ui, height: f32) {
        let Some(Spot::Control(o)) = self.inspecting.chosen else { return };
        let Some((_, texture)) = self.inspecting.picture.as_ref().filter(|p| p.0 == o) else { return };
        let size = texture.resolution_vec2();
        let room = egui::vec2(ui.available_width(), height);
        let scale = ((room.x - 12.0) / size.x).min((room.y - 12.0) / size.y).clamp(0.05, 3.0);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(room.x, (size.y * scale + 12.0).min(height)), egui::Sense::click());
        ui.painter().rect_filled(rect, 4.0, look().raised);
        let place = egui::Rect::from_center_size(rect.center(), size * scale);
        ui.painter().image(texture.id(), place, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        r.on_hover_text(tf!("{}×{}, as it is seen now", size.x, size.y));
    }

    /// `Sys.Process('App').VCLObject('Form').VCLObject('Button')`, when all of them have a name.
    pub(super) fn full_name(&self, object: u64) -> Option<String> {
        let f = find(&self.inspecting.tree, object)?;
        let program = self.program_at(object).or(self.tested_program())?;
        let program = program.strip_suffix(".exe").unwrap_or(&program);
        let outside = f.control.mapped.is_some();
        let own = |n: &str, class: &str| mapping::Control { class: class.into(), name: n.into() };
        let one = |(n, class): (&&str, &&str)| if let Some(net) = own(n, class).in_net() { Some(format!(".{net}")) } else { match own(n, class).plain_class().strip_prefix("Window:") {
            None if own(n, class).in_java().is_some() => own(n, class).in_java().map(|j| format!(".{j}")),
            Some(class) => Some(format!(".Window('{class}', '{n}')")),
            // Those without a name are left out of what is written, except in Delphi, where there would be no way to get to it.
            None if n.is_empty() => outside.then(String::new),
            None => Some(format!(".{}('{n}')", if outside { "UIAObject" } else { "VCLObject" })),
        } };
        let all: Vec<String> = f.names.iter().zip(&f.classes).map(one).collect::<Option<_>>()?;
        Some(format!("Sys.Process('{program}'){}", all.concat()))
    }

    fn member_items(&self, object: u64, alias: Option<&str>, own: bool) -> Vec<Item> {
        let shown = &self.inspecting.shown;
        let wanted = self.inspecting.filter.trim().to_lowercase();
        // Looking for something, it is looked for in all of them.
        let all = shown.all || !wanted.is_empty();
        let fits = |name: &str, value: Option<&str>| wanted.is_empty() || name.to_lowercase().contains(&wanted) || value.is_some_and(|v| v.to_lowercase().contains(&wanted));
        let mut groups: Vec<(String, Vec<Item>)> = Vec::new();
        if !shown.methods && own {
            let mut said: Vec<(&'static str, String)> = Vec::new();
            said.extend(alias.map(|a| ("MappedName", a.to_string())));
            said.extend(self.full_name(object).map(|f| ("FullName", f)));
            if let Some(f) = find(&self.inspecting.tree, object) {
                said.extend([("ClassName", f.control.class.clone()), ("ObjectIdentifier", f.control.name.clone())]);
            }
            groups.push((t!("What it is called").into(), said.into_iter().filter(|(n, v)| !v.is_empty() && fits(n, Some(v))).map(|(n, v)| Item::Said(n, v)).collect()));
        }
        for (i, m) in self.inspecting.members.iter().enumerate().filter(|(_, m)| fits(&m.name, m.value.as_deref())) {
            let added = m.kind == MemberKind::TestComplete;
            let group = match (shown.methods, m.kind) {
                (true, MemberKind::TestComplete) if !m.is_added_value() => t!("Actions of the tests").into(),
                // The nearest class first, as they come.
                (true, MemberKind::Method) if all => tf!("Methods of {}", m.class),
                (false, _) if added && m.is_added_value() => t!("Values for the tests").into(),
                (false, MemberKind::Property) if all || BASIC.iter().any(|b| b.eq_ignore_ascii_case(&m.name)) => t!("Properties").into(),
                (false, MemberKind::Field) if all => t!("Fields").into(),
                (false, MemberKind::Indexed) if all => t!("Properties with an index").into(),
                _ => continue,
            };
            match groups.iter_mut().find(|g| g.0 == group) {
                Some(g) => g.1.push(Item::Member(i)),
                None => groups.push((group, vec![Item::Member(i)])),
            }
        }
        // What the program says goes before what is added to it.
        groups.sort_by_key(|g| g.0 != t!("What it is called") && g.0 != t!("Properties") && !shown.methods);
        groups.into_iter().filter(|g| !g.1.is_empty()).flat_map(|(name, items)| {
            let closed = shown.closed.contains(&name);
            std::iter::once(Item::Group(name, items.len())).chain(items.into_iter().filter(move |_| !closed))
        }).collect()
    }

    /// Its properties, or its methods.
    pub(super) fn object_members(&mut self, ui: &mut Ui, alias: Option<&str>) {
        let Some((object, title)) = self.inspecting.seen.clone() else { return };
        if !title.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tf!("Inside {title}"; title = title)).color(look().accent));
                if ui.small_button(t!("Back to the control")).clicked() {
                    if let Some(Spot::Control(o)) = self.inspecting.chosen {
                        self.see(o, String::new());
                    }
                }
            });
        }
        // At the side when there is room; if not, above.
        let wide = ui.available_width() > 720.0;
        if !wide {
            self.control_picture(ui, 110.0);
        }
        ui.horizontal_wrapped(|ui| {
            for (methods, name) in [(false, t!("Properties")), (true, t!("Methods"))] {
                if ui.selectable_label(self.inspecting.shown.methods == methods, name).clicked() {
                    self.inspecting.shown.methods = methods;
                    self.inspecting.shown.parts.clear();
                }
            }
            ui.separator();
            theme::check(ui, &mut self.inspecting.shown.all, t!("All¦members")).on_hover_text(t!("Also what is hardly ever needed in a test: everything that its classes declare"));
            let hint = if self.inspecting.shown.methods { t!("Search for a method") } else { t!("Search for a property or a value") };
            ui.add(TextEdit::singleline(&mut self.inspecting.filter).hint_text(hint).background_color(look().field_over_back).desired_width(ui.available_width().clamp(120.0, 300.0)));
        });
        if self.inspecting.members.is_empty() {
            let asked = self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Members(o) if *o == object));
            ui.label(RichText::new(if asked { t!("Reading…") } else { t!("Without properties") }).color(look().dim));
            return;
        }
        ui.add_space(4.0);
        if wide {
            let area = ui.available_rect_before_wrap();
            let middle = area.right() - (area.width() * 0.34).min(420.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(area.min, egui::pos2(middle - 12.0, area.bottom()))), |ui| self.members_table(ui, object, &title, alias));
            ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(middle, area.top()), area.max)), |ui| self.control_picture(ui, area.height()));
        } else {
            self.members_table(ui, object, &title, alias);
        }
    }

    fn members_table(&mut self, ui: &mut Ui, object: u64, title: &str, alias: Option<&str>) {
        let items = self.member_items(object, alias, title.is_empty());
        if items.is_empty() {
            ui.label(RichText::new(t!("Nothing with that name")).color(look().dim));
            return;
        }
        let methods = self.inspecting.shown.methods;
        let names: [(&str, &str); 3] = if methods { [(t!("Method"), ""), (t!("Returns"), ""), (t!("Declared in"), "")] } else { [(t!("Property"), ""), (t!("Value"), t!("The one that it has now")), (t!("Type¦kind"), "")] };
        let mut parts = columns_ui::parts(&self.inspecting.shown.parts, if methods { &[0.6, 0.78] } else { &[0.36, 0.8] });
        let starts = columns_ui::head(ui, "members", &[], &names, &mut parts).0;
        self.inspecting.shown.parts = parts;
        let editable = alias.is_some() && title.is_empty() && self.beside().is_some_and(|(f, _)| !self.session.locked(&f));
        let (mut enter, mut check, mut fold) = (None, None, None);
        let cell = |text: &str, shade: Color32| {
            let mut l = Line::default();
            l.plain(text.lines().next().unwrap_or(""), shade);
            l
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt(("members", methods)).auto_shrink(false).show_rows(ui, ROW, items.len(), |ui, range| {
            for item in &items[range.start.min(items.len())..range.end.min(items.len())] {
                let m = match item {
                    Item::Group(name, n) => {
                        let mut line = Line::default();
                        line.strong(name, look().strong).small(&format!("   {n}"), look().faint);
                        let done = theme::row(ui, Row { fold: Some(!self.inspecting.shown.closed.contains(name)), line, mark: Color32::TRANSPARENT, ..Default::default() });
                        if done.fold_clicked || done.response.clicked() {
                            fold = Some(name.clone());
                        }
                        continue;
                    }
                    Item::Said(name, value) => {
                        let cells = vec![(starts[0], cell(value, look().value))];
                        let r = theme::row(ui, Row { cells, ..Row::flat("", look().line, cell(name, look().text)) }).response;
                        r.context_menu(|ui| copy(ui, t!("Copy the value"), value));
                        r.on_hover_text_at_pointer(value);
                        continue;
                    }
                    Item::Member(i) => &self.inspecting.members[*i],
                };
                let method = methods;
                let cells = if method {
                    vec![(starts[0], cell(&m.result, look().dim)), (starts[1], cell(if m.kind == MemberKind::TestComplete { "" } else { &m.class }, look().faint))]
                } else {
                    let value = match (&m.value, m.object) {
                        (Some(v), _) => cell(v, look().value),
                        (None, Some(_)) => cell(t!("→ object"), look().code),
                        _ => Line::default(),
                    };
                    vec![(starts[0], value), (starts[1], cell(&m.type_name, look().faint))]
                };
                let shade = if method || m.writable || m.kind != MemberKind::Property { look().text } else { look().dim };
                let r = theme::row(ui, Row { cells, ..Row::flat(if method { icon::ACT } else { "" }, if method { look().good } else { look().line }, cell(&m.signature(), shade)) }).response;
                if r.clicked() {
                    enter = m.object.map(|o| (o, m.name.clone()));
                }
                r.context_menu(|ui| {
                    copy(ui, t!("Copy the name"), &m.name);
                    if let Some(a) = alias.filter(|_| title.is_empty()) {
                        copy(ui, t!("Copy with the object in front"), &format!("{a}.{}", m.signature()));
                    }
                    if let Some(v) = &m.value {
                        copy(ui, t!("Copy the value"), v);
                        if ui.add_enabled(editable, Button::new(t!("Check this value in the test"))).clicked() {
                            check = Some((m.name.clone(), v.clone()));
                            ui.close();
                        }
                    }
                });
                r.on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(560.0);
                    ui.label(RichText::new(m.signature()).strong());
                    if let Some(v) = &m.value {
                        ui.label(v);
                    }
                    let own = match m.kind {
                        MemberKind::TestComplete => t!("The runner adds it, as TestComplete").to_string(),
                        MemberKind::Property if !m.writable => tf!("Declared in {}, read-only", m.class),
                        _ => tf!("Declared in {}", m.class),
                    };
                    ui.label(RichText::new(own).small().color(look().dim));
                });
            }
        });
        if let Some(name) = fold {
            if !self.inspecting.shown.closed.remove(&name) {
                self.inspecting.shown.closed.insert(name);
            }
        }
        if let Some((o, name)) = enter {
            self.see(o, name);
        }
        if let (Some((name, value)), Some(alias)) = (check, alias) {
            self.add_check(alias, &name, &value);
        }
    }

    /// The small window: the chosen control, over everything else.
    pub(in super::super) fn spy_window(&mut self, ctx: &egui::Context) {
        self.inspecting.ctx.get_or_insert_with(|| ctx.clone());
        if !self.inspector_open() {
            self.inspecting.spy = false;
        }
        if !self.inspecting.spy {
            return;
        }
        let builder = egui::ViewportBuilder::default().with_title("OpenGUITest · Inspector").with_inner_size([470.0, 640.0]).with_min_inner_size([360.0, 320.0]);
        // For the captures, nobody has to be disturbed.
        let builder = if std::env::var_os("OPENGUITEST_STUDIO_BACKGROUND").is_some() { builder.with_active(false) } else { builder.with_always_on_top() };
        let id = egui::ViewportId::from_hash_of("spy");
        let close = ctx.show_viewport_immediate(id, builder, |ui, _| {
            #[cfg(not(test))]
            theme::title_bar();
            egui::CentralPanel::no_frame().frame(Frame::new().fill(look().back).inner_margin(Margin::same(12))).show(ui, |ui| self.spy_view(ui));
            ui.ctx().input(|i| i.viewport().close_requested())
        });
        if close {
            self.inspecting.spy = false;
        }
    }

    pub(in super::super) fn spying(&self) -> bool {
        self.inspecting.spy
    }

    pub(in super::super) fn toggle_spy(&mut self) {
        if self.inspecting.spy {
            self.inspecting.spy = false;
            return;
        }
        // It shows what the tab has.
        if !(self.inspector_open() && self.inspecting.live) {
            self.choose(Chosen::Live);
        }
        self.inspecting.spy = self.inspecting.live;
    }

    /// Opens it, for the captures.
    pub fn open_spy(&mut self) {
        self.inspecting.spy = true;
    }

    fn spy_view(&mut self, ui: &mut Ui) {
        if !self.inspecting.live {
            ui.label(RichText::new(t!("This is the name mapping")).color(look().dim));
            if ui.button(t!("Go back to the open application")).clicked() {
                self.choose(Chosen::Live);
            }
            return;
        }
        let mut leave = false;
        ui.horizontal_wrapped(|ui| {
            if self.inspecting.link.is_some() {
                self.pointing_buttons(ui);
                leave = ui.add(theme::button(icon::LOOK, t!("See in the tree"))).on_hover_text(t!("In the main window")).clicked();
            } else if ui.button(t!("Connect")).clicked() {
                self.connect(ui.ctx());
            }
        });
        // What is said in the main window may be covered by the program.
        let said = self.inspecting.message.clone().or(self.message.as_ref().filter(|m| !m.0).map(|m| m.1.clone()));
        if let Some(m) = said {
            ui.add(egui::Label::new(RichText::new(m).color(look().warn)).wrap());
        }
        ui.separator();
        self.inspector_object(ui);
        if leave {
            self.choose(Chosen::Live);
            self.inspecting.follow = true;
            ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        }
    }
}
