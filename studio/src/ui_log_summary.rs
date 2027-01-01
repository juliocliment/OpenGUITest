//! The summary of a log: how it went in all, and its tests in a table.

use super::log_ui::{How, LogView};
use super::*;
use eframe::egui::{CursorIcon, Rect, Sense, Stroke, pos2, vec2};

const HOWS: [How; 4] = [How::Bad, How::Warned, How::Good, How::Skipped];

impl How {
    pub(super) fn look(self) -> (&'static str, Color32, &'static str) {
        match self {
            How::Bad => (icon::BADLY, look().bad, t!("With errors")),
            How::Warned => (icon::WARNED, look().alert, t!("With warnings")),
            How::Good => (icon::WELL, look().good, t!("Passed")),
            How::Skipped => (icon::QUESTION, look().faint, t!("Not run")),
        }
    }
}

/// `00:01:03`
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// By what the tests are arranged, and whether it is backwards.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Order {
    AsRun,
    Name,
    Project,
    Seconds,
}

pub(super) struct Table {
    /// Only those that went so.
    pub only: Option<How>,
    order: Order,
    backwards: bool,
    /// What is known of the run itself is unfolded.
    general: bool,
    parts: Vec<f32>,
}

impl Default for Table {
    fn default() -> Table {
        Table { only: None, order: Order::AsRun, backwards: false, general: false, parts: vec![] }
    }
}

/// A row: a test, or one of its errors.
enum Shown {
    Test(usize),
    Error(usize, usize),
    /// A scenario of a test.
    Part(usize, openguitest_studio::trace::Part),
}

/// Parts of a circle, from the top and as a clock goes.
fn pie(ui: &mut Ui, size: f32, parts: &[(usize, Color32)]) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let (middle, radius) = (rect.center(), size / 2.0);
    let total: usize = parts.iter().map(|p| p.0).sum();
    let painter = ui.painter();
    if total == 0 {
        painter.circle_filled(middle, radius, look().line);
        return;
    }
    let mut from = 0.0;
    for (n, shade) in parts.iter().filter(|p| p.0 > 0) {
        if *n == total {
            painter.circle_filled(middle, radius, *shade);
            return;
        }
        let to = from + *n as f32 / total as f32;
        // In pieces that are never concave.
        let pieces = ((to - from) * 60.0).ceil().max(1.0) as usize;
        let at = |i: usize| {
            let turn = (from + (to - from) * i as f32 / pieces as f32) * std::f32::consts::TAU;
            middle + vec2(turn.sin(), -turn.cos()) * radius
        };
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(middle, *shade);
        (0..=pieces).for_each(|i| mesh.colored_vertex(at(i), *shade));
        (0..pieces as u32).for_each(|i| mesh.add_triangle(0, i + 1, i + 2));
        painter.add(mesh);
        // Its edge, softened.
        painter.add(egui::Shape::line((0..=pieces).map(at).collect(), Stroke::new(1.0, *shade)));
        from = to;
    }
}

pub(super) fn show(ui: &mut Ui, v: &mut LogView) {
    let counts = HOWS.map(|h| v.hows.iter().filter(|x| **x == h).count());
    ui.label(RichText::new(t!("Summary of the run")).font(FontId::proportional(20.0)).color(look().text));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        // From the good ones on, as a clock goes.
        pie(ui, 104.0, &[2, 3, 0, 1].map(|i| (counts[i], HOWS[i].look().1)));
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(&v.title).font(FontId::new(17.0, theme::bold())).color(look().strong));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let run = v.hows.len() - counts[3];
                let unstable = v.again.iter().flatten().filter(|a| a.good).count();
                let all = [(t!("Tests run"), run, look().strong, true), (t!("With errors"), counts[0], look().bad, true), (t!("With warnings"), counts[1], look().alert, true), (t!("Passed"), counts[2], look().good, true), (t!("Not run"), counts[3], look().faint, counts[3] > 0), (t!("Unstable"), unstable, look().warn, unstable > 0)];
                for (name, n, shade, _) in all.into_iter().filter(|a| a.3) {
                    let (dot, _) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.5, shade);
                    ui.label(RichText::new(format!("{name}:")).color(look().dim));
                    ui.label(RichText::new(n.to_string()).font(FontId::new(14.0, theme::bold())).color(look().strong));
                    ui.add_space(12.0);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new(t!("Duration:")).color(look().dim));
                ui.label(RichText::new(clock(v.past.seconds)).font(FontId::new(14.0, theme::bold())).color(look().strong));
            });
        });
    });
    ui.add_space(14.0);
    general(ui, v);
    ui.add_space(12.0);
    filters(ui, v, counts);
    table(ui, v);
}

