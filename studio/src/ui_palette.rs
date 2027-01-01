//! The bar with everything that can be added to a test, to be dragged to its place, and the window where an object is chosen.

use super::steps_ui::{kind_look, offered};
use super::*;
use eframe::egui::{Area, Id, Order, Pos2, Rect, Stroke, pos2, vec2};

/// Width that the steps need to have the bar at their side.
pub(super) const ROOM: f32 = 600.0;

/// The group of those that are offered first, as TestComplete calls it.
const FREQUENTLY: &str = "Frequently Used";

/// Where a step would go: inside which one, in which place, the mark that says it, and whether it is inside the one below the mouse.
pub(super) type Target = (Vec<usize>, usize, Rect, bool);

pub(super) fn target_at(visible: &[(Vec<usize>, Rect, bool)], p: Pos2) -> Option<Target> {
    let (path, rect, inside) = visible.iter().find(|(_, r, _)| p.y >= r.top() && p.y < r.bottom())?;
    let at = (p.y - rect.top()) / rect.height();
    let (last, parent) = path.split_last()?;
    let indent = |depth: usize| rect.left() + 44.0 + depth as f32 * 18.0;
    Some(if *inside && at > 0.3 {
        (path.clone(), 0, Rect::from_min_max(pos2(indent(path.len() - 1), rect.top()), rect.right_bottom()), true)
    } else if at < 0.5 {
        (parent.to_vec(), *last, Rect::from_min_max(pos2(indent(path.len() - 1), rect.top()), rect.right_top()), false)
    } else {
        (parent.to_vec(), last + 1, Rect::from_min_max(pos2(indent(path.len() - 1), rect.bottom()), rect.right_bottom()), false)
    })
}

pub(super) fn paint_target(ui: &Ui, (_, _, mark, inside): &Target) {
    let stroke = Stroke::new(2.0, look().accent);
    if *inside { ui.painter().rect_stroke(*mark, 4.0, stroke, egui::StrokeKind::Inside) } else { ui.painter().line_segment([mark.left_top(), mark.right_top()], stroke) };
}

impl Studio {
    // ---- the bar with what can be added ---------------------------------------------------------

