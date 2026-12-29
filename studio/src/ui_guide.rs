//! The window of the guides: which one, its index at the left, and what it says.

use super::*;
use eframe::egui::vec2;
use openguitest_studio::guide::{self, Block, Span, To};

/// What is being read.
#[derive(Default)]
pub(super) struct Reading {
    guide: usize,
    /// A title to go to; nothing in it, the beginning.
    go: Option<String>,
}

/// A page is not easier to read when it is wider.
const WIDE: f32 = 860.0;

impl Studio {
    pub(super) fn open_guide(&mut self, guide: usize) {
        self.reading = Some(Reading { guide, go: Some(String::new()) });
    }

    pub(super) fn guide_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.reading.take() else { return };
        let all = guide::all();
        let (mut close, mut to) = (false, None);
        // What is new has its own window: it is not one more of the guides.
        let news = r.guide == guide::CHANGES;
        let head = dialog_ui::Head { icon: if news { icon::LIST } else { icon::PAGE }, shade: look().accent, title: if news { t!("What is new") } else { t!("User guide") }, about: t!("It is only in English") };
        let area = ctx.content_rect();
        let (_, leave) = dialog_ui::dialog(ctx, "guide", (area.width() - 120.0).min(1200.0), head, |ui| {
            if !news { ui.horizontal(|ui| {
                for (i, name) in [t!("Studio"), t!("Runner"), t!("Comparison with TestComplete")].into_iter().enumerate() {
                    if ui.selectable_label(r.guide == i, name).clicked() {
                        to = Some(To::Guide(i, String::new()));
                    }
                }
            }); }
            ui.add_space(8.0);
            let high = (area.height() - 260.0).max(200.0);
            let blocks = &all[r.guide].blocks;
            // Each side in its own place: the page does not know how high the window is.
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), egui::Sense::hover());
            let (left, right) = rect.split_left_right_at_x(rect.left() + 230.0);
            let side = |ui: &mut Ui, rect: egui::Rect| {
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
                ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                ui
            };
            ui.painter().vline(right.left() + 4.0, rect.y_range(), egui::Stroke::new(1.0, look().line));
            let mut index = side(ui, left);
            ScrollArea::vertical().id_salt("guide index").auto_shrink([false, false]).show(&mut index, |ui| {
                for b in blocks {
                    let Block::Title(2, name, title) = b else { continue };
                    if ui.add(egui::Link::new(RichText::new(guide::plain(title)).color(look().text))).clicked() {
                        to = Some(To::Guide(r.guide, name.clone()));
                    }
                }
            });
            let go = r.go.take();
            let mut page = side(ui, right.with_min_x(right.left() + 18.0));
            let mut pages = ScrollArea::vertical().id_salt(("guide", r.guide)).auto_shrink([false, false]);
            if go.as_ref().is_some_and(String::is_empty) {
                pages = pages.vertical_scroll_offset(0.0);
            }
            pages.show(&mut page, |ui| {
                ui.set_max_width(WIDE.min(ui.available_width() - 14.0));
                paint(ui, blocks, go.as_deref().filter(|g| !g.is_empty()), &mut to);
                ui.add_space(24.0);
            });
            dialog_ui::foot(ui, |_| {}, |ui| close = ui.add(dialog_ui::main(t!("Close¦button"))).clicked());
        });
        match to {
            Some(To::Guide(guide, title)) => (r.guide, r.go) = (guide, Some(title)),
            Some(To::Web(address)) => run_ui::open_outside(Path::new(&address)),
            None => {}
        }
        if !(close || leave) {
            self.reading = Some(r);
        }
    }
}

pub(super) fn paint(ui: &mut Ui, blocks: &[Block], go: Option<&str>, to: &mut Option<To>) {
    for b in blocks {
        match b {
            Block::Title(level, name, title) => {
                ui.add_space(if *level == 1 { 0.0 } else { 14.0 });
                let size = [24.0, 19.0, 16.0, 14.5][level - 1];
                let r = ui.add(egui::Label::new(RichText::new(guide::plain(title)).font(FontId::new(size, theme::bold())).color(look().strong)).wrap());
                if go == Some(name) {
                    r.scroll_to_me(Some(Align::Min));
                }
                if *level == 2 {
                    ui.painter().hline(ui.max_rect().x_range(), r.rect.bottom() + 3.0, egui::Stroke::new(1.0, look().line));
                }
                ui.add_space(6.0);
            }
            Block::Text(spans) => {
                sentence(ui, spans, to);
                ui.add_space(6.0);
            }
            Block::Code(code) => {
                Frame::new().fill(look().field).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(code).monospace().color(look().text)).wrap().selectable(true));
                });
                ui.add_space(8.0);
            }
            Block::List(numbers, entries) => {
                for (i, inside) in entries.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(vec2(18.0, 18.0), Layout::right_to_left(Align::Min), |ui| {
                            ui.label(RichText::new(if *numbers { format!("{}.", i + 1) } else { "•".into() }).color(look().dim));
                        });
                        ui.vertical(|ui| paint(ui, inside, go, to));
                    });
                }
                ui.add_space(2.0);
            }
            Block::Table(rows) => {
                table(ui, rows, to);
                ui.add_space(8.0);
            }
        }
    }
}

