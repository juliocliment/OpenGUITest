//! The columns at the sides: the projects, the operations and the values. Each one stays fixed or is put away: then only a strip with its
//! name is left, that unfolds it over the rest until something else is clicked.

use super::*;
use eframe::egui::{Align2, Area, Id, Order, Panel, Rect, Sense, Stroke, pos2};

/// Width of what is left of a column that is put away.
const STRIP: f32 = 26.0;
/// What the middle has at least: it is what one works in.
const MIDDLE: f32 = 460.0;

/// How a column of the sides is in the window, whatever somebody has chosen for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Fit {
    /// As it was left, and it can be made this wide.
    Usual(f32),
    /// Narrower than it was left.
    Tight(f32),
    /// Only its strip, until the window is wider.
    Away,
}

/// How the projects and the values fit in a window, by how wide they were left; nothing for one that is not there or is put away, and `strips` of those. The values
/// give way first, then the projects, and then they fold in the same order.
fn fitted(window: f32, projects: Option<f32>, values: Option<f32>, strips: f32) -> (Fit, Fit) {
    let (p_least, v_least) = (*Drawer::Projects.measures().2.start(), *Drawer::Values.measures().2.start());
    let room = window - MIDDLE - strips;
    let (p, v) = (projects.unwrap_or(0.0), values.unwrap_or(0.0));
    if p + v <= room {
        return (Fit::Usual(room - v), Fit::Usual(room - p));
    }
    match (projects, values) {
        (Some(_), Some(_)) if room - p >= v_least => (Fit::Usual(room - v_least), Fit::Tight(room - p)),
        (Some(_), Some(_)) if room - v_least >= p_least => (Fit::Tight(room - v_least), Fit::Tight(v_least)),
        (Some(_), Some(_)) => (fitted(window, projects, None, strips + STRIP).0, Fit::Away),
        (Some(_), None) => (if room >= p_least { Fit::Tight(room) } else { Fit::Away }, Fit::Away),
        _ => (Fit::Away, if room >= v_least { Fit::Tight(room) } else { Fit::Away }),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drawer {
    Projects,
    Operations,
    Values,
}

#[derive(Default)]
pub(super) struct Drawers {
    /// The one that is unfolded over the rest.
    pub open: Option<Drawer>,
    /// How wide the projects and the values were left, when they had room.
    left: [Option<f32>; 2],
    /// Of them, those that are folded only because there is no room.
    folded: [bool; 2],
}

impl Drawer {
    fn name(self) -> &'static str {
        match self { Drawer::Projects => t!("Projects"), Drawer::Operations => t!("Operations"), Drawer::Values => t!("Values") }
    }

    /// Of its panel, and what it measures: at the beginning, at least and at most.
    fn measures(self) -> (&'static str, f32, std::ops::RangeInclusive<f32>) {
        match self { Drawer::Projects => ("suite", 290.0, 240.0..=700.0), Drawer::Operations => ("operations", 200.0, 150.0..=340.0), Drawer::Values => ("values", 370.0, 300.0..=700.0) }
    }

    fn frame(self) -> Frame {
        match self { Drawer::Projects => Frame::new().inner_margin(Margin::same(8)).fill(look().panel), Drawer::Operations => Frame::new().inner_margin(Margin { left: 0, right: 8, top: 0, bottom: 0 }), Drawer::Values => Frame::new().inner_margin(Margin::symmetric(12, 8)).fill(look().panel) }
    }

    fn panel(self, id: impl egui::AsIdSalt) -> Panel {
        if self == Drawer::Values { Panel::right(id) } else { Panel::left(id) }
    }

    fn symbol(self) -> &'static str {
        match self { Drawer::Projects => icon::SUITE, Drawer::Operations => icon::TOOLBOX, Drawer::Values => icon::EDIT }
    }
}

impl Studio {
    /// How the projects and the values are in this frame. `values` is whether they have something to say of what is chosen.
    pub(super) fn fit_drawers(&mut self, window: f32, values: bool, idle: bool) -> (Fit, Fit) {
        let width = |which: Drawer, i: usize| self.drawers.left[i].unwrap_or(which.measures().1);
        let (no_projects, no_values) = (self.recent.no_projects, self.recent.no_values);
        let projects = (!no_projects).then(|| width(Drawer::Projects, 0));
        let strips = STRIP * (u8::from(no_projects) + u8::from(values && (no_values || idle))) as f32;
        let mut fit = fitted(window, projects, (values && !no_values && !idle).then(|| width(Drawer::Values, 1)), strips);
        if idle {
            fit.1 = Fit::Away;
        }
        self.drawers.folded = [!no_projects && fit.0 == Fit::Away, values && !no_values && fit.1 == Fit::Away];
        fit
    }