fn general(ui: &mut Ui, v: &mut LogView) {
    Frame::new().fill(look().panel).stroke(Stroke::new(1.0, look().line)).inner_margin(Margin::symmetric(4, 2)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut line = Line::default();
        line.plain(t!("General"), look().text);
        let r = theme::row(ui, Row { fold: Some(v.table.general), mark: look().dim, icon: icon::INFO, line, ..Default::default() });
        if r.response.clicked() || r.fold_clicked {
            v.table.general = !v.table.general;
        }
        if v.table.general {
            let p = &v.past;
            let mut projects: Vec<&str> = Vec::new();
            v.tests.iter().for_each(|t| if !projects.contains(&t.project.as_str()) { projects.push(&t.project) });
            let begun = p.started.as_ref().map(|s| s.text());
            let all = [("Suite", p.suite.clone()), (t!("Made with"), match &p.version { _ if p.testcomplete => "TestComplete".into(), Some(v) => format!("OpenGUITest Runner {v}"), None => "OpenGUITest Runner".into() }), (t!("Projects"), projects.join(", ")), (t!("Began"), begun.unwrap_or_else(|| t!("not known").into())), (t!("Ended"), p.finished()), (t!("Folder"), p.folder.display().to_string())];
            egui::Grid::new(t!("general log")).num_columns(2).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
                for (name, value) in all {
                    ui.label(RichText::new(format!("          {name}")).color(look().dim));
                    ui.add(egui::Label::new(RichText::new(value).color(look().text)).selectable(true).truncate());
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
        }
    });
}

/// The boxes above the table: how many went in each way. One of them leaves only those.
fn filters(ui: &mut Ui, v: &mut LogView, counts: [usize; 4]) {
    // Those that ran: the others are apart.
    let total = v.hows.len() - counts[3];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let all = std::iter::once((None, total)).chain(HOWS.iter().zip(counts).map(|(h, n)| (Some(*h), n)));
        for (how, n) in all.filter(|(h, n)| *h != Some(How::Skipped) || *n > 0) {
            let (symbol, shade, name) = how.map_or((icon::LIST, look().accent, t!("Run¦count")), How::look);
            let (chosen, some) = (v.table.only == how, n > 0);
            let of = |text: String, font: FontId, shade: Color32| ui.painter().layout_no_wrap(text, font, shade);
            let texts = [
                of(format!("{name}: "), FontId::proportional(14.0), if some { look().text } else { look().faint }),
                of(n.to_string(), FontId::new(14.0, theme::bold()), if some { look().strong } else { look().faint }),
                of(if some && how.is_some_and(|h| h != How::Skipped) { format!("  ({} %)", (n * 100 + total / 2) / total.max(1)) } else { String::new() }, FontId::proportional(13.0), look().dim),
            ];
            let width: f32 = texts.iter().map(|t| t.size().x).sum();
            let (rect, r) = ui.allocate_exact_size(vec2(width + 52.0, 34.0), if some { Sense::click() } else { Sense::hover() });
            let painter = ui.painter();
            let back = if chosen { look().selected } else if r.hovered() && some { look().hover } else { Color32::TRANSPARENT };
            painter.rect(rect, 0.0, back, Stroke::new(1.0, if chosen { look().accent } else { look().line }), egui::StrokeKind::Inside);
            theme::paint_symbol(painter, pos2(rect.left() + 20.0, rect.center().y), symbol, 15.0, if some { shade } else { look().faint });
            let mut x = rect.left() + 36.0;
            for t in texts {
                let size = t.size();
                painter.galley(pos2(x, rect.center().y - size.y / 2.0), t, look().text);
                x += size.x;
            }
            if r.clicked() {
                v.table.only = how;
            }
        }
    });
}

