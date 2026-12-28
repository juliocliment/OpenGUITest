//! The steps in columns, as in TestComplete: object, operation, value and description.

use super::*;
use eframe::egui::{Align2, CursorIcon, Rect, Sense, Stroke, pos2, vec2};

const NAMES: [&str; 4] = [n!("Object"), n!("Operation"), n!("Value"), n!("Description")];
/// Narrowest column.
const LEAST: f32 = 0.08;
/// With less room there is no description: it is also said when the mouse is on the step.
const ROOM: f32 = 760.0;

/// Where the second column and the following ones begin, as parts of the width.
fn shares(saved: &[f32], wide: bool) -> Vec<f32> {
    let given = match (wide, saved) {
        (true, [a, b, c]) => vec![*a, *b, *c],
        (true, _) => vec![0.34, 0.51, 0.70],
        // The same proportions, without the last one.
        (false, [a, b, c]) => vec![a / c, b / c],
        (false, _) => vec![0.45, 0.71],
    };
    let right = given.iter().enumerate().all(|(i, x)| x.is_finite() && *x >= LEAST + if i > 0 { given[i - 1] } else { 0.0 } && *x <= 1.0 - LEAST);
    if right { given } else { shares(&[], wide) }
}

/// The cells of a step: what goes in the first one, and the others where they begin.
pub(super) fn cells(s: &Step, sentence: &[Part], starts: &[f32]) -> (Line, Vec<(f32, Line)>) {
    let c = describe::columns(s);
    let mut first = Line::default();
    paint_parts(&mut first, s, &c.item);
    let off = |l: &mut Line| {
        if s.disabled {
            l.small(t!("   disabled"), look().faint);
        }
    };
    if c.whole {
        off(&mut first);
        return (first, vec![]);
    }
    let paint = |parts: &[Part]| {
        let mut l = Line::default();
        paint_parts(&mut l, s, parts);
        l
    };
    let (mut operation, value) = (paint(&c.operation), paint(&c.value));
    off(&mut operation);
    let mut out = vec![(starts[0], operation), (starts[1], value)];
    if let Some(at) = starts.get(2) {
        // What someone wrote or, if not, the whole step in words.
        let mut l = Line::default();
        match &s.description {
            Some(d) => l.plain(d, look().dim),
            None => l.plain(&describe::plain(sentence), look().faint),
        };
        out.push((*at, l));
    }
    (first, out)
}

/// A column with a fixed width, before the others: a number or a box.
pub(super) struct Fixed {
    pub name: &'static str,
    pub hint: &'static str,
    pub width: f32,
}

/// Parts of the width that were saved, when they are still good for a table, or the usual ones.
pub(super) fn parts(saved: &[f32], usual: &[f32]) -> Vec<f32> {
    let good = saved.len() == usual.len() && saved.iter().enumerate().all(|(i, x)| x.is_finite() && *x >= LEAST + if i > 0 { saved[i - 1] } else { 0.0 } && *x <= 1.0 - LEAST);
    if good { saved } else { usual }.to_vec()
}