    /// Whether the values are only a strip, because somebody has put them away or because there is no room.
    pub(super) fn values_are_folded(&self) -> bool {
        self.recent.no_values || self.drawers.folded[1]
    }

    fn put_away(&mut self, which: Drawer) -> &mut bool {
        match which { Drawer::Projects => &mut self.recent.no_projects, Drawer::Operations => &mut self.recent.no_palette, Drawer::Values => &mut self.recent.no_values }
    }

    /// Fixed if it was put away, and the other way round.
    pub(super) fn toggle_drawer(&mut self, which: Drawer) {
        // The box that is being typed in may go with it.
        if !self.set_aside() {
            return;
        }
        // Without room there is nothing to choose: it unfolds over the rest.
        if (which, true) == (Drawer::Projects, self.drawers.folded[0]) || (which, true) == (Drawer::Values, self.drawers.folded[1]) {
            self.drawers.open = if self.drawers.open == Some(which) { None } else { Some(which) };
            return;
        }
        let away = self.put_away(which);
        *away = !*away;
        self.drawers.open = None;
        self.recent.save();
    }

    /// One of the columns, as it was left or as it fits.
    pub(super) fn drawer(&mut self, ui: &mut Ui, which: Drawer, fit: Fit) {
        let (id, usual, range) = which.measures();
        let fits = fit != Fit::Away;
        #[cfg(test)]
        let note = |ui: &Ui, rect: Rect| ui.ctx().data_mut(|d| d.insert_temp(Id::unique(("tool", format!("drawer {}", which.name()))), rect));
        if !*self.put_away(which) && fits {
            if self.drawers.open == Some(which) {
                self.drawers.open = None;
            }
            // The narrower one is another panel: so the usual one goes on being as it was left.
            let panel = match fit {
                Fit::Tight(width) => which.panel((id, "tight")).exact_size(width).resizable(false),
                Fit::Usual(most) => which.panel(id).default_size(usual).size_range(*range.start()..=most.clamp(*range.start(), *range.end())),
                Fit::Away => return,
            };
            let rect = panel.frame(which.frame()).show(ui, |ui| {
                self.drawer_head(ui, which, true, fits);
                self.inside(ui, which);
            }).response.rect;
            #[cfg(test)]
            note(ui, rect);
            if let (Fit::Usual(_), Some(left)) = (fit, self.drawers.left.get_mut(match which { Drawer::Projects => 0, Drawer::Values => 1, Drawer::Operations => 2 })) {
                *left = Some(rect.width());
            }
            return;
        }
        let strip = which.panel((id, "strip")).frame(Frame::new().fill(look().panel)).exact_size(STRIP).resizable(false).show(ui, |ui| self.strip(ui, which)).inner;
        #[cfg(test)]
        note(ui, strip);
        if self.drawers.open == Some(which) {
            // Not out of the window, however small it is.
            self.unfolded(ui, which, strip, (usual + 20.0).min(ui.ctx().content_rect().width() - 2.0 * STRIP - 40.0), fits);
        }
    }

    fn inside(&mut self, ui: &mut Ui, which: Drawer) {
        match which { Drawer::Projects => self.tree(ui), Drawer::Operations => self.palette(ui), Drawer::Values => self.values(ui) }
    }

