//! Script editor.

use super::*;
use eframe::egui::{Galley, Id, Rect, Stroke, TextFormat, pos2, text::{CCursor, CCursorRange, LayoutJob}, vec2};
use super::offers_ui::Offered;
use openguitest_studio::complete::{self, Names};
use openguitest_studio::languages::{self, Language};
use openguitest_studio::script::{self, Fold, Piece, Problem};
use openguitest_studio::session::Use;
use openguitest_studio::syntax::Unit;
use std::collections::HashMap;
use std::sync::Arc;

/// What the menu of the text asks for.
#[derive(Clone, Copy, PartialEq)]
enum Wish {
    Cut,
    Copy,
    Paste,
    All,
    Undo,
    Redo,
    Lines(Change),
    /// With the routine of the cursor, or with the name that is there.
    Run,
    Plan,
    Uses,
    Declaration,
    Stop,
}

/// What is done to whole lines.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Change {
    /// Comments them or, when all of them are, leaves them without it.
    Comment,
    Indent,
    Outdent,
}

pub(super) struct ScriptView {
    pub(super) file: PathBuf,
    pub(super) project: usize,
    /// What is in the box. It reaches the session when the box loses the focus or something else is done.
    pub(super) text: String,
    changed: bool,
    /// The text with its colours, and how long it was.
    job: LayoutJob,
    /// What can be folded, and the first lines of what is.
    folds: Vec<Fold>,
    pub(super) folded: Vec<usize>,
    /// The text when it was coloured.
    seen: String,
    pub(super) routines: Vec<script::Place>,
    pub(super) problems: Vec<Problem>,
    units: HashMap<String, Unit>,
    /// Place to go to, and whether its line is marked.
    pub(super) go: Option<usize>,
    pub(super) cursor: usize,
    pub(super) find: String,
    /// What has been found and is being seen: its first character.
    current: Option<usize>,
    /// Going to a place does not take the focus away from the box to look for something.
    stay: bool,
    /// Number of the line to go to, while it is written.
    line: String,
    /// What is chosen in the text: pressing a button takes it away.
    chosen: Option<CCursorRange>,
    /// The text has been changed from outside of the box: what the box remembers to undo is of no use.
    fresh: bool,
    /// What was chosen when its menu was opened.
    held: Option<CCursorRange>,
    /// The routines that cannot run by themselves, and the parameter that each one needs.
    needs: Vec<(String, String)>,
    uses: Option<(String, Vec<Use>)>,
    /// What there is in the project to be typed. It is read when the box is entered.
    names: Option<Names>,
    pub(super) offered: Option<Offered>,
    /// The control whose members were wanted, and whether the list was asked for.
    pub(super) wants: Option<(String, bool)>,
    /// One that has been clicked: where its word begins, and what goes there.
    picked: Option<(usize, String)>,
    /// The button that clicked it has not been let go: the box would lose the focus then.
    holding: bool,
}

/// The lines that are not seen, counting from 0: those below the ones that are folded.
fn hidden(folds: &[Fold], folded: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for f in folds.iter().filter(|f| folded.contains(&f.head)) {
        match out.last_mut().filter(|o| f.head < o.end) {
            // Inside another one that is folded too.
            Some(o) => o.end = o.end.max(f.last + 1),
            None => out.push(f.head + 1..f.last + 1),
        }
    }
    out
}

/// What can be folded: only the blocks of DelphiScript are known.
fn folds(file: &Path, text: &str) -> Vec<Fold> {
    if Language::of(file).is_some() { vec![] } else { script::folds(text) }
}

/// A text with its colours. Every line has the same height, whatever it has, but for the folded ones: they are still there,
/// so that the cursor, the searches and what is undone do not know about them, and take no room.
fn coloured(file: &Path, text: &str, hidden: &[std::ops::Range<usize>]) -> LayoutJob {
    let font = FontId::monospace(13.5);
    let mut job = LayoutJob::default();
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    // The height of an empty line is that of the line break before it.
    let place = |line: usize| starts.get(line).map_or(text.len(), |s| s - 1);
    let gone: Vec<std::ops::Range<usize>> = hidden.iter().map(|h| place(h.start)..place(h.end)).collect();
    let mut next = 0;
    let mut add = |r: std::ops::Range<usize>, color: Color32| {
        let mut at = r.start;
        while at < r.end {
            while gone.get(next).is_some_and(|g| g.end <= at) {
                next += 1;
            }
            let (to, seen) = match gone.get(next) {
                Some(g) if g.start <= at => (g.end.min(r.end), false),
                Some(g) => (g.start.min(r.end), true),
                None => (r.end, true),
            };
            job.append(&text[at..to], 0.0, if seen {
                TextFormat { font_id: font.clone(), color, line_height: Some(19.0), ..Default::default() }
            } else {
                TextFormat { font_id: FontId::monospace(1.0), color: Color32::TRANSPARENT, line_height: Some(0.0), ..Default::default() }
            });
            at = to;
        }
    };
    let mut at = 0;
    for (r, piece) in languages::pieces(file, text) {
        add(at..r.start, look().text);
        add(r.clone(), match piece {
            Piece::Keyword => look().keyword,
            Piece::Name => look().strong,
            Piece::Text => look().value,
            Piece::Number => look().code,
            Piece::Comment => look().comment,
            Piece::Symbol => look().dim,
        });
        at = r.end;
    }
    add(at..text.len(), look().text);
    job.wrap.max_width = f32::INFINITY;
    job
}

impl ScriptView {
    /// What the open program has said changes what is being offered.
    pub(super) fn learned(&mut self, live: HashMap<String, Vec<complete::Offer>>) {
        let Some(n) = &mut self.names else { return };
        n.live = live;
        if let Some(o) = &self.offered {
            let asked = o.asked;
            self.offered = complete::at_in(n, &self.file, &name_of(&self.file), &self.text, self.cursor, asked).map(|all| Offered { all, at: 0, asked });
        }
    }

    /// Goes to a place without taking the focus.
    pub(super) fn show_place(&mut self, at: usize) {
        let line = self.text[..at.min(self.text.len())].matches('\n').count();
        self.uncover(line);
        (self.go, self.stay) = (Some(at), true);
    }

    fn new(file: &Path, project: usize, text: String, units: HashMap<String, Unit>) -> ScriptView {
        let mut v = ScriptView {
            file: file.into(), project, text, changed: false, job: LayoutJob::default(), folds: vec![], folded: vec![], seen: String::new(), routines: vec![], problems: vec![], units, go: None, cursor: 0,
            find: String::new(), current: None, stay: false, line: String::new(), chosen: None, fresh: false, held: None, needs: vec![], uses: None, names: None, offered: None, wants: None, picked: None, holding: false,
        };
        v.look();
        v
    }

    /// Colours, routines and problems of the text as it is now.
    pub(super) fn look(&mut self) {
        self.folds = folds(&self.file, &self.text);
        self.folded = script::moved_folds(&self.folded, &self.seen, &self.text);
        self.folded.retain(|l| self.folds.iter().any(|f| f.head == *l));
        self.seen.clone_from(&self.text);
        self.job = coloured(&self.file, &self.text, &hidden(&self.folds, &self.folded));
        let foreign = Language::of(&self.file).is_some();
        self.needs = languages::unit(&self.file, "", &self.text).map_or(vec![], |u| u.routines.iter().filter_map(|r| Some((r.name.clone(), r.params.iter().find(|p| p.default.is_none())?.name.clone()))).collect());
        self.routines = if foreign { languages::places(&self.file, &self.text) } else { script::routines(&self.text) };
        // Of the other languages, only their engine knows: it is asked for when it is shown.
        if !foreign {
            self.problems = script::problems(&name_of(&self.file), &self.text, &self.units);
        }
    }

