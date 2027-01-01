//! A picture of a log over the whole window: nearer and farther, moved, copied, and the one before and the next one.

use super::log_ui::LogView;
use super::*;
use eframe::egui::{Context, Event, Id, Modal, Pos2, Rect, Sense, Stroke, Vec2, vec2};
use openguitest_studio::trace::Mark;

pub(super) struct Viewer {
    /// Points of the window for each pixel. Nothing: all of it, as big as it fits.
    scale: Option<f32>,
    /// From the middle of the window to that of the picture.
    moved: Vec2,
    /// The control and the place of the click are drawn.
    marks: bool,
}

impl Default for Viewer {
    fn default() -> Viewer {
        Viewer { scale: None, moved: Vec2::ZERO, marks: true }
    }
}

const NEAREST: f32 = 16.0;
const FARTHEST: f32 = 0.05;

impl Viewer {
    /// Nearer or farther, without moving what is at that place, that is given from the middle of the window.
    fn zoom(&mut self, now: f32, by: f32, at: Vec2) {
        let to = (now * by).clamp(FARTHEST, NEAREST);
        self.moved = at - (at - self.moved) * (to / now);
        self.scale = Some(to);
    }

    fn fit(&mut self) {
        (self.scale, self.moved) = (None, Vec2::ZERO);
    }

    /// As it was: a pixel of the picture is one of the screen.
    fn real(&mut self, ctx: &Context) {
        (self.scale, self.moved) = (Some(1.0 / ctx.pixels_per_point()), Vec2::ZERO);
    }
}

/// The control in a box, and the place of the click.
pub(super) fn draw(painter: &egui::Painter, picture: Rect, scale: f32, m: &Mark) {
    let at = |x: f32, y: f32| picture.min + vec2(x, y) * scale;
    let area = Rect::from_min_max(at(m.area[0], m.area[1]), at(m.area[2], m.area[3])).expand(1.0).intersect(picture);
    painter.rect_stroke(area, 2.0, Stroke::new(2.0, look().bad), egui::StrokeKind::Outside);
    if let Some((x, y)) = m.point {
        painter.circle(at(x, y), 4.0, look().bad, Stroke::new(1.5, Color32::WHITE));
    }
}