fn table(ui: &mut Ui, v: &mut LogView) {
    let several = v.tests.windows(2).any(|w| w[0].project != w[1].project);
    let columns: Vec<(&str, Order)> = [("Test", Order::Name)].into_iter().chain(several.then_some((t!("Project"), Order::Project))).chain([(t!("Began"), Order::AsRun), (t!("Duration"), Order::Seconds)]).collect();
    let usual: &[f32] = if several { &[0.46, 0.7, 0.87] } else { &[0.66, 0.86] };
    v.table.parts = columns_ui::parts(&v.table.parts, usual);
    let names: Vec<String> = columns.iter().map(|(n, o)| if v.table.order == *o { format!("{n} {}", if v.table.backwards { "▼" } else { "▲" }) } else { (*n).to_string() }).collect();
    let names: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "")).collect();
    // Below the edges of the columns, that are to be dragged.
    let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 22.0));
    let r = ui.interact(area, ui.scope_id().with("log order"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let (starts, _) = columns_ui::head(ui, "log table", &[], &names, &mut v.table.parts);
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) {
        let order = columns[starts.iter().filter(|s| area.left() + **s < p.x).count()].1;
        // What takes the longest is what is looked for.
        (v.table.backwards, v.table.order) = (if v.table.order == order { !v.table.backwards } else { order == Order::Seconds }, order);
    }
    let mut tests: Vec<usize> = (0..v.tests.len()).filter(|t| v.table.only.map_or(v.hows[*t] != How::Skipped, |h| v.hows[*t] == h)).collect();
    match v.table.order {
        Order::AsRun => {}
        Order::Name => tests.sort_by_key(|t| folded(&v.tests[*t].name)),
        Order::Project => tests.sort_by_key(|t| folded(&v.tests[*t].project)),
        Order::Seconds => tests.sort_by(|a, b| v.tests[*a].seconds.total_cmp(&v.tests[*b].seconds)),
    }
    if v.table.backwards {
        tests.reverse();
    }
    let rows: Vec<Shown> = tests.into_iter().flat_map(|t| {
        // Each error goes below its scenario, when the test is a file of them.
        let (parts, errors) = (&v.scenes[t], v.tests[t].errors());
        let loose = errors.iter().filter(|l| !parts.iter().any(|p| (p.line..p.end).contains(l))).map(|l| Shown::Error(t, *l)).collect::<Vec<_>>();
        let inside = parts.iter().flat_map(|p| std::iter::once(Shown::Part(t, p.clone())).chain(errors.iter().filter(|l| (p.line..p.end).contains(l)).map(|l| Shown::Error(t, *l)).collect::<Vec<_>>())).collect::<Vec<_>>();
        std::iter::once(Shown::Test(t)).chain(loose).chain(inside).collect::<Vec<_>>()
    }).collect();
    let mut to = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt("log table").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
        for row in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
            match row {
                Shown::Test(t) => {
                    let (r, how) = (&v.tests[*t], v.hows[*t]);
                    let (symbol, mark, _) = how.look();
                    let mut line = Line::default();
                    line.plain(&r.name, if r.skipped { look().faint } else { look().accent });
                    match &v.again[*t] {
                        Some(a) if a.good => { line.small(t!("   unstable: it went well when repeated"), look().warn); }
                        Some(_) => { line.small(t!("   it fails when repeated too"), look().bad); }
                        None => {}
                    }
                    let plain = |text: &str| { let mut l = Line::default(); l.plain(text, look().text); l };
                    let began = r.started.as_ref().map_or(String::new(), |s| s.text());
                    let mut texts = vec![plain(&began), plain(&if r.skipped { t!("not run").into() } else { clock(r.seconds) })];
                    if several {
                        texts.insert(0, plain(&r.project));
                    }
                    let done = theme::row(ui, Row { mark, icon: symbol, tight: true, line, cells: starts.iter().copied().zip(texts).collect(), ..Default::default() }).response;
                    if done.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(&r.name).clicked() {
                        to = Some((*t, None));
                    }
                }
                Shown::Part(t, p) => {
                    let (began, time) = (v.tests[*t].started.as_ref().map_or(String::new(), |s| s.after(v.tests[*t].log[p.line].seconds)), clock(p.seconds));
                    let plain = |text: &str| { let mut l = Line::default(); l.plain(text, look().dim); l };
                    let mut texts = vec![plain(&began), plain(&time)];
                    if several {
                        texts.insert(0, Line::default());
                    }
                    let row = Row { depth: 1, right: String::new(), cells: starts.iter().copied().zip(texts).collect(), ..log_ui::part_row(p) };
                    if theme::row(ui, row).response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(&p.name).clicked() {
                        to = Some((*t, Some(p.line)));
                    }
                }
                Shown::Error(t, l) => {
                    let said = &v.tests[*t].log[*l].text;
                    let mut line = Line::default();
                    line.small(log_ui::first_line(said), look().bad);
                    let done = theme::row(ui, Row { depth: 1, tight: true, mark: look().bad, icon: icon::ERROR, line, ..Default::default() }).response;
                    if done.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(said).clicked() {
                        to = Some((*t, Some(*l)));
                    }
                }
            }
        }
    });
    if let Some((t, l)) = to {
        v.see(Some(t), l);
    }
}