    #[cfg(test)]
    pub(super) fn go_for_tests(&mut self, at: usize) {
        self.go = Some(at);
    }

    /// Folds a line or, when it is, opens it.
    fn fold(&mut self, head: usize) {
        match self.folded.iter().position(|l| *l == head) {
            Some(i) => drop(self.folded.remove(i)),
            None => self.folded.push(head),
        }
        self.look();
    }

    /// All the routines, with what is in them, or nothing.
    fn fold_all(&mut self, fold: bool) {
        self.folded = if fold { self.folds.iter().filter(|f| f.routine).map(|f| f.head).collect() } else { vec![] };
        self.look();
    }

    /// After folding something, the cursor does not stay where it is not seen: it goes to the end of the line that is.
    fn keep_cursor(&mut self, ctx: &egui::Context) {
        let line = script::line_of(&self.text, self.cursor) - 1;
        let Some(h) = hidden(&self.folds, &self.folded).into_iter().find(|h| h.contains(&line)) else { return };
        let start = script::start_of_line(&self.text, h.start);
        self.cursor = start + self.text[start..].find('\n').unwrap_or(0);
        let range = CCursorRange::one(CCursor::new(self.text[..self.cursor].chars().count()));
        self.chosen = Some(range);
        let id = Id::unique(("script", &self.file));
        if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
            state.cursor.set_char_range(Some(range));
            state.store(ctx, id);
        }
    }

    /// Leaves a line where it can be seen. Whether something was in the way.
    fn uncover(&mut self, line: usize) -> bool {
        let before = self.folded.len();
        let folds = &self.folds;
        self.folded.retain(|l| !folds.iter().any(|f| f.head == *l && f.head < line && line <= f.last));
        let some = self.folded.len() != before;
        if some {
            self.look();
        }
        some
    }

    /// Routine where the cursor is.
    fn here(&self) -> Option<&script::Place> {
        self.routines.iter().rev().find(|r| r.range.start <= self.cursor)
    }
}

/// What typing a line break or a tab does besides: the indentation of the line above, and two spaces.
/// `at` is the position of the cursor, in bytes, after the character typed.
fn helped(text: &str, at: usize) -> Option<(String, usize)> {
    let (typed, before) = (text[..at].chars().last()?, &text[..at]);
    let rest = &text[at..];
    match typed {
        '\t' => Some((format!("{}  {rest}", &before[..at - 1]), at + 1)),
        '\n' => {
            let line = before[..at - 1].rfind('\n').map_or(0, |i| i + 1);
            let above = &before[line..at - 1];
            let mut space: String = above.chars().take_while(|c| *c == ' ').collect();
            // One step more after what opens a block.
            let last = above.split_whitespace().last().unwrap_or("").to_lowercase();
            if ["begin", "try", "repeat", "except", "finally", "of"].contains(&last.as_str()) {
                space += "  ";
            }
            (!space.is_empty()).then(|| (format!("{before}{space}{rest}"), at + space.len()))
        }
        _ => None,
    }
}