    /// Its name and the button to put it away or to fix it.
    fn drawer_head(&mut self, ui: &mut Ui, which: Drawer, fixed: bool, fits: bool) {
        let mut toggle = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(which.name()).font(FontId::new(13.0, theme::bold())).color(look().dim));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let name = match (which, fixed) {
                    (Drawer::Projects, true) => t!("Hide the projects"),
                    (Drawer::Operations, true) => t!("Hide the operations"),
                    (Drawer::Values, true) => t!("Hide the values"),
                    _ if !fits => t!("There is no room to keep it fixed: make the window wider"),
                    _ => t!("Keep it fixed"),
                };
                toggle = theme::small_tool(ui, if !fixed { icon::PIN } else if which == Drawer::Values { icon::HIDE_RIGHT } else { icon::HIDE }, name, fits);
            });
        });
        ui.add_space(2.0);
        if toggle {
            self.toggle_drawer(which);
        }
    }

    /// What is left of one that is put away. Returns where it is.
    fn strip(&mut self, ui: &mut Ui, which: Drawer) -> Rect {
        let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let open = self.drawers.open == Some(which);
        if open || r.hovered() {
            ui.painter().rect_filled(rect, 0.0, if open { look().selected } else { look().hover });
        }
        let shade = if open || r.hovered() { look().strong } else { look().text };
        theme::paint_symbol(ui.painter(), pos2(rect.center().x, rect.top() + 16.0), which.symbol(), 13.0, shade);
        // Read from the bottom to the top.
        let text = ui.painter().layout_no_wrap(which.name().into(), FontId::proportional(13.0), shade);
        let at = pos2(rect.center().x - text.size().y / 2.0, rect.top() + 32.0 + text.size().x);
        ui.painter().add(egui::epaint::TextShape::new(at, text, shade).with_angle(-std::f32::consts::FRAC_PI_2));
        ui.painter().vline(if which == Drawer::Values { rect.left() } else { rect.right() }, rect.y_range(), Stroke::new(1.0, look().line));
        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.clicked() && self.set_aside() {
            self.drawers.open = if open { None } else { Some(which) };
        }
        rect
    }

    /// Over the rest, beside its strip.
    fn unfolded(&mut self, ui: &mut Ui, which: Drawer, strip: Rect, width: f32, fits: bool) {
        let ctx = ui.ctx().clone();
        // Before painting: with this same click, or key, a menu of its own may close, or what is being typed be left.
        let menu = egui::Popup::is_any_open(&ctx);
        let busy = self.typing.is_some() || self.is_asking();
        let (corner, at) = if which == Drawer::Values { (Align2::RIGHT_TOP, strip.left_top()) } else { (Align2::LEFT_TOP, strip.right_top()) };
        let area = Area::new(Id::unique(("drawer", which.name()))).order(Order::Middle).pivot(corner).fixed_pos(at).show(&ctx, |ui| {
            let margin = Margin::same(8);
            Frame::new().inner_margin(margin).fill(look().panel).stroke(Stroke::new(1.0, look().line)).shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_width(width);
                ui.set_height(strip.height() - margin.sum().y - 2.0);
                self.drawer_head(ui, which, false, fits);
                self.inside(ui, which);
            });
        }).response.rect;
        let (pressed, escape) = ctx.input(|i| (i.pointer.interact_pos().filter(|_| i.pointer.any_pressed()), i.key_pressed(Key::Escape)));
        // What is over everything, such as a window that it has opened, is not outside.
        let outside = pressed.is_some_and(|p| !area.contains(p) && !strip.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == Order::Background));
        // An operation that is being dragged goes to the steps that are below.
        if (!menu && (outside || escape && !busy) || self.adding.is_some()) && self.set_aside() {
            self.drawers.open = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_has_room() {
        let at = |window| fitted(window, Some(290.0), Some(370.0), 0.0);
        assert_eq!(at(1400.0), (Fit::Usual(570.0), Fit::Usual(650.0)));
        assert_eq!(at(1100.0), (Fit::Usual(340.0), Fit::Tight(350.0)));
        assert_eq!(at(1000.0), (Fit::Tight(240.0), Fit::Tight(300.0)));
        assert_eq!(at(800.0), (Fit::Usual(314.0), Fit::Away));
        assert_eq!(at(750.0), (Fit::Tight(264.0), Fit::Away));
        assert_eq!(at(600.0), (Fit::Away, Fit::Away));
        // With one put away, the other one has its room.
        assert_eq!(fitted(900.0, None, Some(370.0), STRIP).1, Fit::Usual(414.0));
        for window in (480..1700).step_by(7).map(|w| w as f32) {
            for (p, v) in [(290.0, 370.0), (700.0, 700.0), (240.0, 300.0)] {
                let of = |f, left| match f { Fit::Usual(most) => { assert!(left <= most); left } Fit::Tight(w) => { assert!(w < left); w } Fit::Away => STRIP };
                let fit = fitted(window, Some(p), Some(v), 0.0);
                assert!(window - of(fit.0, p) - of(fit.1, v) >= MIDDLE - 0.01 || fit == (Fit::Away, Fit::Away), "{window} {p} {v} {fit:?}");
            }
        }
    }
}