    /// The name of a group of operations, that folds and unfolds it. Whether it has been pressed.
    fn group_of_operations(ui: &mut Ui, name: &str, open: bool) -> bool {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::click());
        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        let band = rect.shrink2(vec2(0.0, 1.0));
        ui.painter().rect_filled(band, 4.0, if r.hovered() { look().hover } else { look().raised });
        theme::fold_mark(ui.painter(), pos2(rect.left() + 12.0, rect.center().y), open);
        ui.painter().text(pos2(rect.left() + 24.0, rect.center().y), egui::Align2::LEFT_CENTER, name, FontId::new(13.0, theme::bold()), look().text);
        r.clicked()
    }

    /// The groups that are folded. At the beginning, all but the first one, as in TestComplete: the names of all are seen without moving the bar.
    /// `known`, whether there is something to know which ones are used; without it, in a suite without steps, the actions are open instead.
    pub(super) fn folded_operations(&self, known: bool) -> Vec<String> {
        let open = if known { FREQUENTLY } else { steps::GROUPS[0].0 };
        self.recent.folded_operations.clone().unwrap_or_else(|| std::iter::once(FREQUENTLY).chain(steps::GROUPS.iter().map(|g| g.0)).filter(|g| *g != open).map(Into::into).collect())
    }

    /// What can be added to a test, in the groups of TestComplete; while something is looked for, in one list. It is dragged to its place, or added below the chosen step with a double click.
    pub(super) fn palette(&mut self, ui: &mut Ui) {
        ui.add(TextEdit::singleline(&mut self.palette_search).id(find_box("palette")).background_color(look().field_over_back).hint_text(t!("Search")).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let all = offered(&self.palette_search);
        let mut add = None;
        // Once for each suite: they do not change so much.
        if self.usual.version.is_none() {
            self.usual.follow(&self.session, ui.ctx(), Session::steps_used);
        }
        let mut own = HashMap::new();
        if let Some(t) = self.test.as_ref().and_then(|t| self.session.test(&t.0)) {
            steps::count_kinds(t, &mut own);
        }
        // Until the suite has been read, it may have some.
        let known = !self.recent.used_operations.is_empty() || !own.is_empty() || !self.usual.value.is_empty() || self.usual.version.is_none();
        let mut folded_now = self.folded_operations(known);
        let first = steps::frequent(&self.recent.used_operations, &own, &self.usual.value);
        // In their groups, or all of them in one without a name.
        let groups: Vec<(&str, Vec<_>)> = if self.palette_search.trim().is_empty() {
            std::iter::once((FREQUENTLY, first)).chain(steps::groups()).map(|(name, kinds)| (name, kinds.iter().filter_map(|k| all.iter().find(|a| a.0 == k.0)).collect())).collect()
        } else {
            vec![("", all.iter().collect())]
        };
        ScrollArea::vertical().id_salt("palette").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (group, kinds) in &groups {
                if !group.is_empty() {
                    let open = !folded_now.iter().any(|f| f == group);
                    if Self::group_of_operations(ui, group, open) {
                        if open { folded_now.push(group.to_string()) } else { folded_now.retain(|f| f != group) }
                        self.recent.folded_operations = Some(folded_now.clone());
                        self.recent.save();
                    }
                    if !open {
                        continue;
                    }
                }
                for (id, name, does, action) in kinds {
                    let mut line = Line::default();
                    line.plain(name, look().text);
                    let r = theme::row(ui, Row::flat(kind_look(id).0, kind_look(id).1, line)).response;
                    if r.drag_started() {
                        self.adding = Some((action.clone(), name.to_string()));
                    } else if r.double_clicked() {
                        add = Some(action.clone());
                    }
                    r.on_hover_text(tf!("{does}\nDrag it to its place in the test, or double-click to put it below the chosen step"; does = does)).on_hover_cursor(egui::CursorIcon::Grab);
                }
            }
            if all.is_empty() {
                ui.label(RichText::new(t!("Nothing is called that")).color(look().dim));
            }
        });
        if let Some(a) = add.filter(|_| self.set_aside()) {
            self.run(ui.ctx(), a);
        }
    }

    /// One of the bar over the test: where it would go, and it goes there when it is let go. `area`, where the steps are seen.
    pub(super) fn drag_new(&mut self, ui: &mut Ui, file: &Path, visible: &[(Vec<usize>, Rect, bool)], area: Rect) {
        let Some((action, name)) = self.adding.clone() else { return };
        let (pointer, down, escape) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_pressed(Key::Escape)));
        let Some(p) = pointer.filter(|_| !escape) else {
            self.adding = None;
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let push = if !area.x_range().contains(p.x) { 0.0 } else if p.y < area.top() + ROW { ROW / 2.0 } else if p.y > area.bottom() - ROW { -ROW / 2.0 } else { 0.0 };
        if push != 0.0 && !visible.is_empty() {
            ui.scroll_with_delta(vec2(0.0, push));
            ui.ctx().request_repaint();
        }
        let target = if !area.contains(p) { None } else {
            target_at(visible, p).or_else(|| {
                // Below all of them: the last one.
                let under = visible.iter().map(|v| v.1).reduce(|a, b| if b.bottom() > a.bottom() { b } else { a });
                let top = under.map_or(area.top(), |r| r.bottom());
                let steps = self.session.test(file)?.steps.len();
                (p.y >= top).then(|| (vec![], steps, Rect::from_min_max(pos2(area.left() + 44.0, top), pos2(area.right(), top + 1.0)), false))
            })
        };
        if let Some(t) = &target {
            paint_target(ui, t);
        }
        Area::new(Id::unique("new step")).order(Order::Tooltip).fixed_pos(p + vec2(14.0, 10.0)).interactable(false).show(ui.ctx(), |ui| {
            Frame::popup(ui.style()).show(ui, |ui| ui.add(egui::Label::new(RichText::new(&name).color(look().strong)).extend()));
        });
        if down {
            return;
        }
        self.adding = None;
        let Some((parent, index, ..)) = target.filter(|_| self.set_aside()) else { return };
        // What it takes from the others is from the one above.
        self.anchor = None;
        self.step = if index > 0 { Some([&parent[..], &[index - 1]].concat()) } else { Some(parent.clone()).filter(|p| !p.is_empty()) };
        self.drop_at = Some((parent, index));
        self.run(ui.ctx(), action);
        // Those that ask first what to run keep it until then.
        if self.picker.is_none() {
            self.drop_at = None;
        }
    }

    // ---- choosing an object ------------------------------------------------------------------------

    fn said(&mut self, done: Result<(), String>) {
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }

    /// The objects of the map in their tree, with a box to look for one and the target to choose it in the program.
    pub(super) fn picking_object(&mut self, ctx: &egui::Context, mut picker: Picker, place: Place) {
        let project = self.test.as_ref().map(|t| t.1).or(match self.chosen { Some(Chosen::Part(p, ..)) => Some(p), _ => None }).unwrap_or(0);
        if self.test.is_some() { self.catalog(); }
        let aside = self.programs_aside(project);
        // Each one with its name, whether it has others inside, and its depth.
        let all: Vec<(String, usize, bool)> = self.catalog.as_ref().map(|c| c.1.map.objects.iter()
            .filter(|o| o.alias.split('.').nth(1).is_none_or(|n| !aside.contains(&n.to_lowercase()))).map(|o| (o.alias.clone(), o.depth, o.has_children)).collect()).unwrap_or_default();
        let name = |i: usize| all[i].0.rsplit('.').next().unwrap_or("");
        if picker.fresh {
            picker.text = self.session.field(&place).map(|f| f.value.trim().to_string()).unwrap_or_default();
            // The one that it has now, or what is nearest, in sight.
            let mut at = picker.text.as_str();
            let now = loop {
                match (all.iter().position(|o| o.0.eq_ignore_ascii_case(at)), at.rfind('.')) {
                    (Some(i), _) => break Some(i),
                    (None, Some(dot)) => at = &at[..dot],
                    (None, None) => break None,
                }
            };
            if let Some(i) = now {
                let mut depth = all[i].1;
                for k in (0..i).rev() {
                    if all[k].1 < depth {
                        depth = all[k].1;
                        picker.open.insert(k);
                    }
                }
            } else {
                picker.open.extend(all.iter().position(|o| o.1 == 0 && o.2));
            }
            picker.object = now;
        }
        let words: Vec<String> = folded(&picker.search).split_whitespace().map(Into::into).collect();
        let rows: Vec<usize> = if words.is_empty() {
            let mut hidden: Option<usize> = None;
            (0..all.len()).filter(|&i| {
                let depth = all[i].1;
                if hidden.is_some_and(|d| depth > d) {
                    return false;
                }
                hidden = (all[i].2 && !picker.open.contains(&i)).then_some(depth);
                true
            }).collect()
        } else {
            (0..all.len()).filter(|i| { let t = folded(&all[*i].0); words.iter().all(|w| t.contains(w.as_str())) }).collect()
        };
        let (mut accept, mut cancel, mut fold, mut light) = (false, false, None, false);
        let head = dialog_ui::Head { icon: icon::CONTROL, shade: look().accent, title: t!("Choose the object"), about: t!("The one that the step works with") };
        let (_, leave) = dialog_ui::dialog(ctx, "picker", 780.0, head, |ui| {
            ui.horizontal(|ui| {
                self.aim_button(ui, inspect_ui::To::Object(place.clone()), t!("Drag"));
                ui.label(RichText::new(t!("Drag the target to the control in the open application, and release")).color(look().dim));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(t!("Object"));
                let width = ui.available_width() - 40.0;
                ui.add(TextEdit::singleline(&mut picker.text).font(egui::TextStyle::Monospace).background_color(look().field).desired_width(width));
                light = theme::tool(ui, icon::LIGHT, t!("Highlight on the screen"), "", !picker.text.trim().is_empty());
            });
            ui.add_space(8.0);
            let by = ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize);
            let r = ui.add(TextEdit::singleline(&mut picker.search).hint_text(t!("Search in the name mapping: several words, in any order")).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            if picker.fresh {
                r.request_focus();
            }
            let mut at = rows.iter().position(|i| Some(*i) == picker.object);
            if r.changed() {
                // Enter takes the first one that is found.
                at = None;
                picker.object = None;
            }
            if by != 0 && !rows.is_empty() {
                let to = at.map_or(0, |a| a.saturating_add_signed(by)).min(rows.len() - 1);
                (at, picker.object) = (Some(to), Some(rows[to]));
                picker.text = all[rows[to]].0.clone();
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt("objects to choose").max_height(400.0).auto_shrink([false, false]).show_rows(ui, ROW, rows.len(), |ui, range| {
                if let Some(at) = at.filter(|_| by != 0 || picker.fresh) {
                    theme::show_row(ui, at, range.start);
                }
                for &i in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
                    let mut line = Line::default();
                    line.plain(name(i), look().text);
                    if !words.is_empty() {
                        line.small(&format!("   {}", all[i].0[..all[i].0.len() - name(i).len()].trim_end_matches('.')), look().faint);
                    }
                    let tree = words.is_empty();
                    let symbol = if all[i].1 == 0 { icon::APPS } else { icon::CONTROL };
                    let done = theme::row(ui, Row { depth: if tree { all[i].1 } else { 0 }, fold: (tree && all[i].2).then_some(picker.open.contains(&i)), selected: picker.object == Some(i), mark: look().accent, icon: symbol, line, ..Default::default() });
                    if done.fold_clicked && !done.response.double_clicked() {
                        fold = Some(i);
                    } else if done.response.clicked() {
                        picker.object = Some(i);
                        picker.text = all[i].0.clone();
                        accept |= done.response.double_clicked();
                    }
                }
            });
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                if let Some(i) = picker.object.or(rows.first().copied().filter(|_| !words.is_empty())).filter(|_| r.lost_focus()) {
                    picker.text = all[i].0.clone();
                }
                accept = true;
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                accept |= ui.add_enabled(!picker.text.trim().is_empty(), dialog_ui::main(t!("OK"))).clicked();
                cancel = ui.add(Button::new(t!("Cancel")).min_size(vec2(96.0, 32.0))).clicked();
            });
        });
        picker.fresh = false;
        if let Some(i) = fold {
            if !picker.open.remove(&i) {
                picker.open.insert(i);
            }
        }
        // The target goes on by itself, and what is behind has to be seen.
        if self.is_aiming() {
            return;
        }
        if light {
            self.light(ctx, project, &picker.text, inspect_ui::Seek::Point);
        }
        if accept && !picker.text.trim().is_empty() {
            self.message = None;
            let done = self.session.set(&place, picker.text.trim());
            if done.is_err() {
                self.picker = Some(picker);
            }
            self.said(done);
        } else if !leave && !cancel {
            self.picker = Some(picker);
        }
    }
}