/// The text with a change in the lines that a stretch touches, and what is chosen afterwards. Nothing when it changes nothing.
fn with_lines(text: &str, chosen: std::ops::Range<usize>, change: Change) -> Option<(String, std::ops::Range<usize>)> {
    let some = !chosen.is_empty();
    // A line in which nothing is chosen but its beginning is not one of them.
    let last = if some && text[..chosen.end].ends_with('\n') { chosen.end - 1 } else { chosen.end };
    let start = text[..chosen.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[last..].find('\n').map_or(text.len(), |i| last + i);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let blank = |l: &str| l.trim().is_empty();
    let space = |l: &str| l.len() - l.trim_start().len();
    let all_blank = lines.iter().all(|l| blank(l));
    let commented = !all_blank && lines.iter().all(|l| blank(l) || l.trim_start().starts_with("//"));
    // All the marks in the same column.
    let column = lines.iter().filter(|l| !blank(l)).map(|l| space(l)).min().unwrap_or(0);
    let done: Vec<String> = lines.iter().map(|l| match change {
        Change::Comment if commented && !blank(l) => {
            let (before, rest) = l.split_at(space(l));
            let rest = &rest[2..];
            format!("{before}{}", rest.strip_prefix(' ').unwrap_or(rest))
        }
        Change::Comment if !commented && !blank(l) => format!("{}// {}", &l[..column], &l[column..]),
        Change::Indent if !blank(l) || all_blank => format!("  {l}"),
        Change::Outdent => l.strip_prefix('\t').or(l.strip_prefix("  ")).or(l.strip_prefix(' ')).unwrap_or(l).to_string(),
        _ => l.to_string(),
    }).collect();
    let done = done.join("\n");
    if done == text[start..end] {
        return None;
    }
    let now = start + done.len();
    let chosen = if some {
        start..now
    } else {
        // The cursor stays beside the same character.
        let at = now.saturating_sub(end - chosen.start).max(start);
        at..at
    };
    Some((format!("{}{done}{}", &text[..start], &text[end..]), chosen))
}

/// Where a text is in a line, without looking at the capitals.
fn found_in(line: impl Iterator<Item = char>, wanted: &[char]) -> Vec<usize> {
    if wanted.is_empty() {
        return vec![];
    }
    let line: Vec<char> = line.map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i + wanted.len() <= line.len() {
        if line[i..].starts_with(wanted) {
            out.push(i);
            i += wanted.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The script and the routine that a name of the code is: of its own unit, of the one that is before its point, or of those that it uses.
pub(super) fn declaration(text: &str, at: usize, own: &str, units: &HashMap<String, openguitest_studio::syntax::Unit>) -> Option<(String, String)> {
    let is = |c: char| c.is_alphanumeric() || c == '_';
    let (from, end) = (text[..at].trim_end_matches(is).len(), at + text[at..].find(|c| !is(c)).unwrap_or(text.len() - at));
    let name = &text[from..end];
    let has = |unit: &str| units.get(&unit.to_lowercase())?.routines.iter().find(|r| !name.is_empty() && r.name.eq_ignore_ascii_case(name)).map(|r| (unit.to_string(), r.name.clone()));
    if let Some(before) = text[..from].strip_suffix('.') {
        return has(&before[before.trim_end_matches(is).len()..]);
    }
    has(own).or_else(|| units.get(&own.to_lowercase())?.uses.iter().find_map(|u| has(u)))
}

fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

impl Studio {
    pub(super) fn show_script(&mut self, project: usize, file: &Path) {
        match self.session.open_script(file) {
            Ok(()) => self.script = self.session.script(file).map(|t| ScriptView::new(file, project, t, self.session.units(project))),
            Err(e) => self.message = Some((false, e)),
        }
    }

    /// Opens a script of a project on one of its routines.
    pub(super) fn open_routine(&mut self, project: usize, unit: &str, routine: &str) {
        let found = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.scripts.iter().position(|s| s.name.eq_ignore_ascii_case(unit)));
        let Some(i) = found else {
            self.message = Some((false, tf!("The project does not have the script {unit}"; unit = unit)));
            return;
        };
        self.choose(Chosen::Part(project, ListKind::Scripts, i));
        let Some(v) = &mut self.script else { return };
        match v.routines.iter().find(|r| r.name.eq_ignore_ascii_case(routine)) {
            Some(r) => v.go = Some(r.at.start),
            None if routine.is_empty() => {}
            None => self.message = Some((false, tf!("{unit} does not have the routine {routine}"; unit = unit, routine = routine))),
        }
    }

    /// The same, at one of its lines, from 1.
    pub(super) fn open_line(&mut self, project: usize, unit: &str, line: usize) {
        self.open_routine(project, unit, "");
        if let Some(v) = &mut self.script {
            v.go = Some(v.text.split_inclusive('\n').take(line.saturating_sub(1)).map(str::len).sum());
        }
    }

    /// Folds the first routines of the script, for the captures.
    pub(super) fn fold_script(&mut self) {
        if let Some(v) = &mut self.script {
            let first: Vec<usize> = v.folds.iter().filter(|f| f.routine).map(|f| f.head).take(3).collect();
            first.into_iter().for_each(|l| v.fold(l));
        }
    }

    /// Opens the list of names in the script, for the captures.
    pub(super) fn offer_names(&mut self) {
        let Some(p) = self.script.as_ref().map(|v| v.project) else { return };
        let names = self.names_for(p);
        let Some(v) = &mut self.script else { return };
        let Some(at) = v.text.find("Aliases.") else { return };
        // After its second name, that is the first window.
        let at = at + v.text[at..].match_indices('.').nth(1).map_or(8, |m| m.0 + 1);
        let unit = name_of(&v.file);
        v.offered = complete::at_in(&names, &v.file, &unit, &v.text, at, true).map(|all| Offered { all, at: 1, asked: true });
        (v.names, v.go, v.cursor) = (Some(names), Some(at), at);
    }

    pub(super) fn script_changed(&self) -> bool {
        self.script.as_ref().is_some_and(|v| v.changed)
    }

    /// Takes what has been typed in a script.
    pub(super) fn commit_script(&mut self) -> bool {
        if !self.commit_document() {
            return false;
        }
        let Some(v) = self.script.as_mut().filter(|v| v.changed) else { return true };
        v.changed = false;
        let (file, text) = (v.file.clone(), v.text.clone());
        match self.session.set_script(&file, &text) {
            Ok(()) => {
                // Its routines may be others now.
                self.catalog = None;
                true
            }
            Err(e) => {
                self.message = Some((false, e));
                false
            }
        }
    }

    /// After undoing, the box has to show what there is.
    pub(super) fn reread_script(&mut self) {
        let Some(v) = &self.script else { return };
        match self.session.script(&v.file) {
            Some(text) if text != v.text => {
                let v = self.script.as_mut().unwrap();
                // Where it changes is what has to be seen.
                let at = v.text.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count();
                let at = (0..=at.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
                // The cursor was in the other text, that may have been longer.
                (v.go, v.cursor, v.chosen) = (Some(at), at, None);
                v.text = text;
                (v.changed, v.current, v.fresh, v.offered) = (false, None, true, None);
                v.look();
            }
            Some(_) => {}
            None => self.script = None,
        }
    }

    pub(super) fn script_view(&mut self, ui: &mut Ui) {
        let Some(v) = &self.script else { return };
        let locked = self.session.locked(&v.file);
        let modified = v.changed || self.session.is_modified(&v.file);
        let users = self.session.suite.as_ref().map_or(0, |s| s.projects.iter().filter(|p| p.scripts.iter().any(|x| file_id(&x.path) == file_id(&v.file))).count());
        let lines = plan_ui::count(v.text.matches('\n').count() + 1, t!("line¦count"), t!("lines"));
        let about = format!("{lines} · {}", if v.routines.len() == 1 { t!("1 routine").into() } else { tf!("{} routines", v.routines.len()) });
        let language = Language::called(Language::of(&v.file));
        heading_of(ui, icon::CODE, look().violet, (&name_of(&v.file), language), modified, &about, |ui| {
            beside(ui, &about, look().dim);
            if users > 1 && ui.available_width() > 16.0 {
                let said = tf!("{users} projects use it"; users = users);
                ui.label(theme::symbol(icon::WARNING, 13.0, look().warn)).on_hover_text(&said);
                beside(ui, &said, look().warn).map(|r| r.on_hover_text(t!("Of this suite, and maybe others: a change affects all of them")));
            }
        });
        if let Some(v) = &mut self.script && let Some(language) = Language::of(&v.file) {
            let ctx = ui.ctx().clone();
            if let Some(found) = openguitest_studio::engines::follow(&self.session.settings.runner_folder(), language, &v.text, move || ctx.request_repaint()) {
                v.problems = found;
            }
        }
        let wish = self.script_bar(ui, locked);
        ui.add_space(4.0);
        self.script_box(ui, locked);
        if let Some(w) = wish {
            let now = self.script.as_ref().and_then(|v| v.chosen);
            self.script_wish(ui.ctx(), w, now, locked);
        }
    }

    /// What can be done with the text, looking for something in it and where the cursor is.
    fn script_bar(&mut self, ui: &mut Ui, locked: bool) -> Option<Wish> {
        let mut wish = None;
        let (undo, redo) = (self.session.can_undo(), self.session.can_redo());
        let ends = self.script.as_ref().map(|v| self.session.ends_of_lines(&v.file)).unwrap_or_default();
        let v = self.script.as_mut()?;
        let some = v.chosen.is_some_and(|c| !c.is_empty());
        let free = !locked;
        // With less room, looking for something goes below.
        let wide = ui.available_width() > 860.0;
        let folding = [v.folds.iter().any(|f| f.routine && !v.folded.contains(&f.head)), !v.folded.is_empty()];
        let (mut fold_all, changed) = (None, v.changed);
        let mut tools = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (symbol, name, keys, on, w) in [
                (icon::UNDO, t!("Undo in the script"), "Ctrl+Z", free && (undo || changed), Wish::Undo), (icon::REDO, t!("Redo in the script"), "Ctrl+Y", free && redo, Wish::Redo),
                (icon::CUT, t!("Cut"), "Ctrl+X", free && some, Wish::Cut), (icon::COPY, t!("Copy"), "Ctrl+C", some, Wish::Copy), (icon::PASTE, t!("Paste"), "Ctrl+V", free, Wish::Paste),
            ] {
                if w == Wish::Cut {
                    ui.separator();
                }
                if theme::tool(ui, symbol, name, keys, on) {
                    wish = Some(w);
                }
            }
            ui.separator();
            for (sign, name, keys, change) in [
                ("//", t!("Comment or uncomment the lines"), "Ctrl+/", Change::Comment), ("⇥", t!("Indent the lines"), "Tab", Change::Indent), ("⇤", t!("Unindent the lines"), t!("Shift+Tab"), Change::Outdent),
            ] {
                if theme::sign_tool(ui, sign, name, keys, free, false) {
                    wish = Some(Wish::Lines(change));
                }
            }
            ui.separator();
            for (symbol, name, fold) in [(icon::FOLD, t!("Fold all the routines"), true), (icon::UNFOLD, t!("Unfold everything"), false)] {
                if theme::tool(ui, symbol, name, "", folding[usize::from(!fold)]) {
                    fold_all = Some(fold);
                }
            }
            ui.separator();
            if theme::sign_tool(ui, "¶", t!("Show spaces, tabs and line breaks"), "", true, self.recent.invisibles) {
                self.recent.invisibles = !self.recent.invisibles;
                self.recent.save();
            }
        };
        if !wide {
            ui.horizontal(&mut tools);
        }
        ui.horizontal(|ui| {
            if wide {
                tools(ui);
                ui.separator();
            }
            ui.spacing_mut().item_spacing.x = 2.0;
            // Narrower with little room: what goes after it takes this.
            const AFTER: f32 = 330.0;
            let wide = (ui.available_width() - AFTER).clamp(70.0, 200.0);
            let r = ui.add(TextEdit::singleline(&mut v.find).id(find_box("script")).hint_text(t!("Search in the script")).desired_width(wide).background_color(look().field_over_back)).on_hover_text(t!("Ctrl+F. Enter, the next one; Shift+Enter, the previous one"));
            if r.changed() {
                v.current = None;
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let wanted = v.find.to_lowercase();
            let text = if wanted.is_empty() { String::new() } else { v.text.to_lowercase() };
            // Some letters change their length in lower case: then the positions are not the same.
            let found: Vec<usize> = if wanted.is_empty() || text.len() != v.text.len() { vec![] } else { text.match_indices(&wanted).map(|(i, _)| i).collect() };
            let back = theme::tool(ui, icon::UP, t!("Previous"), t!("Shift+Enter"), !found.is_empty()) || enter && ui.input(|i| i.modifiers.shift);
            let next = theme::tool(ui, icon::DOWN, t!("Next"), t!("Enter"), !found.is_empty());
            // From the one that is seen or, without it, from the cursor.
            let here = v.current.map(|c| byte_of(&v.text, c));
            if (back || next || enter) && !found.is_empty() {
                let to = if back {
                    found.iter().rev().copied().find(|i| *i < here.unwrap_or(v.cursor)).unwrap_or(found[found.len() - 1])
                } else {
                    found.iter().copied().find(|i| here.map_or(*i >= v.cursor, |h| *i > h)).unwrap_or(found[0])
                };
                (v.go, v.stay, v.current) = (Some(to), true, Some(v.text[..to].chars().count()));
                r.request_focus();
            }
            if !wanted.is_empty() {
                let at = v.current.map(|c| byte_of(&v.text, c)).and_then(|h| found.iter().position(|i| *i == h));
                ui.label(RichText::new(match (at, found.len()) {
                    (Some(i), n) => tf!("{} of {n}", i + 1; n = n),
                    (None, 1) => t!("1 time").into(),
                    (None, n) => tf!("{n} times"; n = n),
                }).color(look().dim));
            }
            ui.separator();
            let line = v.text[..v.cursor.min(v.text.len())].rfind('\n').map_or(0, |i| i + 1);
            let place = tf!("Ln {}, col {}", script::line_of(&v.text, v.cursor), v.text[line..v.cursor.min(v.text.len())].chars().count() + 1);
            ui.add_space(4.0);
            let r = ui.add(TextEdit::singleline(&mut v.line).id(find_box("line")).hint_text(t!("Go to line")).desired_width(78.0).background_color(look().field_over_back)).on_hover_text("Ctrl+G");
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                if let Ok(n) = v.line.trim().parse::<usize>() {
                    v.go = Some(script::start_of_line(&v.text, n.clamp(1, v.text.matches('\n').count() + 1)));
                }
                v.line.clear();
            }
            ui.add_space(4.0);
            let small = |t: &str| ui.painter().layout_no_wrap(t.into(), FontId::proportional(12.0), look().dim).size().x + 4.0;
            let (at, kind) = (small(&place), small(&format!(" · {ends}")));
            if at <= ui.available_width() {
                ui.label(RichText::new(place).small().color(look().dim));
            }
            if kind > ui.available_width() {
                return;
            }
            ui.label(RichText::new(format!(" · {ends}")).small().color(look().faint)).on_hover_text(if ends == "LF" { t!("Each line of the file ends in LF, as in Unix. It is respected when saving") } else { t!("Each line of the file ends in CR LF, as in Windows. It is respected when saving") });
        });
        if let Some(f) = fold_all {
            v.fold_all(f);
            v.keep_cursor(ui.ctx());
        }
        wish
    }

    /// Does what has been asked from the bar, the menu or the keys, with what was chosen.
    fn script_wish(&mut self, ctx: &egui::Context, wish: Wish, now: Option<CCursorRange>, locked: bool) {
        let Some(v) = &self.script else { return };
        let (id, length) = (Id::unique(("script", &v.file)), v.text.chars().count());
        match wish {
            Wish::Undo | Wish::Redo if !self.commit_all() => {}
            Wish::Run | Wish::Plan | Wish::Uses | Wish::Declaration | Wish::Stop => self.routine_wish(wish, now),
            Wish::Undo => self.travel(true),
            Wish::Redo => self.travel(false),
            Wish::Lines(change) => {
                // What was being typed is another change.
                if locked || !self.commit_script() {
                    return;
                }
                let Some(v) = &mut self.script else { return };
                let place = |c: CCursor| byte_of(&v.text, c.index.0);
                let chosen = now.map_or(v.cursor..v.cursor, |c| {
                    let (a, b) = (place(c.primary), place(c.secondary));
                    a.min(b)..a.max(b)
                });
                if let Some((text, chosen)) = with_lines(&v.text, chosen, change) {
                    (v.text, v.cursor, v.changed, v.fresh, v.offered) = (text, chosen.end, true, true, None);
                    v.look();
                    let c = |at: usize| CCursor::new(v.text[..at].chars().count());
                    let range = CCursorRange::two(c(chosen.start), c(chosen.end));
                    v.chosen = Some(range);
                    self.commit_script();
                    self.menus.ask_box(ctx, id, Some(range), None);
                } else {
                    self.menus.ask_box(ctx, id, now, None);
                }
            }
            Wish::All => {
                let all = CCursorRange::two(CCursor::new(0), CCursor::new(length));
                self.menus.ask_box(ctx, id, Some(all), None);
            }
            Wish::Cut => self.menus.ask_box(ctx, id, now, Some(egui::ViewportCommand::RequestCut)),
            Wish::Copy => self.menus.ask_box(ctx, id, now, Some(egui::ViewportCommand::RequestCopy)),
            Wish::Paste => self.menus.ask_box(ctx, id, now, Some(egui::ViewportCommand::RequestPaste)),
        }
    }

    /// What is asked of the routine where the cursor is, or of the name that it is on.
    fn routine_wish(&mut self, wish: Wish, now: Option<CCursorRange>) {
        if wish == Wish::Stop {
            return self.toggle_stop_here();
        }
        // What runs, and what is looked for, is what is written.
        if !self.commit_all() {
            return;
        }
        let Some(v) = &self.script else { return };
        let (p, unit) = (v.project, name_of(&v.file));
        if wish == Wish::Declaration {
            let at = now.map_or(v.cursor, |c| byte_of(&v.text, c.primary.index.0));
            return match declaration(&v.text, at, &unit, &self.session.units(p)) {
                Some((unit, routine)) => self.open_routine(p, &unit, &routine),
                None => self.message = Some((false, t!("There is no routine of the scripts with that name here").into())),
            };
        }
        let Some(routine) = v.here().map(|r| r.name.clone()) else { return };
        match wish {
            Wish::Run if self.busy() => self.message = Some((false, t!("There is already a run in progress: stop it first").into())),
            Wish::Run => self.start_run(openguitest_studio::runner::Scope::Routine(p, unit, routine.clone()), tf!("Only {}", routine)),
            Wish::Plan => self.message = Some(match self.session.plan_routine(p, &unit, &routine) {
                Ok(()) => (true, tf!("{routine} is at the end of the plan. It has to be saved"; routine = routine)),
                Err(e) => (false, e),
            }),
            _ => {
                let uses = self.session.uses_of_routine(&unit, &routine);
                if let Some(v) = &mut self.script {
                    v.uses = Some((routine, uses));
                }
            }
        }
    }

    fn script_box(&mut self, ui: &mut Ui, locked: bool) {
        let of = self.script.as_ref().map(|v| v.file.clone()).unwrap_or_default();
        let (stops, halted) = (self.stops_of(&of), self.halted_in(&of));
        let writing = !locked && ui.memory(|m| m.has_focus(Id::unique(("script", &of))));
        if let Some(p) = self.script.as_ref().filter(|v| writing && v.names.is_none()).map(|v| v.project) {
            let names = self.names_for(p);
            if let Some(v) = &mut self.script {
                v.names = Some(names);
            }
        }
        const GUTTER: f32 = 84.0;
        /// Room for the arrows, beside the text.
        const ARROW: f32 = 18.0;
        let Some(v) = &mut self.script else { return };
        // Where one goes is seen, folded or not.
        if let Some(at) = v.go {
            v.uncover(script::line_of(&v.text, at.min(v.text.len())) - 1);
        }
        let (mut fold, mut stop) = (None, None);
        let id = Id::unique(("script", &v.file));
        let (mut lost, mut wish) = (false, None);
        let (invisibles, wanted) = (self.recent.invisibles, v.find.to_lowercase().chars().collect::<Vec<_>>());
        let (mut put, mut ask) = (v.picked.take(), false);
        v.holding |= put.is_some();
        if writing {
            // What is offered takes some keys before the box and the lines.
            let (chosen, asked) = offers_ui::keys(ui, &mut v.offered);
            (put, ask) = (chosen.or(put), asked);
        }
        if !locked && ui.memory(|m| m.has_focus(id)) {
            // Before the box takes them. A tab over several lines would leave only the tab.
            let several = v.chosen.is_some_and(|c| {
                let (a, b) = (c.primary.index.0.min(c.secondary.index.0), c.primary.index.0.max(c.secondary.index.0));
                v.text.chars().skip(a).take(b - a).any(|c| c == '\n')
            });
            let asked = |m, k| ui.input_mut(|i| i.consume_key(m, k));
            let change = if asked(Modifiers::SHIFT, Key::Tab) {
                Some(Change::Outdent)
            } else if several && asked(Modifiers::NONE, Key::Tab) {
                Some(Change::Indent)
            } else {
                asked(Modifiers::CTRL, Key::Slash).then_some(Change::Comment)
            };
            wish = change.map(|c| (Wish::Lines(c), v.chosen));
            // The box undoes what has been typed in it; when it has nothing more, the session goes on with what was before.
            let state = egui::text_edit::TextEditState::load(ui.ctx(), id);
            for (back, m, k) in [(false, Modifiers::CTRL | Modifiers::SHIFT, Key::Z), (true, Modifiers::CTRL, Key::Z), (false, Modifiers::CTRL, Key::Y)] {
                if wish.is_some() || !ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && (modifiers.command || modifiers.ctrl)))) {
                    continue;
                }
                let own = !v.fresh && state.as_ref().is_some_and(|s| {
                    let (mut undoer, now) = (s.undoer(), (s.cursor.char_range().unwrap_or_default(), v.text.clone()));
                    let other = if back { undoer.undo(&now) } else { undoer.redo(&now) };
                    other.is_some_and(|o| o.1 != v.text)
                });
                if !own && asked(m, k) {
                    wish = Some((if back { Wish::Undo } else { Wish::Redo }, v.chosen));
                }
            }
        }
        if std::mem::take(&mut v.fresh) {
            if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                state.clear_undoer();
                state.store(ui.ctx(), id);
            }
        }
        Frame::new().fill(look().editor).corner_radius(4.0).show(ui, |ui| {
            ScrollArea::both().id_salt(&v.file).auto_shrink(false).show(ui, |ui| {
                let clip = ui.clip_rect();
                let job = v.job.clone();
                let length = v.text.len();
                let (folded, before, file) = (v.folded.clone(), v.text.clone(), v.file.clone());
                // The text of a key that is being typed too: without its colours, and its height, everything would jump.
                let mut layout = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| -> Arc<Galley> {
                    let job = if text.as_str().len() == length && text.as_str() == job.text {
                        job.clone()
                    } else {
                        let text = text.as_str();
                        coloured(&file, text, &hidden(&folds(&file, text), &script::moved_folds(&folded, &before, text)))
                    };
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let chosen = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
                // What cannot be changed can be copied.
                let (mut seen, own) = (v.text.clone(), &mut v.text);
                let mut out = TextEdit::multiline(if locked { &mut seen } else { own }).id(id).code_editor()
                    .frame(Frame::new().inner_margin(Margin { left: GUTTER as i8 + 8, right: 12, top: 8, bottom: 40 })).desired_width(f32::INFINITY).desired_rows(30)
                    .layouter(&mut layout).show(ui);
                // The other button does not lose what was chosen.
                if let Some(range) = chosen.filter(|c| !c.is_empty() && out.response.contains_pointer() && ui.input(|i| i.pointer.secondary_down() || i.pointer.secondary_released())) {
                    out.state.cursor.set_char_range(Some(range));
                    out.state.clone().store(ui.ctx(), id);
                }
                // Pressing on the menu takes the focus away, and with it what was chosen.
                if out.response.secondary_clicked() {
                    // Without anything chosen, the cursor goes there: the menu is of what is below the mouse.
                    let at = out.response.interact_pointer_pos().filter(|_| out.state.cursor.char_range().is_none_or(|c| c.is_empty()));
                    if let Some(at) = at {
                        let range = CCursorRange::one(out.galley.cursor_from_pos(at - out.galley_pos));
                        out.state.cursor.set_char_range(Some(range));
                        out.state.clone().store(ui.ctx(), id);
                        out.cursor_range = Some(range);
                        v.cursor = byte_of(&v.text, range.primary.index.0);
                    }
                    v.held = out.state.cursor.char_range();
                }
                let now = v.held;
                // Of the routine: it runs by itself when it needs nothing.
                let here = v.here().map(|r| (r.name.clone(), v.needs.iter().find(|n| n.0 == r.name).map(|n| n.1.clone())));
                out.response.context_menu(|ui| {
                    if let Some((name, needs)) = &here {
                        let free = needs.is_none();
                        let why = needs.as_ref().map_or(String::new(), |n| tf!("It needs the parameter {n}: it is run by a test that calls it"; n = n));
                        for (symbol, name, hint, on, w) in [
                            (icon::PLAY, tf!("Run {name}"; name = name), t!("Only this routine, although it is not in the plan"), free, Wish::Run), ("", tf!("Add {name} to the plan"; name = name), t!("At the end of what its project runs"), free && !locked, Wish::Plan),
                            ("", tf!("Who uses {name}"; name = name), "", true, Wish::Uses),
                        ] {
                            let r = menu_ui::entry_of(ui, symbol, &name, "", on);
                            let r = if hint.is_empty() { r } else { r.on_hover_text(hint) };
                            if r.on_disabled_hover_text(&why).clicked() {
                                wish = Some((w, now));
                                ui.close();
                            }
                        }
                    }
                    for (name, keys, w) in [(t!("Go to where it is declared"), "", Wish::Declaration), (t!("Set or remove a breakpoint"), "F9", Wish::Stop)] {
                        if menu_ui::entry(ui, "", name, keys, true) {
                            wish = Some((w, now));
                        }
                    }
                    ui.separator();
                    let some = now.is_some_and(|c| !c.is_empty());
                    for (symbol, name, keys, on, w) in [
                        (icon::CUT, t!("Cut"), "Ctrl+X", some && !locked, Wish::Cut), (icon::COPY, t!("Copy"), "Ctrl+C", some, Wish::Copy),
                        (icon::PASTE, t!("Paste"), "Ctrl+V", !locked, Wish::Paste), ("", t!("Select all"), "Ctrl+A", true, Wish::All),
                        (icon::UNDO, t!("Undo"), "Ctrl+Z", !locked, Wish::Undo), (icon::REDO, t!("Redo"), "Ctrl+Y", !locked, Wish::Redo),
                    ] {
                        if w == Wish::Undo {
                            ui.separator();
                        }
                        if menu_ui::entry(ui, symbol, name, keys, on) {
                            wish = Some((w, now));
                        }
                    }
                });
                let was = v.cursor;
                if let Some(c) = out.cursor_range {
                    let from = v.cursor;
                    v.cursor = byte_of(&v.text, c.primary.index.0);
                    v.chosen = Some(c);
                    // Into something folded: with the arrows it goes over it, and otherwise it opens.
                    let line = script::line_of(&v.text, v.cursor) - 1;
                    if let Some(gone) = hidden(&v.folds, &v.folded).into_iter().find(|h| h.contains(&line)).filter(|_| !out.response.changed()) {
                        let (down, up, right, left, shift) = ui.input(|i| {
                            let k = |k| i.key_pressed(k);
                            (k(Key::ArrowDown) || k(Key::PageDown), k(Key::ArrowUp) || k(Key::PageUp), k(Key::ArrowRight), k(Key::ArrowLeft), i.modifiers.shift)
                        });
                        let start = |line: usize| script::start_of_line(&v.text, line + 1);
                        let end = |line: usize| v.text[start(line)..].find('\n').map_or(v.text.len(), |i| start(line) + i);
                        let lines = v.text.matches('\n').count() + 1;
                        // The same column, when the line has it.
                        let column = |line: usize| {
                            let own = v.text[..from.min(v.text.len())].rfind('\n').map_or(0, |i| i + 1);
                            let wide = v.text.get(own..from).map_or(0, |t| t.chars().count());
                            let (a, b) = (start(line), end(line));
                            a + byte_of(&v.text[a..b], wide)
                        };
                        let to = if (down || right) && gone.end < lines {
                            Some(if right { start(gone.end) } else { column(gone.end) })
                        } else if down || right {
                            Some(end(gone.start - 1))
                        } else if up || left {
                            Some(if left { end(gone.start - 1) } else { column(gone.start - 1) })
                        } else {
                            None
                        };
                        match to {
                            Some(at) => {
                                let there = CCursor::new(v.text[..at].chars().count());
                                let range = if shift { CCursorRange { primary: there, ..c } } else { CCursorRange::one(there) };
                                (v.cursor, v.chosen) = (at, Some(range));
                                out.state.cursor.set_char_range(Some(range));
                                out.state.clone().store(ui.ctx(), id);
                            }
                            None => drop(v.uncover(line)),
                        }
                        ui.ctx().request_discard("cursor in folded lines");
                    }
                }
                if out.response.changed() && !locked {
                    let typed = v.text.len() > length;
                    if let Some((text, at)) = helped(&v.text, v.cursor).filter(|_| typed && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Tab))) {
                        v.text = text;
                        v.cursor = at;
                        let c = CCursor::new(v.text[..at].chars().count());
                        out.state.cursor.set_char_range(Some(CCursorRange::one(c)));
                        out.state.clone().store(ui.ctx(), id);
                        // Painted again before anyone sees it without its spaces.
                        ui.ctx().request_discard("indentation of a script");
                    }
                    v.changed = true;
                    v.current = None;
                    v.look();
                    ui.ctx().request_repaint();
                }
                if v.holding {
                    out.response.request_focus();
                    v.holding = ui.input(|i| i.pointer.any_down());
                }
                lost = out.response.lost_focus();
                if let Some((from, name)) = put.filter(|(from, _)| !locked && *from <= v.cursor && v.text.get(*from..v.cursor).is_some()) {
                    v.text.replace_range(from..v.cursor, &name);
                    v.cursor = from + name.len();
                    let range = CCursorRange::one(CCursor::new(v.text[..v.cursor].chars().count()));
                    v.chosen = Some(range);
                    out.state.cursor.set_char_range(Some(range));
                    out.state.clone().store(ui.ctx(), id);
                    (v.changed, v.current, v.offered) = (true, None, None);
                    v.look();
                    ui.ctx().request_discard("a name offered in a script");
                } else if ask || out.response.changed() && !locked && (v.offered.is_some() || v.text.len() > length) {
                    let asked = ask || v.offered.as_ref().is_some_and(|o| o.asked);
                    let unit = name_of(&v.file);
                    let all = v.names.as_ref().filter(|_| v.chosen.is_none_or(|c| c.is_empty())).and_then(|n| complete::at_in(n, &v.file, &unit, &v.text, v.cursor, asked));
                    v.wants = v.names.as_ref().and_then(|n| complete::control_at(n, &v.file, &v.text, v.cursor)).map(|a| (a, asked));
                    v.offered = all.map(|all| Offered { all, at: 0, asked });
                } else if v.cursor != was || lost {
                    v.offered = None;
                }
                if let Some(o) = &v.offered {
                    offers_ui::hold(ui, id);
                    let c = CCursor::new(v.text[..o.all.from.min(v.text.len())].chars().count());
                    let place = out.galley.pos_from_cursor(c).translate(out.galley_pos.to_vec2());
                    if let Some(i) = offers_ui::show(ui, id.with("offers"), o, place, clip) {
                        v.picked = Some((o.all.from, o.all.list[i].name.clone()));
                        ui.ctx().request_repaint();
                    }
                }
                let painter = ui.painter();
                let top = out.galley_pos.y;
                let rows = &out.galley.rows;
                let area = |i: usize| rows.get(i).map(|r| Rect::from_min_size(pos2(clip.left(), top + r.pos.y), vec2(clip.width(), r.rect().height())));
                let mut first = 0;
                for r in rows {
                    let from = first;
                    first += r.row.glyphs.len() + usize::from(r.ends_with_newline);
                    let y = top + r.pos.y;
                    let height = r.rect().height();
                    // A folded one.
                    if height < 1.0 {
                        continue;
                    }
                    if y + height < clip.top() || y > clip.bottom() {
                        continue;
                    }
                    let glyphs = &r.row.glyphs;
                    let left = out.galley_pos.x + r.pos.x;
                    // What is looked for, wherever it is seen.
                    for i in found_in(glyphs.iter().map(|g| g.chr), &wanted) {
                        let (a, b) = (&glyphs[i], &glyphs[i + wanted.len() - 1]);
                        let area = Rect::from_min_max(pos2(left + a.pos.x, y), pos2(left + b.pos.x + b.advance_width, y + height));
                        painter.rect_filled(area, 2.0, look().warn.gamma_multiply(0.22));
                        if v.current == Some(from + i) {
                            painter.rect_stroke(area, 2.0, Stroke::new(1.5, look().warn), egui::StrokeKind::Outside);
                        }
                    }
                    if !invisibles {
                        continue;
                    }
                    let (middle, shade) = (y + height / 2.0, look().faint);
                    for g in glyphs {
                        let x = left + g.pos.x;
                        match g.chr {
                            ' ' => {
                                painter.circle_filled(pos2(x + g.advance_width / 2.0, middle), 1.0, shade);
                            }
                            '\t' => {
                                painter.arrow(pos2(x + 2.0, middle), vec2((g.advance_width - 4.0).max(5.0), 0.0), Stroke::new(1.0, shade));
                            }
                            // One that looks like a space and is not: the program does not understand it.
                            '\u{a0}' | '\u{200b}' | '\u{feff}' => {
                                painter.circle_stroke(pos2(x + g.advance_width / 2.0, middle), 2.5, Stroke::new(1.0, look().bad));
                            }
                            _ => {}
                        }
                    }
                    if r.ends_with_newline {
                        let end = glyphs.last().map_or(left, |g| left + g.pos.x + g.advance_width);
                        painter.text(pos2(end + 3.0, middle), egui::Align2::LEFT_CENTER, "¶", FontId::monospace(11.5), shade);
                    }
                }
                // Line numbers stay when the text goes to the sides.
                painter.rect_filled(Rect::from_min_max(clip.left_top(), pos2(clip.left() + GUTTER, clip.bottom())), 0.0, look().gutter);
                // The arrows of what can be folded are only seen with the mouse near: those of what is, always.
                let near = ui.rect_contains_pointer(Rect::from_min_max(clip.left_top(), pos2(clip.left() + GUTTER, clip.bottom())));
                let gone = hidden(&v.folds, &v.folded);
                for i in 0..rows.len() {
                    let Some(r) = area(i).filter(|r| r.height() >= 1.0 && r.bottom() > clip.top() && r.top() < clip.bottom()) else { continue };
                    let below = gone.iter().find(|h| h.start == i + 1);
                    // What is wrong in a folded line is said in the one that is seen.
                    let bad: Vec<&Problem> = v.problems.iter().filter(|p| p.line == i + 1 || below.is_some_and(|h| h.contains(&(p.line - 1)))).collect();
                    if !bad.is_empty() {
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(240, 118, 110, if bad.iter().any(|p| p.fatal) { 45 } else { 24 }));
                        theme::paint_symbol(&painter, pos2(clip.left() + 24.0, r.center().y), icon::ERROR, 14.0, look().bad);
                    }
                    let number = Rect::from_min_max(r.left_top(), pos2(clip.left() + GUTTER - ARROW, r.bottom()));
                    if let Some((_, last)) = halted.as_ref().filter(|h| h.0 == debug_ui::At::Line(i)) {
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0xF2, 0xC0, 0x2E, if *last { 60 } else { 26 }));
                    }
                    if stops.contains(&debug_ui::At::Line(i)) {
                        painter.circle_filled(pos2(clip.left() + 8.0, r.center().y), 5.0, look().bad);
                    }
                    if halted.as_ref().is_some_and(|h| h.0 == debug_ui::At::Line(i)) {
                        theme::halt_arrow(painter, pos2(clip.left() + 8.0, r.center().y));
                    }
                    if ui.interact(number, id.with(("stop", i)), egui::Sense::click()).on_hover_ui(|ui| {
                        for p in &bad {
                            // Of a folded one, which line it is.
                            ui.label(if p.line == i + 1 { p.text.clone() } else { tf!("Line {}: {}", p.line, p.text) });
                        }
                        let stop = RichText::new(t!("Breakpoint · F9"));
                        ui.label(if bad.is_empty() { stop } else { stop.small().color(look().dim) });
                    }).clicked() {
                        stop = Some(i);
                    }
                    painter.text(pos2(clip.left() + GUTTER - ARROW - 4.0, r.center().y), egui::Align2::RIGHT_CENTER, i + 1, FontId::monospace(11.5), if bad.is_empty() { look().faint } else { look().bad });
                    if !v.folds.iter().any(|f| f.head == i) {
                        continue;
                    }
                    let arrow = Rect::from_min_max(pos2(clip.left() + GUTTER - ARROW, r.top()), pos2(clip.left() + GUTTER, r.bottom()));
                    let press = ui.interact(arrow, id.with(("fold", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if near || below.is_some() {
                        let c = arrow.center();
                        let points = if below.is_some() { [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)] } else { [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)] };
                        painter.line(points.map(|p| c + p).to_vec(), Stroke::new(1.4, if press.hovered() { look().strong } else if below.is_some() { look().accent } else { look().dim }));
                    }
                    let mut pressed = press.clicked();
                    if let Some(h) = below {
                        // How much is there, at the end of the line.
                        let end = rows[i].row.glyphs.last().map_or(0.0, |g| g.pos.x + g.advance_width);
                        let text = painter.layout_no_wrap(format!("… {}", plan_ui::count(h.len(), t!("line¦count"), t!("lines"))), FontId::proportional(11.5), look().dim);
                        let tag = Rect::from_min_size(pos2(out.galley_pos.x + end + if invisibles { 18.0 } else { 8.0 }, r.top() + 2.0), vec2(text.size().x + 12.0, r.height() - 4.0));
                        let open = ui.interact(tag, id.with(("folded", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        painter.rect_filled(tag, 4.0, if open.hovered() { look().hover } else { look().raised });
                        painter.galley(pos2(tag.left() + 6.0, tag.center().y - text.size().y / 2.0), text, look().dim);
                        pressed |= open.clicked();
                    }
                    if pressed {
                        fold = Some(i);
                    }
                }
                painter.vline(clip.left() + GUTTER, clip.y_range(), Stroke::new(1.0, look().line));
                if let Some(at) = v.go.take() {
                    let c = CCursor::new(v.text[..at.min(v.text.len())].chars().count());
                    let place = out.galley.pos_from_cursor(c).translate(out.galley_pos.to_vec2());
                    // To the sides, from the beginning of the lines whenever the place fits.
                    let start = out.galley_pos.x - GUTTER - 8.0;
                    let from = if place.right() + 40.0 < start + clip.width() { start } else { place.right() + 40.0 - clip.width() };
                    ui.scroll_to_rect(Rect::from_x_y_ranges(from..=from + clip.width(), place.y_range()), Some(Align::Center));
                    out.state.cursor.set_char_range(Some(CCursorRange::one(c)));
                    out.state.store(ui.ctx(), id);
                    v.cursor = at;
                    v.chosen = Some(CCursorRange::one(c));
                    if !std::mem::take(&mut v.stay) && !locked {
                        out.response.request_focus();
                    }
                }
            });
        });
        if let Some(i) = stop.filter(|_| self.commit_script()) {
            self.toggle_stop(&of, debug_ui::At::Line(i));
        }
        if let (Some(i), Some(v)) = (fold, &mut self.script) {
            v.fold(i);
            v.keep_cursor(ui.ctx());
            ui.ctx().request_repaint();
        }
        if lost {
            self.commit_script();
        }
        if let Some((w, now)) = wish {
            self.script_wish(ui.ctx(), w, now, locked);
        }
    }

    /// Problems, routines and who uses the one of the cursor.
    pub(super) fn script_side(&mut self, ui: &mut Ui) {
        let Some(v) = &self.script else { return };
        let (mut go, mut wanted, mut leave) = (None, None, None);
        let here = v.here().map(|r| r.name.clone());
        let heading = |ui: &mut Ui, t: String| ui.label(RichText::new(t).small().color(look().dim));
        if !v.problems.is_empty() {
            heading(ui, tf!("Problems ({})", v.problems.len()));
            ScrollArea::vertical().id_salt("script problems").max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
                for p in &v.problems {
                    let text = RichText::new(format!("{}: {}", p.line, p.text)).color(look().bad);
                    if ui.add(egui::Label::new(text).wrap().sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        go = Some(script::start_of_line(&v.text, p.line));
                    }
                }
            });
            ui.add_space(8.0);
        }
        heading(ui, tf!("Routines ({})", v.routines.len()));
        let uses = v.uses.as_ref();
        let room = ui.available_height() - 40.0;
        ScrollArea::vertical().id_salt("script routines").max_height(if uses.is_some() { room * 0.45 } else { room }).auto_shrink([false, uses.is_some()]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for r in &v.routines {
                let mut line = Line::default();
                line.plain(&r.name, look().text);
                if theme::row(ui, Row { selected: Some(&r.name) == here.as_ref(), number: Some(script::line_of(&v.text, r.at.start)), ..Row::flat(icon::CODE, look().violet, line) }).response.clicked() {
                    go = Some(r.at.start);
                }
            }
        });
        ui.add_space(6.0);
        if let Some(name) = &here {
            if ui.button(tf!("Who uses {name}"; name = name)).clicked() {
                wanted = Some(name.clone());
            }
        }
        if let Some((name, list)) = uses {
            let count: usize = list.iter().map(|u| (u.steps.len() + u.lines.len()).max(1)).sum();
            heading(ui, if count == 0 { tf!("Nobody uses {name}"; name = name) } else { tf!("{name}: {} in {}", plan_ui::count(count, t!("use"), t!("uses")), plan_ui::count(list.len(), t!("place"), t!("places")); name = name) });
            ScrollArea::vertical().id_salt("script uses").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for u in list {
                    let script = !u.lines.is_empty();
                    let mut line = Line::default();
                    line.plain(&u.name, look().text);
                    line.small(&if !script && u.steps.is_empty() { t!("   event").into() } else if script { tf!("   line {}", u.lines.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")) } else { format!("   {}", plan_ui::count(u.steps.len(), t!("step"), t!("steps"))) }, look().faint);
                    if theme::row(ui, if script { Row::flat(icon::CODE, look().violet, line) } else { Row::flat(icon::TEST, look().accent, line) }).response.clicked() {
                        leave = Some(u.clone());
                    }
                }
            });
        }
        if let Some(name) = wanted.filter(|_| self.set_aside()) {
            let unit = self.script.as_ref().map(|v| name_of(&v.file)).unwrap_or_default();
            let uses = self.session.uses_of_routine(&unit, &name);
            if let Some(v) = &mut self.script {
                v.uses = Some((name, uses));
            }
        }
        if let (Some(at), Some(v)) = (go, &mut self.script) {
            v.go = Some(at);
        }
        if let Some(u) = leave.filter(|_| self.set_aside()) {
            self.go_to_use(&u);
        }
    }

    /// Goes to the first place of a use.
    pub(super) fn go_to_use(&mut self, u: &Use) {
        if u.lines.is_empty() && u.steps.is_empty() {
            let found = self.projects().iter().enumerate().find_map(|(p, x)| Some((p, x.extras.iter().position(|e| file_id(&e.path) == file_id(&u.file))?)));
            if let Some((p, e)) = found {
                self.choose(Chosen::Extra(p, e));
            }
            return;
        }
        if u.lines.is_empty() {
            let here = self.session.suite.iter().flat_map(|s| &s.projects).any(|p| p.keywords.iter().any(|k| file_id(&k.path) == file_id(&u.file)));
            if here {
                self.go_to_file(&file_id(&u.file), u.steps[0].clone());
            } else {
                self.message = Some((false, tf!("{} is not in this suite", u.name)));
            }
            return;
        }
        // In the same project when it can be.
        let project = self.script.as_ref().map(|v| v.project);
        let has = |p: &Project| p.scripts.iter().position(|s| file_id(&s.path) == file_id(&u.file));
        let projects = self.session.suite.as_ref().map_or(&[][..], |s| &s.projects);
        let found = project.and_then(|p| Some((p, has(projects.get(p)?)?))).or_else(|| projects.iter().enumerate().find_map(|(p, x)| Some((p, has(x)?))));
        let Some((p, i)) = found else { return };
        self.choose(Chosen::Part(p, ListKind::Scripts, i));
        if let Some(v) = &mut self.script {
            v.go = Some(script::start_of_line(&v.text, u.lines[0]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_helps_with_the_spaces() {
        let after = |t: &str| helped(t, t.len()).map(|r| r.0);
        assert_eq!(after("  a := 1;\n"), Some("  a := 1;\n  ".into()));
        assert_eq!(after("  if x then begin\n"), Some("  if x then begin\n    ".into()));
        assert_eq!(after("a;\n"), None);
        assert_eq!(after("  \t"), Some("    ".into()));
        assert_eq!(helped("  ñ\nend", "  ñ\n".len()), Some(("  ñ\n  end".into(), "  ñ\n  ".len())));
        assert_eq!(after("x"), None);
    }

    #[test]
    fn whole_lines_are_changed() {
        let text = "begin\n  a;\n\n    ñ;\nend;";
        let at = |t: &str| text.find(t).unwrap();
        let lines = |from: usize, to: usize, c| with_lines(text, from..to, c);
        // From the middle of a line to the beginning of another, that is not one of them.
        let some = at("a;")..at("end");
        let (done, chosen) = lines(some.start, some.end, Change::Comment).unwrap();
        assert_eq!((done.as_str(), &done[chosen.clone()]), ("begin\n  // a;\n\n  //   ñ;\nend;", "  // a;\n\n  //   ñ;"));
        assert_eq!(with_lines(&done, chosen, Change::Comment).unwrap().0, text);
        // Some of them only: all of them are commented.
        assert_eq!(with_lines("// a\nb", 0..6, Change::Comment).unwrap().0, "// // a\n// b");
        assert_eq!(with_lines("  //a", 0..0, Change::Comment).unwrap().0, "  a");
        assert_eq!(lines(some.start, some.end, Change::Indent).unwrap().0, "begin\n    a;\n\n      ñ;\nend;");
        assert_eq!(lines(some.start, some.end, Change::Outdent).unwrap().0, "begin\na;\n\n  ñ;\nend;");
        assert_eq!(with_lines("\ta\n b", 0..4, Change::Outdent).unwrap().0, "a\nb");
        // Without anything chosen, the cursor stays beside the same letter.
        let i = at("ñ");
        let (done, chosen) = lines(i, i, Change::Indent).unwrap();
        assert!(chosen.is_empty() && done[chosen.start..].starts_with("ñ"));
        assert_eq!(with_lines(&done, chosen, Change::Outdent), Some((text.into(), i..i)));
        assert!(lines(0, 0, Change::Outdent).is_none() && with_lines("", 0..0, Change::Comment).is_none());
        assert_eq!(with_lines("", 0..0, Change::Indent), Some(("  ".into(), 2..2)));
        assert_eq!(found_in("Año aÑo".chars(), &['a', 'ñ', 'o']), [0, 4]);
    }
}