/// Shows it, if one is open.
pub(super) fn show(ctx: &Context, v: &mut LogView) {
    let Some(mut viewer) = v.viewer.take() else { return };
    let (Some(t), Some(l)) = (v.test, v.line) else { return };
    v.load_picture(ctx);
    let Some((file, Some(texture))) = v.picture.clone() else { return };
    let line = v.tests[t].log[l].clone();
    // Those of this test that are seen in the list.
    let all: Vec<usize> = v.pictures(t);
    let here = all.iter().position(|i| *i == l).unwrap_or(0);
    let size = texture.resolution_vec2();
    let (mut leave, mut copy, mut to) = (false, false, None);
    let step = |by: isize| here.checked_add_signed(by).and_then(|i| all.get(i)).copied();
    let frame = Frame::new().fill(look().panel).corner_radius(8.0).stroke(Stroke::new(1.0, look().line)).inner_margin(Margin::same(10));
    let shown = Modal::new(Id::unique("picture")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
        let room = ctx.content_rect().size() - vec2(70.0, 64.0);
        ui.set_min_size(room);
        ui.set_max_size(room);
        let canvas = room - vec2(0.0, 40.0);
        let fitted = (canvas.x / size.x).min(canvas.y / size.y).min(1.0 / ctx.pixels_per_point());
        let mut scale = viewer.scale.unwrap_or(fitted);
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            if theme::tool(ui, icon::LEFT, t!("Previous picture"), "←", step(-1).is_some()) {
                to = step(-1);
            }
            if theme::tool(ui, icon::RIGHT, t!("Next picture"), "→", step(1).is_some()) {
                to = step(1);
            }
            ui.label(RichText::new(tf!("{} of {}", here + 1, all.len().max(1))).color(look().dim));
            ui.separator();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                leave |= theme::tool(ui, icon::CLOSE, t!("Close¦button"), "Esc", true);
                if theme::tool(ui, icon::OPEN, t!("Open it with another program"), "", true) {
                    run_ui::open_outside(&file);
                }
                copy |= ui.add(theme::button(icon::COPY, t!("Copy"))).on_hover_text("Ctrl+C").clicked();
                ui.separator();
                if ui.selectable_label(viewer.scale.is_none(), t!("Fit")).on_hover_text(t!("Whole in the window (0)")).clicked() {
                    viewer.fit();
                }
                if ui.button("100 %").on_hover_text(t!("At its size (1)")).clicked() {
                    viewer.real(ctx);
                }
                if theme::tool(ui, icon::ADD, t!("Zoom in¦picture"), "+", scale < NEAREST) {
                    viewer.zoom(scale, 1.25, Vec2::ZERO);
                }
                ui.add_sized(vec2(52.0, 20.0), egui::Label::new(RichText::new(format!("{:.0} %", scale * ctx.pixels_per_point() * 100.0)).color(look().text)));
                if theme::tool(ui, icon::LESS, t!("Zoom out¦picture"), "-", scale > FARTHEST) {
                    viewer.zoom(scale, 0.8, Vec2::ZERO);
                }
                if line.mark.is_some() {
                    ui.separator();
                    theme::check(ui, &mut viewer.marks, t!("Point out the control"));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(log_ui::first_line(&line.text)).color(look().text)).truncate()).on_hover_text(&line.text);
                });
            });
        });
        let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let middle = rect.center();
        if r.dragged() {
            viewer.scale.get_or_insert(scale);
            viewer.moved += r.drag_delta();
        }
        if let Some(at) = r.hover_pos() {
            let (wheel, pinch) = ctx.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let by = pinch * (wheel * 0.004).exp();
            if by != 1.0 {
                viewer.zoom(scale, by, at - middle);
            }
        }
        if r.double_clicked() {
            if viewer.scale.is_none() { viewer.real(ctx) } else { viewer.fit() }
        }
        scale = viewer.scale.unwrap_or(fitted);
        // Some of it is always there to be brought back.
        let most = (size * scale + rect.size()) / 2.0 - Vec2::splat(40.0);
        viewer.moved = viewer.moved.clamp(-most.max(Vec2::ZERO), most.max(Vec2::ZERO));
        let place = Rect::from_center_size(middle + viewer.moved, size * scale);
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 4.0, look().raised);
        painter.image(texture.id(), place, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        if let Some(m) = line.mark.as_ref().filter(|_| viewer.marks) {
            draw(&painter, place, scale, m);
        }
        r.on_hover_cursor(if viewer.scale.is_some() { egui::CursorIcon::Grab } else { egui::CursorIcon::ZoomIn });
        scale
    });
    let scale = shown.inner;
    let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    if pressed(Key::ArrowLeft) || pressed(Key::ArrowUp) {
        to = step(-1);
    }
    if pressed(Key::ArrowRight) || pressed(Key::ArrowDown) {
        to = step(1);
    }
    if pressed(Key::Plus) || pressed(Key::Equals) {
        viewer.zoom(scale, 1.25, Vec2::ZERO);
    }
    if pressed(Key::Minus) {
        viewer.zoom(scale, 0.8, Vec2::ZERO);
    }
    if pressed(Key::Num0) {
        viewer.fit();
    }
    if pressed(Key::Num1) {
        viewer.real(ctx);
    }
    copy |= ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Copy)));
    if copy {
        v.copy_picture(ctx);
    }
    if let Some(l) = to {
        // The same place and size: what changes from one to the other is seen.
        v.see(Some(t), Some(l));
    }
    if !leave && !shown.should_close() {
        v.viewer = Some(viewer);
    }
}
