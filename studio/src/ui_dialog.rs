//! The frame that all the small windows share: what it is about at the top, its contents, and the buttons at the bottom.

use super::*;
use eframe::egui::{Context, Id, Modal, Sense, Shadow, Stroke, vec2};

pub(super) struct Head<'a> {
    pub icon: &'a str,
    pub shade: Color32,
    pub title: &'a str,
    /// A line below; empty when there is nothing else to say.
    pub about: &'a str,
}

/// Shows a window in the middle, with the rest dimmed. Returns what its contents say, and whether it has been left with `Esc`
/// or by pressing outside.
pub(super) fn dialog<R>(ctx: &Context, name: &str, width: f32, head: Head, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    bare(ctx, name, width, |ui| {
        show_head(ui, head);
        ui.add_space(14.0);
        add(ui)
    })
}

/// The same, without anything at the top.
pub(super) fn bare<R>(ctx: &Context, name: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let frame = Frame::new().fill(look().panel).corner_radius(10.0).stroke(Stroke::new(1.0, look().line)).inner_margin(Margin { left: 22, right: 22, top: 20, bottom: 18 })
        .shadow(Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(110) });
    let shown = Modal::new(Id::unique(name)).frame(frame).backdrop_color(Color32::from_black_alpha(110)).show(ctx, |ui| {
        ui.set_width(width.min(ctx.content_rect().width() - 80.0));
        add(ui)
    });
    let leave = shown.should_close();
    (shown.inner, leave)
}

fn show_head(ui: &mut Ui, head: Head) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, head.shade.gamma_multiply(0.16));
        theme::paint_symbol(ui.painter(), rect.center(), head.icon, 18.0, head.shade);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if head.about.is_empty() {
                ui.add_space(8.0);
            }
            ui.add(egui::Label::new(RichText::new(head.title).font(FontId::new(16.0, theme::bold())).color(look().strong)).truncate());
            if !head.about.is_empty() {
                ui.add(egui::Label::new(RichText::new(head.about).color(look().dim)).wrap());
            }
        });
    });
}

/// The buttons: at the left, what is apart from the others; at the right, from the last one to the first one.
pub(super) fn foot(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.add_space(18.0);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
        left(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            right(ui);
        });
    });
}

/// What is expected to be done.
pub(super) fn main(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).color(Color32::WHITE)).fill(look().primary).min_size(vec2(96.0, 32.0))
}

pub(super) fn other(text: &str) -> Button<'_> {
    Button::new(text).min_size(vec2(96.0, 32.0))
}

/// What loses something.
pub(super) fn danger(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).color(look().bad)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, look().bad.gamma_multiply(0.5))).min_size(vec2(96.0, 32.0))
}

/// Name of what is asked for, above its box.
pub(super) fn label(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).small().color(look().dim));
}

pub(super) fn note(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(text).small().color(look().dim)).wrap());
}

/// Icon of a file, by what it is.
fn of_file(file: &Path) -> (&'static str, Color32) {
    match file.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("tckdtest") => (icon::TEST, look().accent),
        Some("sd" | "js" | "sj" | "svb" | "py" | "scs" | "scpp") => (icon::CODE, look().violet),
        Some("tctbl") => (icon::TABLE, look().good),
        Some("mds") => (icon::PROJECT, look().warn),
        Some("pjs") => (icon::SUITE, look().accent),
        Some("tcnm") => (icon::CONTROL, look().accent),
        Some("tctas") => (icon::APPS, look().accent),
        _ => (icon::PAGE, look().dim),
    }
}

/// A list of files: their names, and where they are from a folder.
pub(super) fn files(ui: &mut Ui, list: &[PathBuf], home: Option<&Path>) {
    Frame::new().fill(look().back).corner_radius(6.0).inner_margin(Margin::symmetric(6, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("files").max_height(8.5 * ROW).auto_shrink([false, true]).show(ui, |ui| {
            for f in list {
                let (symbol, shade) = of_file(f);
                let mut line = Line::default();
                line.plain(&f.file_name().unwrap_or_default().to_string_lossy(), look().text);
                let folder = f.parent().unwrap_or(Path::new(""));
                let folder = home.and_then(|h| folder.strip_prefix(h).ok()).unwrap_or(folder);
                line.small(&format!("   {}", folder.display()), look().faint);
                theme::row(ui, Row::flat(symbol, shade, line)).response.on_hover_text(f.display().to_string());
            }
        });
    });
}
