//! The columns at the sides: the projects, the operations and the values. Each one stays fixed or is put away: then only a strip with its
//! name is left, that unfolds it over the rest until something else is clicked.

use super::*;
use eframe::egui::{Align2, Area, Id, Order, Panel, Rect, Sense, Stroke, pos2};

/// Width of what is left of a column that is put away.
const STRIP: f32 = 26.0;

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
        match self { Drawer::Projects => icon::SUITE, Drawer::Operations => icon::TOOLBOX, Drawer::Values => icon::SLIDERS }
    }
}

impl Studio {
    fn put_away(&mut self, which: Drawer) -> &mut bool {
        match which { Drawer::Projects => &mut self.recent.no_projects, Drawer::Operations => &mut self.recent.no_palette, Drawer::Values => &mut self.recent.no_values }
    }

    /// Fixed if it was put away, and the other way round.
    pub(super) fn toggle_drawer(&mut self, which: Drawer) {
        // The box that is being typed in may go with it.
        if !self.set_aside() {
            return;
        }
        let away = self.put_away(which);
        *away = !*away;
        self.drawers.open = None;
        self.recent.save();
    }

    /// One of the columns, as it was left. Without `fits` there is no room to have it fixed, and only the strip is there.
    pub(super) fn drawer(&mut self, ui: &mut Ui, which: Drawer, fits: bool) {
        let (id, usual, range) = which.measures();
        if !*self.put_away(which) && fits {
            if self.drawers.open == Some(which) {
                self.drawers.open = None;
            }
            which.panel(id).frame(which.frame()).default_size(usual).size_range(range).show(ui, |ui| {
                self.drawer_head(ui, which, true, fits);
                self.inside(ui, which);
            });
            return;
        }
        let strip = which.panel((id, "strip")).frame(Frame::new().fill(look().panel)).exact_size(STRIP).resizable(false).show(ui, |ui| self.strip(ui, which)).inner;
        if self.drawers.open == Some(which) {
            self.unfolded(ui, which, strip, usual + 20.0, fits);
        }
    }

    fn inside(&mut self, ui: &mut Ui, which: Drawer) {
        match which { Drawer::Projects => self.tree(ui), Drawer::Operations => self.palette(ui), Drawer::Values => self.values(ui) }
    }

    /// Its name and the button to put it away or to fix it.
    fn drawer_head(&mut self, ui: &mut Ui, which: Drawer, fixed: bool, fits: bool) {
        let mut toggle = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(which.name()).font(FontId::new(12.5, theme::bold())).color(look().dim));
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
        let text = ui.painter().layout_no_wrap(which.name().into(), FontId::proportional(12.5), shade);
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