/// Names of the columns of a table, that can be made wider: `parts` is where the second one and the following ones begin, in
/// what the fixed ones leave.
/// Returns it in points, and whether someone has moved one.
pub(super) fn head(ui: &mut Ui, id: &str, fixed: &[Fixed], names: &[(&str, &str)], parts: &mut [f32]) -> (Vec<f32>, bool) {
    // The rows leave room for the bar of the side.
    let width = ui.available_width() - ui.spacing().scroll.bar_width - ui.spacing().scroll.bar_inner_margin;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    let lead: f32 = fixed.iter().map(|f| f.width).sum();
    let room = (width - lead).max(1.0);
    let mut moved = false;
    for i in 0..parts.len() {
        let x = rect.left() + lead + parts[i] * room;
        let r = ui.interact(Rect::from_center_size(pos2(x, rect.center().y), vec2(9.0, rect.height())), ui.scope_id().with((id, "column", i)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) {
            let to = parts.get(i + 1).copied().unwrap_or(1.0) - LEAST;
            let from = if i > 0 { parts[i - 1] } else { 0.0 } + LEAST;
            parts[i] = ((p.x - rect.left() - lead) / room).clamp(from, to);
            moved = true;
        }
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, look().raised);
    let starts: Vec<f32> = parts.iter().map(|p| (lead + p * room).round()).collect();
    let mut x = 0.0;
    for (i, f) in fixed.iter().enumerate() {
        let area = Rect::from_min_size(pos2(rect.left() + x, rect.top()), vec2(f.width, rect.height()));
        painter.text(area.center(), Align2::CENTER_CENTER, f.name, FontId::proportional(12.0), look().dim);
        if !f.hint.is_empty() {
            ui.interact(area, ui.scope_id().with((id, "fixed", i)), Sense::hover()).on_hover_text(f.hint);
        }
        x += f.width;
        painter.vline(rect.left() + x, rect.y_range(), Stroke::new(1.0, look().line));
    }
    for (i, (name, hint)) in names.iter().enumerate().take(starts.len() + 1) {
        let from = if i == 0 { lead } else { starts[i - 1] };
        if i > 0 {
            painter.vline(rect.left() + from, rect.y_range(), Stroke::new(1.0, look().line));
        }
        // Cut before the next one begins.
        let mut job = egui::text::LayoutJob::simple_singleline((*name).into(), FontId::proportional(12.0), look().dim);
        job.wrap = egui::text::TextWrapping { max_width: (starts.get(i).map_or(width, |s| *s) - from - 12.0).max(10.0), max_rows: 1, break_anywhere: true, ..Default::default() };
        let galley = painter.layout_job(job);
        let text = Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + from + 7.0, rect.center().y), galley.size());
        painter.galley(text.min, galley, look().dim);
        if !hint.is_empty() {
            ui.interact(text, ui.scope_id().with((id, "name", i)), Sense::hover()).on_hover_text(*hint);
        }
    }
    (starts, moved)
}

impl Studio {
    /// Names of the columns, that can be made wider. Returns where they begin.
    pub(super) fn columns_head(&mut self, ui: &mut Ui) -> Vec<f32> {
        let width = ui.available_width() - ui.spacing().scroll.bar_width - ui.spacing().scroll.bar_inner_margin;
        let end = Rect::from_min_size(ui.cursor().min, vec2(width, 22.0));
        let described = width >= ROOM && !self.recent.no_description;
        let mut parts = shares(&self.recent.columns, described);
        let (starts, moved) = head(ui, "steps", &[], &NAMES.map(|n| (t!(n), "")), &mut parts);
        if moved {
            self.recent.columns = match (parts.as_slice(), self.recent.columns.as_slice()) {
                ([a, b], [_, _, c]) => vec![a * c, b * c, *c],
                ([a, b], _) => vec![a * 0.7, b * 0.7, 0.7],
                (all, _) => all.to_vec(),
            };
        }
        if described && theme::end_tool(ui, end, icon::CLOSE, t!("Hide the description")) {
            self.recent.no_description = true;
            self.recent.save();
            self.message = Some((true, t!("The description is shown again from the View menu").into()));
        }
        starts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_always_have_room() {
        assert_eq!(shares(&[0.3, 0.5, 0.8], true), [0.3, 0.5, 0.8]);
        assert_eq!(shares(&[0.2, 0.4, 0.8], false), [0.25, 0.5]);
        for bad in [&[0.5, 0.5, 0.6][..], &[0.1, 0.2], &[f32::NAN, 0.5, 0.6], &[0.3, 0.5, 1.4], &[]] {
            assert_eq!(shares(bad, true).len(), 3, "{bad:?}");
            assert_eq!(shares(bad, true), shares(&[], true));
        }
    }
}
