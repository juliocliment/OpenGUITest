//! The list of names that can be typed, in the scripts and in the code of the steps.

use super::*;
use eframe::egui::{Id, Rect, pos2, text::{CCursor, CCursorRange}, vec2};
use openguitest_studio::complete::{self, Names, Offers, Own};

/// What can be typed where the cursor is.
pub(super) struct Offered {
    pub(super) all: Offers,
    pub(super) at: usize,
    /// It was asked for: it stays with what has the word in the middle.
    pub(super) asked: bool,
}

/// The box of a step where code is being written.
#[derive(Default)]
pub(super) struct Completing {
    place: Option<Place>,
    /// What there is in the project, of its suite and its test, as the session was then.
    names: Option<(usize, Option<PathBuf>, u64, Names)>,
    pub(super) offered: Option<Offered>,
    /// The button that chose one has not been let go: the box would lose the focus then.
    holding: bool,
    /// The control whose members were wanted, and whether the list was asked for.
    pub(super) wants: Option<(String, bool)>,
    /// What has been learned of the open program changes what is offered.
    learned: bool,
}

/// The keys that a list takes from its box: what has been chosen with them, with the place where its word begins, and whether the list has been asked for.
pub(super) fn keys(ui: &Ui, offered: &mut Option<Offered>) -> (Option<(usize, String)>, bool) {
    let pressed = |m, k| ui.input_mut(|i| i.consume_key(m, k));
    let ask = pressed(Modifiers::CTRL, Key::Space);
    let mut put = None;
    let Some(o) = offered else { return (put, ask) };
    let last = o.all.list.len() - 1;
    for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 10), (Key::PageUp, -10)] {
        if pressed(Modifiers::NONE, k) {
            o.at = o.at.saturating_add_signed(by).min(last);
        }
    }
    if pressed(Modifiers::NONE, Key::Enter) || pressed(Modifiers::NONE, Key::Tab) {
        put = Some((o.all.from, o.all.list[o.at].name.clone()));
    }
    if pressed(Modifiers::NONE, Key::Escape) {
        *offered = None;
    }
    (put, ask)
}

/// While there is a list, Esc closes it and does not take the box away: egui does so before anybody sees the key. The same with the tabulator.
pub(super) fn hold(ui: &Ui, id: Id) {
    ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
}

/// Shows what is offered below a word, or above it when there is no room. Which one has been clicked.
pub(super) fn show(ui: &Ui, id: Id, o: &Offered, word: Rect, clip: Rect) -> Option<usize> {
    const ROW: f32 = 22.0;
    const WIDTH: f32 = 460.0;
    let height = ROW * o.all.list.len().min(10) as f32;
    let below = word.bottom() + height + 12.0 < ui.ctx().content_rect().bottom();
    let top = if below { word.bottom() + 2.0 } else { word.top() - height - 14.0 };
    let mut pressed = None;
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(pos2((word.left() - 30.0).max(clip.left()), top)).show(ui.ctx(), |ui| {
        Frame::popup(ui.style()).inner_margin(4.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Another list, or another place in it, is another one to be seen.
            let seen = id.with("seen");
            let now = (o.all.from, o.all.list.len(), o.at);
            let moved = ui.data_mut(|d| d.get_temp::<(usize, usize, usize)>(seen) != Some(now));
            ui.data_mut(|d| d.insert_temp(seen, now));
            let mut area = ScrollArea::vertical().id_salt("offers").max_height(height).min_scrolled_height(height).auto_shrink(false);
            if moved {
                // The chosen one in the middle.
                area = area.vertical_scroll_offset((o.at as f32 * ROW - height / 2.0 + ROW / 2.0).max(0.0));
            }
            // The one before may have been shorter, and its room is remembered.
            ui.set_width(WIDTH);
            ui.set_height(height);
            area.show_rows(ui, ROW, o.all.list.len(), |ui, rows| {
                for i in rows {
                    let offer = &o.all.list[i];
                    let (area, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::click());
                    if i == o.at || r.hovered() {
                        ui.painter().rect_filled(area, 3.0, if i == o.at { look().accent.gamma_multiply(0.25) } else { look().hover });
                    }
                    let (symbol, color) = match offer.kind {
                        complete::Kind::Local => (icon::TAG, look().value),
                        complete::Kind::Routine => (icon::CODE, look().violet),
                        complete::Kind::Unit => (icon::PAGE, look().violet),
                        complete::Kind::Object => (icon::GROUP, look().accent),
                        complete::Kind::Member => (icon::LIST, look().dim),
                        complete::Kind::Control => (icon::CONTROL, look().accent),
                        complete::Kind::Own => (icon::PROJECT, look().warn),
                        complete::Kind::Keyword => (icon::CODE, look().keyword),
                    };
                    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
                    theme::paint_symbol(&painter, pos2(area.left() + 14.0, area.center().y), symbol, 13.0, color);
                    let name = painter.text(pos2(area.left() + 28.0, area.center().y), egui::Align2::LEFT_CENTER, &offer.name, FontId::monospace(13.0), look().strong);
                    painter.text(pos2(name.right() + 12.0, area.center().y), egui::Align2::LEFT_CENTER, &offer.about, FontId::proportional(12.0), look().dim);
                    // When it is pressed: the box loses the focus then, and with it this list.
                    if r.is_pointer_button_down_on() {
                        pressed = Some(i);
                    }
                }
            });
        });
    });
    pressed
}