/// How wide each column of a table is: what it needs and, when all of them do not fit, a part of what there is.
fn widths(rows: &[Vec<Vec<Span>>], room: f32) -> Vec<f32> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let need: Vec<f32> = (0..count).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| guide::plain(s).chars().count()).max().unwrap_or(0) as f32 * 7.6 + 22.0).collect();
    let all: f32 = need.iter().sum();
    if all <= room {
        return need;
    }
    // The narrow ones have what they need, and the wide ones share the rest.
    let equal = room / count.max(1) as f32;
    let small: f32 = need.iter().filter(|n| **n <= equal).sum();
    let big: f32 = need.iter().filter(|n| **n > equal).sum();
    need.iter().map(|n| if *n <= equal { *n } else { (room - small) * n / big }).collect()
}

fn table(ui: &mut Ui, rows: &[Vec<Vec<Span>>], to: &mut Option<To>) {
    let widths = widths(rows, ui.available_width());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for (n, row) in rows.iter().enumerate() {
            let r = ui.horizontal_top(|ui| {
                for (cell, wide) in row.iter().zip(&widths) {
                    ui.allocate_ui_with_layout(vec2(*wide, 10.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(*wide);
                        Frame::new().inner_margin(Margin { left: 6, right: 8, top: 4, bottom: 4 }).show(ui, |ui| {
                            ui.set_width(wide - 14.0);
                            if n == 0 && !guide::plain(cell).chars().any(|c| mark(c).is_some()) {
                                ui.add(egui::Label::new(RichText::new(guide::plain(cell)).small().color(look().dim)).wrap());
                            } else {
                                sentence(ui, cell, to);
                            }
                        });
                    });
                }
            }).response.rect;
            ui.painter().hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, look().line));
        }
    });
}

/// The marks of the comparison, that the letters of the window do not have.
fn mark(c: char) -> Option<(&'static str, Color32)> {
    match c {
        '✅' => Some((icon::DONE, look().good)),
        '🟡' => Some((icon::WARNING, look().warn)),
        '❌' => Some((icon::CLOSE, look().bad)),
        _ => None,
    }
}

/// How much of something there is, written with blocks: all, a part, and nothing.
fn bar(ui: &mut Ui, text: &str) -> bool {
    if text.is_empty() || !text.chars().all(|c| "█▒░".contains(c)) {
        return false;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(72.0, 16.0), egui::Sense::hover());
    let rect = rect.shrink2(vec2(0.0, 4.0));
    let one = rect.width() / text.chars().count() as f32;
    ui.painter().rect_filled(rect, 2.0, look().line);
    for (i, c) in text.chars().enumerate().filter(|(_, c)| *c != '░') {
        let part = egui::Rect::from_min_size(egui::pos2(rect.left() + i as f32 * one, rect.top()), vec2(one, rect.height()));
        ui.painter().rect_filled(part, 0.0, if c == '█' { look().good } else { look().warn });
    }
    true
}

/// Words with their looks, one after another as a single text.
fn sentence(ui: &mut Ui, spans: &[Span], to: &mut Option<To>) {
    if bar(ui, &guide::plain(spans)) {
        return;
    }
    // Each mark apart from the words around it.
    let mut own: Vec<Span> = Vec::new();
    for s in spans {
        for piece in s.text.split_inclusive(|c| mark(c).is_some()) {
            let last = piece.chars().last().filter(|c| mark(*c).is_some() && !s.code);
            let words = &piece[..piece.len() - last.map_or(0, char::len_utf8)];
            own.extend([words.to_string()].into_iter().chain(last.map(String::from)).filter(|t| !t.is_empty()).map(|text| Span { text, ..s.clone() }));
        }
    }
    let spans = &own;
    ui.scope(|ui| {
        // Before the row begins: it would be as high as a button.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
            // What goes together is one text: only the links and the marks are apart.
            let mut words = egui::text::LayoutJob::default();
            let say = |ui: &mut Ui, words: &mut egui::text::LayoutJob| {
                if !words.is_empty() {
                    ui.add(egui::Label::new(std::mem::take(words)).wrap().selectable(true));
                }
            };
            for s in spans {
                if let Some((symbol, shade)) = s.text.chars().next().and_then(mark) {
                    say(ui, &mut words);
                    ui.label(theme::symbol(symbol, 13.0, shade));
                    continue;
                }
                let (font, shade) = if s.code { (egui::TextStyle::Monospace.resolve(ui.style()), look().violet) } else if s.bold { (FontId::new(14.0, theme::bold()), look().strong) } else { (FontId::proportional(14.0), look().text) };
                // All over the same line, though their letters are not as high.
                let format = egui::TextFormat { font_id: font, color: if s.to.is_some() { look().accent } else { shade }, italics: s.slanted, valign: Align::Max, ..Default::default() };
                match &s.to {
                    Some(t) => {
                        say(ui, &mut words);
                        let mut link = egui::text::LayoutJob::default();
                        link.append(&s.text, 0.0, format);
                        let r = ui.link(link);
                        let r = if let To::Web(address) = t { r.on_hover_text(address) } else { r };
                        if r.clicked() {
                            *to = Some(t.clone());
                        }
                    }
                    None => words.append(&s.text, 0.0, format),
                }
            }
            say(ui, &mut words);
        });
    });
}