impl Studio {
    /// All that can be named in a script of a project.
    pub(super) fn names_for(&self, p: usize) -> Names {
        let (Some(suite), units) = (&self.session.suite, self.session.units(p)) else { return Names::default() };
        let Some(project) = suite.projects.get(p) else { return Names::default() };
        let catalog = self.catalog.as_ref().filter(|c| c.0 == project.path).map(|c| c.1.map.clone());
        let extra = |kind: suite::ExtraKind| project.extras.iter().filter(|x| x.kind == kind).flat_map(|x| &x.entries).map(|e| e.name.clone()).collect();
        let listed = |l: &[suite::Listed]| l.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        let variables = |l: &[openguitest_studio::keyword::Declared]| l.iter().map(|d| d.field.name.clone()).collect();
        Names {
            map: catalog.unwrap_or_else(|| self.session.catalog(project).map), units, scripts: listed(&project.scripts), tests: listed(&project.keywords), tables: listed(&project.tables),
            files: extra(suite::ExtraKind::Files), xmls: extra(suite::ExtraKind::Xml), databases: extra(suite::ExtraKind::Db), objects: extra(suite::ExtraKind::Objects), regions: extra(suite::ExtraKind::Regions), images: self.session.image_sets(project).into_iter().map(|(set, items)| (set, items.into_iter().map(|i| i.name).collect())).collect(), apps: extra(suite::ExtraKind::Apps), variables: variables(&project.variables), suite_variables: variables(&suite.variables), own: None, live: self.learned().clone(),
        }
    }

    /// Every frame: asks the open program what the control that is being written has, and offers it when it comes.
    pub(super) fn follow_offers(&mut self, ctx: &egui::Context) {
        let wants = self.completing.wants.take().or_else(|| self.script.as_mut()?.wants.take());
        if let Some((alias, asked)) = wants {
            self.learn_members(ctx, &alias, asked);
        }
        if self.just_learned() {
            let live = self.learned().clone();
            if let Some(n) = self.completing.names.as_mut() {
                n.3.live.clone_from(&live);
                self.completing.learned = true;
            }
            if let Some(v) = self.script.as_mut() {
                v.learned(live);
            }
            ctx.request_repaint();
        }
    }

    /// Before the box of a code: what has been chosen in its list with the keys, and whether the list has been asked for.
    pub(super) fn code_keys(&mut self, ui: &Ui, place: &Place, id: Id) -> (Option<(usize, String)>, bool) {
        if !ui.memory(|m| m.has_focus(id)) {
            return (None, false);
        }
        if self.completing.place.as_ref() != Some(place) {
            (self.completing.place, self.completing.offered) = (Some(place.clone()), None);
        }
        let project = self.test.as_ref().map(|t| t.1).or(match self.chosen { Some(Chosen::Part(p, ..)) => Some(p), _ => None }).unwrap_or(0);
        let test = self.test.as_ref().map(|t| t.0.clone());
        let version = self.session.version;
        if !self.completing.names.as_ref().is_some_and(|n| n.0 == project && n.1 == test && n.2 == version) {
            let mut names = self.names_for(project);
            names.own = test.as_ref().and_then(|f| self.session.test(f).map(|t| {
                let of = |l: &[openguitest_studio::keyword::Declared]| l.iter().map(|d| d.field.name.clone()).collect();
                Own { name: name_of(f), parameters: of(&t.parameters), variables: of(&t.variables) }
            }));
            self.completing.names = Some((project, test, version, names));
        }
        keys(ui, &mut self.completing.offered)
    }

    /// After it: puts what has been chosen in the text, and shows what can go on. Whether the text is another one, and whether the box is still being used.
    pub(super) fn code_offers(&mut self, ui: &Ui, place: &Place, out: &egui::text_edit::TextEditOutput, text: &mut String, (mut put, ask): (Option<(usize, String)>, bool)) -> (bool, bool) {
        let c = &mut self.completing;
        if c.place.as_ref() != Some(place) {
            return (false, false);
        }
        let r = &out.response;
        let id = r.id;
        if c.holding {
            r.request_focus();
            c.holding = ui.input(|i| i.pointer.any_down());
        }
        let byte = |t: &str, chars: usize| t.char_indices().nth(chars).map_or(t.len(), |(i, _)| i);
        let range = out.state.cursor.char_range();
        let cursor = range.map_or(text.len(), |c| byte(text, c.primary.index.0));
        if put.is_none() {
            if ask || r.changed() || std::mem::take(&mut c.learned) && c.offered.is_some() {
                let asked = ask || c.offered.as_ref().is_some_and(|o| o.asked);
                let all = c.names.as_ref().filter(|_| range.is_none_or(|c| c.is_empty())).and_then(|n| complete::at(&n.3, "", text, cursor, asked));
                c.wants = c.names.as_ref().and_then(|n| complete::control_at(&n.3, Path::new(""), text, cursor)).map(|a| (a, asked));
                c.offered = all.map(|all| Offered { all, at: 0, asked });
            } else if !r.has_focus() && !c.holding {
                c.offered = None;
            }
            // The arrows to the sides take the cursor out of the word.
            if c.offered.as_ref().is_some_and(|o| cursor < o.all.from || !text[o.all.from..cursor].chars().all(|c| c.is_alphanumeric() || c == '_')) {
                c.offered = None;
            }
        }
        if let Some(o) = c.offered.as_ref().filter(|_| put.is_none()) {
            hold(ui, id);
            let at = CCursor::new(text[..o.all.from].chars().count());
            let word = out.galley.pos_from_cursor(at).translate(out.galley_pos.to_vec2());
            // In what is seen of the box.
            let word = Rect::from_min_max(pos2(word.left().min(r.rect.right() - 20.0), word.top().clamp(r.rect.top(), r.rect.bottom() - 4.0)), pos2(word.right(), word.bottom().clamp(r.rect.top() + 4.0, r.rect.bottom())));
            put = show(ui, id.with("offers"), o, word, ui.ctx().content_rect()).map(|i| (o.all.from, o.all.list[i].name.clone()));
            c.holding |= put.is_some();
        }
        let holding = c.holding;
        let Some((from, name)) = put.filter(|(from, _)| *from <= cursor && text.get(*from..cursor).is_some()) else { return (false, holding) };
        c.offered = None;
        text.replace_range(from..cursor, &name);
        let mut state = out.state.clone();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(text[..from + name.len()].chars().count()))));
        state.store(ui.ctx(), id);
        ui.ctx().request_discard("a name offered in the code of a step");
        (true, holding)
    }
}
