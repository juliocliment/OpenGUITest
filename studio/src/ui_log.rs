//! The log of a run that has ended: its totals, what each test said, and its pictures.

use super::*;
use openguitest_studio::healed::Healed;
use openguitest_studio::log::{self, Filter, KINDS, Outline, Past};
use openguitest_studio::trace::{self, TestResult};

/// How a test went.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum How {
    Bad,
    Warned,
    Good,
    Skipped,
}

impl How {
    fn of(r: &TestResult) -> How {
        let any = |level: &str| r.log.iter().any(|l| l.level == level);
        if r.skipped { How::Skipped } else if any("Error") { How::Bad } else if any("Warning") { How::Warned } else { How::Good }
    }
}

pub(super) struct LogView {
    pub past: Past,
    /// What was run: a project or the suite.
    pub title: String,
    pub tests: Vec<TestResult>,
    /// The scenarios of each one.
    pub scenes: Vec<Vec<trace::Part>>,
    pub hows: Vec<How>,
    /// The messages, instead of the summary.
    pub details: bool,
    pub table: summary_ui::Table,
    /// Of a message with a picture, its text is seen.
    text: bool,
    outlines: Vec<Outline>,
    /// How those that failed went when they were repeated.
    pub again: Vec<Option<log::Again>>,
    /// Folders closed in each test.
    closed: Vec<HashSet<usize>>,
    /// Without one, all of them.
    pub test: Option<usize>,
    pub line: Option<usize>,
    filter: Filter,
    find: String,
    /// Where the columns of the messages begin.
    parts: Vec<f32>,
    only_bad: bool,
    /// Frames in which what is chosen has to be brought into view: in the first one the panels may not have their size yet.
    follow: u8,
    pub picture: Option<(PathBuf, Option<egui::TextureHandle>)>,
    /// It is being seen over the whole window.
    pub viewer: Option<picture_ui::Viewer>,
}

fn image(file: &Path) -> Option<egui::ColorImage> {
    let (w, h, pixels) = openguitest_studio::runner::decode(&std::fs::read(file).ok()?)?;
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels))
}

/// Rows of the summary.
enum Said {
    Title(&'static str, &'static str, Color32, String),
    Test(usize),
    Line(usize, usize),
}

/// Results of a search in all the tests that are shown.
const MOST: usize = 500;
/// How many of the last logs can stay when the others are deleted.
const KEEP: [usize; 3] = [1, 5, 10];

/// Icon and colour of a kind of message, and its name for one and for many.
fn look_of(level: &str) -> (&'static str, Color32, &'static str, &'static str) {
    match level {
        "Error" => (icon::BADLY, look().bad, "error", t!("errors")),
        "Warning" => (icon::WARNED, look().alert, t!("warning"), t!("warnings")),
        "Checkpoint" => (icon::WELL, look().good, t!("checkpoint"), t!("checkpoints")),
        "Event" => (icon::POINTER, look().accent, t!("event"), t!("events")),
        "Folder" => (icon::FOLDER, look().dim, t!("folder"), t!("folders")),
        _ => (icon::COMMENT, look().dim, t!("message"), t!("messages")),
    }
}

pub(super) fn first_line(text: &str) -> &str {
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim()
}

/// Whether a line has a text, as it is seen or as it was written.
fn says(l: &trace::Line, wanted: &str) -> bool {
    matches(&l.text, wanted) || l.told.as_ref().is_some_and(|t| matches(t, wanted))
}

impl LogView {
    fn open(folder: &Path) -> Result<LogView, String> {
        let past = Past::read(folder).ok_or_else(|| tf!("{}: these are not the results of a run", folder.display()))?;
        let mut tests = log::tests(folder)?;
        // The actions, as the steps that did them.
        for l in tests.iter_mut().flat_map(|t| &mut t.log).filter(|l| l.level == "Event") {
            l.told = openguitest_formats::describe::logged(&l.text);
        }
        let outlines: Vec<Outline> = tests.iter().map(|t| Outline::new(&t.log)).collect();
        let closed = tests.iter().zip(&outlines).map(|(t, o)| o.quiet(&t.log)).collect();
        let again = log::again(folder, &tests);
        let (title, hows) = (past.of_project().unwrap_or(&past.suite).to_string(), tests.iter().map(How::of).collect());
        let scenes = tests.iter().map(TestResult::scenarios).collect();
        Ok(LogView { scenes, title, hows, details: false, table: Default::default(), text: false, past, tests, outlines, again, closed, test: None, line: None, filter: Filter::default(), find: String::new(), parts: vec![], only_bad: false, follow: 0, picture: None, viewer: None })
    }

    /// Goes to a test, or to one of its lines, that has to be seen.
    pub fn see(&mut self, test: Option<usize>, line: Option<usize>) {
        self.test = test.filter(|t| *t < self.tests.len());
        self.line = line.filter(|l| self.test.is_some_and(|t| *l < self.tests[t].log.len()));
        self.follow = 2;
        self.details |= self.test.is_some();
        if let (Some(t), Some(l)) = (self.test, self.line) {
            for i in self.outlines[t].above(l) {
                self.closed[t].remove(&i);
            }
            let kind = KINDS.iter().position(|k| *k == self.tests[t].log[l].level);
            if kind.is_some_and(|k| !self.filter.kinds[k]) || !says(&self.tests[t].log[l], self.find.trim()) {
                self.filter = Filter::default();
                self.find.clear();
            }
        }
    }

    /// Reads the picture of the chosen message, if it is not there yet.
    pub fn load_picture(&mut self, ctx: &egui::Context) {
        let line = self.test.zip(self.line).and_then(|(t, l)| self.tests[t].log.get(l));
        let picture = line.and_then(|l| l.picture.as_ref()).map(|p| {
            // The results may have been brought from another computer.
            let near = p.file_name().map(|n| self.past.folder.join("pictures").join(n)).filter(|p| p.is_file());
            near.unwrap_or_else(|| p.clone())
        });
        if self.picture.as_ref().map(|p| &p.0) != picture.as_ref() {
            self.picture = picture.map(|p| {
                let texture = image(&p).map(|i| ctx.load_texture("log picture", i, egui::TextureOptions::LINEAR));
                (p, texture)
            });
        }
    }

    pub fn copy_picture(&self, ctx: &egui::Context) {
        if let Some(i) = self.picture.as_ref().and_then(|p| image(&p.0)) {
            ctx.copy_image(i);
        }
    }

    /// Messages of a test that are seen and have a picture.
    pub fn pictures(&self, t: usize) -> Vec<usize> {
        self.seen(t).into_iter().filter(|l| self.tests[t].log[*l].picture.is_some()).collect()
    }

    /// To the next message that is seen, or the one before: their pictures, one after another.
    pub fn go_along(&mut self, by: isize) {
        let Some(t) = self.test.filter(|_| self.details) else { return };
        let lines = self.seen(t);
        let at = lines.iter().position(|l| Some(*l) == self.line);
        let to = at.map_or(0, |a| a.saturating_add_signed(by)).min(lines.len().saturating_sub(1));
        if let Some(l) = lines.get(to) {
            (self.line, self.follow) = (Some(*l), 2);
        }
    }

    /// Lines of a test that are seen now.
    fn seen(&self, t: usize) -> Vec<usize> {
        let wanted = self.find.trim();
        let has = |l: &trace::Line| says(l, wanted);
        self.outlines[t].shown(&self.tests[t].log, &self.filter, if wanted.is_empty() { None } else { Some(&has) }, &self.closed[t])
    }

    fn errors(&self) -> Vec<(usize, usize)> {
        self.tests.iter().enumerate().flat_map(|(t, r)| r.errors().into_iter().map(move |l| (t, l))).collect()
    }

    /// The error after what is chosen, or before it.
    fn other_error(&self, forward: bool) -> Option<(usize, usize)> {
        let errors = self.errors();
        // From a test without a line, the first one of its own.
        let here = self.test.map(|t| (t, self.line));
        if forward {
            errors.into_iter().find(|(t, l)| here.is_none_or(|h| (*t, Some(*l)) > h))
        } else {
            errors.into_iter().rev().find(|(t, l)| here.is_some_and(|h| (*t, Some(*l)) < h))
        }
    }

    fn how_many(&self, level: &str) -> usize {
        let of = |r: &TestResult| r.log.iter().filter(|l| l.level == level).count();
        self.test.map_or_else(|| self.tests.iter().map(of).sum(), |t| of(&self.tests[t]))
    }

    fn summary(&self) -> Vec<Said> {
        let wanted = self.find.trim();
        let mut out = Vec::new();
        let mut with = |t: usize, lines: Vec<usize>| if !lines.is_empty() {
            out.push(Said::Test(t));
            out.extend(lines.into_iter().map(|l| Said::Line(t, l)));
        };
        if !wanted.is_empty() || !self.filter.is_whole() {
            let mut left = MOST;
            for (t, r) in self.tests.iter().enumerate() {
                let one = |l: &trace::Line| KINDS.iter().position(|k| *k == l.level).map_or(self.filter.is_whole(), |k| self.filter.kinds[k]) && says(l, wanted);
                let lines: Vec<usize> = (0..r.log.len()).filter(|i| one(&r.log[*i])).take(left).collect();
                left -= lines.len();
                with(t, lines);
            }
            let title = if out.is_empty() { t!("Nothing") } else { t!("What was found in all the tests") };
            out.insert(0, Said::Title(icon::SEARCH, title, look().accent, if left == 0 { tf!("the first {MOST}"; MOST = MOST) } else { String::new() }));
            return out;
        }
        for (t, r) in self.tests.iter().enumerate() {
            with(t, r.errors());
        }
        let errors = out.iter().filter(|s| matches!(s, Said::Line(..))).count();
        // All those that ran, as what an empty page would not say.
        let ran: Vec<usize> = (0..self.tests.len()).filter(|t| !self.tests[*t].skipped).collect();
        let all = (!ran.is_empty()).then(|| Said::Title(icon::LIST, t!("Tests"), look().strong, ran.len().to_string())).into_iter().chain(ran.iter().map(|t| Said::Test(*t))).collect::<Vec<_>>();
        if errors > 0 {
            out.insert(0, Said::Title(icon::ERROR, t!("Errors"), look().bad, errors.to_string()));
        } else {
            out.push(Said::Title(icon::DONE, t!("Without errors"), look().good, String::new()));
        }
        out.extend(all);
        out
    }
}

/// A test in a list, with how it went.
fn test_row(r: &TestResult, how: How, again: &Option<log::Again>, project: bool) -> Row {
    let mut line = Line::default();
    let errors = r.errors().len();
    let (symbol, mark, _) = how.look();
    // In its project there is no room for its groups, that are said with the mouse.
    let name = if project { &r.name } else { r.name.rsplit(" / ").next().unwrap_or(&r.name) };
    line.plain(name, if r.skipped { look().faint } else { look().text });
    if errors > 0 {
        line.small(&format!("   {errors}"), look().bad);
    }
    if !r.label.is_empty() && !project {
        line.small(&format!("   [{}]", r.label), look().faint);
    }
    match again {
        Some(a) if a.good => {
            line.small(t!("   unstable"), look().warn);
        }
        Some(_) if project => {
            line.small(t!("   it fails when repeated too"), look().bad);
        }
        _ => {}
    }
    if project {
        line.small(&format!("   {}", r.project), look().faint);
    }
    Row { mark, icon: symbol, tight: true, line, right: if r.skipped { t!("not run").into() } else { run_ui::time(r.seconds) }, ..Default::default() }
}

impl Studio {
    /// Looks again at the runs of the suite that is open.
    pub(super) fn note_runs(&mut self) {
        let results = self.run_setup().2;
        self.past = self.session.suite.as_ref().map(|s| log::all_runs(&results, &s.path, &s.projects.iter().map(|p| p.path.as_path()).collect::<Vec<_>>())).unwrap_or_default();
        self.last.look(self.past.clone());
    }

    /// The runs of a node of the tree, the last one first, without the one in progress.
    pub(super) fn runs_of(&self, node: &Node) -> Vec<&Past> {
        let now = self.results_in_progress();
        self.past.iter().filter(|p| match node {
            Node::Log(f) => p.folder == *f,
            Node::LogsOf(name) => p.of_project().is_some_and(|o| o.eq_ignore_ascii_case(name)),
            Node::Logs => true,
            _ => false,
        }).filter(|p| now.as_deref() != Some(p.folder.as_path())).collect()
    }

    pub(super) fn ask_to_erase(&mut self, node: Node) {
        let many = self.runs_of(&node).len();
        if many > 0 {
            // The last ones are what is usually wanted.
            let keep = if let Node::Log(_) = node { 0 } else { KEEP.into_iter().rev().find(|k| *k < many).unwrap_or(0) };
            self.erasing = Some((node, keep));
        }
    }

    /// Asks where, and writes a log in another format. It may have many pictures: meanwhile Studio goes on.
    pub(super) fn ask_to_export(&mut self, run: &Path, kind: &'static str) {
        let Some(past) = self.past.iter().find(|p| p.folder == run).cloned() else { return };
        let name = openguitest_studio::export::KINDS.iter().find(|k| k.0 == kind).map_or(kind, |k| t!(k.1));
        let folder = self.exported.clone().or_else(|| std::env::var_os("USERPROFILE").map(|h| Path::new(&h).join("Documents")).filter(|f| f.is_dir()));
        if let Some(file) = files::choose_new(t!("Export the log"), (name, kind), &openguitest_studio::export::name(&past, kind), folder.as_deref()) {
            self.exported = file.parent().map(Into::into);
            self.export(past, file);
        }
    }

    pub(super) fn export(&mut self, past: openguitest_studio::log::Past, file: PathBuf) {
        let ((send, receive), folder) = (std::sync::mpsc::channel(), self.session.settings.runner_folder());
        self.message = Some((true, tf!("Exporting to {}…", file.display())));
        std::thread::spawn(move || {
            let done = openguitest_studio::export::export(&folder, &past, &file);
            let _ = send.send((file, done));
        });
        self.exporting = Some(receive);
    }

    /// Every frame: what has been written is said.
    pub(super) fn follow_export(&mut self, ctx: &egui::Context) {
        let Some(done) = &self.exporting else { return };
        match done.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            got => {
                self.exporting = None;
                self.message = Some(match got {
                    Ok((file, Ok(()))) => (true, tf!("Exported to {}", file.display())),
                    Ok((_, Err(e))) => (false, tf!("The log could not be exported: {e}"; e = e)),
                    Err(_) => (false, t!("The log could not be exported").into()),
                });
            }
        }
    }

    /// Before deleting logs: which ones.
    pub(super) fn erase_window(&mut self, ctx: &egui::Context) {
        let Some((node, mut keep)) = self.erasing.take() else { return };
        let runs = self.runs_of(&node);
        if runs.is_empty() {
            return;
        }
        let one = matches!(node, Node::Log(_));
        let title = match &node {
            Node::LogsOf(name) => tf!("Delete logs of {}", name),
            Node::Log(_) => tf!("Delete the log of {}", runs[0].when()),
            _ => t!("Delete logs of the suite").into(),
        };
        let (mut yes, mut no) = (false, false);
        let (_, leave) = dialog_ui::dialog(ctx, "erase", 460.0, dialog_ui::Head { icon: icon::DELETE, shade: look().bad, title: &title, about: t!("They go to the Recycle Bin of Windows, with their pictures") }, |ui| {
            if !one {
                let said = |k: usize| match k { 0 => tf!("All of them, {}", runs.len()), 1 => t!("All but the last one").into(), k => tf!("All but the last {}", k) };
                dialog_ui::label(ui, t!("Which ones"));
                ComboBox::from_id_salt("which").width(ui.available_width()).selected_text(said(keep)).show_ui(ui, |ui| {
                    for k in [0].into_iter().chain(KEEP).filter(|k| *k < runs.len()) {
                        ui.selectable_value(&mut keep, k, said(k));
                    }
                });
            }
            let many = runs.len() - keep;
            dialog_ui::foot(ui, |_| {}, |ui| {
                yes = ui.add(dialog_ui::danger(&if many == 1 { t!("Delete 1 log").to_string() } else { tf!("Delete {} logs", many) })).clicked();
                no = ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if yes {
            let folders: Vec<PathBuf> = runs[keep..].iter().map(|p| p.folder.clone()).collect();
            self.erase(&folders);
        } else if !no && !leave {
            self.erasing = Some((node, keep));
        }
    }

    fn erase(&mut self, folders: &[PathBuf]) {
        let done = openguitest_studio::log::delete(folders);
        self.close_logs();
        self.note_runs();
        self.message = Some(match done {
            Ok(n) => (true, plan_ui::count(n, t!("log sent to the Recycle Bin"), t!("logs sent to the Recycle Bin"))),
            Err(e) => (false, tf!("Not all the logs could be sent to the Recycle Bin: {e}"; e = e)),
        });
    }

    /// Reads a log, unless it is the one that is being seen.
    pub(super) fn put_log(&mut self, folder: &Path) {
        if self.log.as_ref().is_some_and(|v| v.past.folder == folder && Past::read(folder).is_some_and(|p| p == v.past)) {
            return;
        }
        self.log = None;
        match LogView::open(folder) {
            Ok(v) => self.log = Some(v),
            Err(e) => self.message = Some((false, e)),
        }
    }

    pub fn open_log(&mut self, folder: &Path) {
        self.choose(Chosen::Log(folder.into()));
    }

    /// The next error of the log that is being seen, or the one before.
    pub fn next_error(&mut self, forward: bool) {
        if let Some(v) = self.log.as_mut().filter(|_| matches!(self.chosen, Some(Chosen::Log(_)))) {
            if let Some((t, l)) = v.other_error(forward) {
                v.see(Some(t), Some(l));
            }
        }
    }

    /// To the first step with something to accept, for the captures.
    pub fn go_to_offer(&mut self) {
        let all: Vec<_> = self.log.iter().flat_map(|v| v.errors().into_iter().map(|(t, l)| (v.tests[t].clone(), l))).collect();
        for (r, l) in all {
            if self.go_to_line(&r, l).is_ok() && self.offer.is_some() {
                return;
            }
        }
    }

    pub(super) fn ask_for_log(&mut self) {
        let from = self.run_setup().2;
        if let Some(folder) = files::choose_log(Some(&from)).as_deref().and_then(Path::parent) {
            self.open_log(folder);
        }
    }

    pub(super) fn log_name(&self, folder: &Path) -> String {
        let known = self.past.iter().find(|p| p.folder == folder).or(self.log.as_ref().map(|v| &v.past).filter(|p| p.folder == folder));
        known.map_or_else(|| "Log".into(), |p| format!("{} {}", p.of_project().unwrap_or(&p.suite), p.when()))
    }

    pub(super) fn log_view(&mut self, ui: &mut Ui) {
        // It is given back at the end: what is chosen in it may change the window.
        let Some(mut v) = self.log.take() else { return };
        let mut go = None;
        let (mut accept, mut healed) = (false, None);
        let mut other = None;
        if v.details {
            log_tools(ui, &mut v, &mut other);
            ui.add_space(4.0);
            let frame = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x, y));
            egui::Panel::left("log tests").frame(frame(0, 0)).default_size(270.0).size_range(160.0..=700.0).show(ui, |ui| log_tests(ui, &mut v));
            if v.line.is_some() {
                low_panel(ui, "log detail", Frame::new().inner_margin(Margin { left: 8, right: 0, top: 6, bottom: 0 }), 270.0, 90.0, |ui| log_detail(ui, &mut v, &mut go, &mut accept, &mut healed));
            }
            egui::CentralPanel::no_frame().frame(frame(8, 0)).show(ui, |ui| {
                log_filters(ui, &mut v);
                match v.test {
                    Some(t) => log_lines(ui, &mut v, t, &mut go),
                    None => log_summary(ui, &mut v, &mut go),
                }
            });
        } else {
            summary_ui::show(ui, &mut v);
        }
        picture_ui::show(ui.ctx(), &mut v);
        if v.follow > 0 {
            v.follow -= 1;
            ui.ctx().request_repaint();
        }
        let step = go.map(|(t, l)| (v.tests[t].clone(), l, v.past.suite.clone()));
        self.log = Some(v);
        if let Some(folder) = other {
            self.open_log(&folder);
            return;
        }
        if let Some((project, h)) = healed {
            let known = self.projects().iter().position(|p| p.name.eq_ignore_ascii_case(&project)).ok_or_else(|| tf!("the project {project} is not in the suite that is open"; project = project));
            let name = h.path.last().cloned().unwrap_or_default();
            self.message = Some(match known.and_then(|p| self.session.accept_healed(p, &h)) {
                Ok(()) => (true, tf!("{name} is recognised now as in that run. It has to be saved"; name = name)),
                Err(e) => (false, e),
            });
        }
        if let Some((r, l, suite)) = step {
            let own = self.session.suite.as_ref().is_some_and(|s| s.name.eq_ignore_ascii_case(&suite) || s.projects.iter().any(|p| p.name.eq_ignore_ascii_case(&r.project)));
            let done = if own { self.go_to_line(&r, l) } else { Err(tf!("This log is of {suite}: open that suite to go to the step"; suite = suite)) };
            match done {
                Err(e) => self.message = Some((false, e)),
                Ok(()) if accept => self.accept_offer(),
                Ok(()) => {}
            }
        }
    }

    /// The two views of a log, at the bottom as those of a test.
    pub(super) fn log_sides(&mut self, ui: &mut Ui) {
        let Some(v) = &mut self.log else { return };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (details, symbol, name) in [(false, icon::ACTIVITY, t!("Summary")), (true, icon::LIST, t!("Details"))] {
                if theme::side(ui, symbol, name, v.details == details) {
                    v.details = details;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if theme::tool(ui, icon::FOLDER, t!("Open the folder of the results"), "", true) {
                    run_ui::open_outside(&v.past.folder);
                }
                let report = v.past.folder.join("report.html");
                if theme::tool(ui, icon::PAGE, t!("Open the report to share it"), "", report.is_file()) {
                    run_ui::open_outside(&report);
                }
            });
        });
    }

    /// The picture of the chosen message over the whole window.
    pub(crate) fn enlarge_picture(&mut self) {
        if let Some(v) = &mut self.log {
            v.viewer = Some(Default::default());
        }
    }

    /// Looking for something in a log is done in its messages.
    pub(super) fn log_details(&mut self) {
        if let Some(v) = self.log.as_mut().filter(|_| matches!(self.chosen, Some(Chosen::Log(_)))) {
            v.details = true;
        }
    }
}

/// `other` is the folder of a repetition to be seen.
fn log_tools(ui: &mut Ui, v: &mut LogView, other: &mut Option<PathBuf>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(t!("Go to the error:")).color(look().dim));
        for (symbol, name, keys, forward) in [(icon::UP, t!("Previous error"), t!("Shift+F8"), false), (icon::DOWN, t!("Next error"), "F8", true)] {
            let to = v.other_error(forward);
            if theme::tool(ui, symbol, name, keys, to.is_some()) {
                if let Some((t, l)) = to {
                    v.see(Some(t), Some(l));
                }
            }
        }
        if let Some(t) = v.test {
            ui.separator();
            if theme::tool(ui, icon::UNFOLD, t!("Unfold everything"), "", true) {
                v.closed[t].clear();
            }
            if theme::tool(ui, icon::FOLD, t!("Fold everything"), "", true) {
                v.closed[t] = (0..v.tests[t].log.len()).filter(|i| v.tests[t].log[*i].level == "Folder").collect();
            }
            if let Some(a) = &v.again[t] {
                let hint = if a.good { t!("It went well when repeated: it is unstable") } else { t!("It failed when repeated too") };
                if ui.add(theme::button(icon::REPEAT, t!("See the repetition"))).on_hover_text(hint).clicked() {
                    *other = Some(a.folder.clone());
                }
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(TextEdit::singleline(&mut v.find).id(find_box("log")).hint_text(if v.test.is_some() { t!("Search in this test") } else { t!("Search in all the tests") }).background_color(look().field_over_back).desired_width(220.0)).on_hover_text("Ctrl+F");
            if (!v.filter.is_whole() || !v.find.is_empty()) && ui.button(t!("See the whole log")).clicked() {
                v.filter = Filter::default();
                v.find.clear();
            }
        });
    });
}

/// What is seen, by its kind.
fn log_filters(ui: &mut Ui, v: &mut LogView) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, kind) in KINDS.iter().enumerate() {
            let (symbol, shade, _, many) = look_of(kind);
            let n = v.how_many(kind);
            let mut on = v.filter.kinds[i];
            let name = format!("{}{} ({n})", many[..1].to_uppercase(), &many[1..]);
            // The icon goes to the next line with its box, and not alone.
            let long = ui.painter().layout_no_wrap(name.clone(), egui::TextStyle::Button.resolve(ui.style()), look().text).size().x + 46.0;
            if ui.available_size_before_wrap().x < long {
                ui.end_row();
            }
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, ui.spacing().interact_size.y), egui::Sense::hover());
            theme::paint_symbol(ui.painter(), rect.center(), symbol, 13.0, if n > 0 { shade } else { look().off });
            let text = RichText::new(name).color(if n > 0 { look().text } else { look().off });
            let r = theme::check(ui, &mut on, text).on_hover_text(t!("Double click: only this"));
            if r.double_clicked() {
                v.filter.kinds = KINDS.map(|k| k == *kind);
            } else if r.changed() {
                v.filter.kinds[i] = on;
            }
            ui.add_space(6.0);
        }
    });
    ui.add_space(4.0);
}

/// How each test went the last time: the logs are read apart, that may be long.
#[derive(Default)]
pub(super) struct Last {
    pub value: log::Results,
    work: Option<std::sync::mpsc::Receiver<log::Results>>,
}

impl Last {
    fn look(&mut self, past: Vec<Past>) {
        // In the tests at once: what is seen cannot depend on when it comes.
        if cfg!(test) {
            self.value = log::last_results(&past);
            return;
        }
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || send.send(log::last_results(&past)));
        self.work = Some(receive);
    }

    /// Every frame.
    pub fn follow(&mut self, ctx: &egui::Context) {
        let Some(work) = &self.work else { return };
        match work.try_recv() {
            Ok(v) => (self.value, self.work) = (v, None),
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            Err(_) => self.work = None,
        }
    }
}

/// What the list of the tests of a log has.
enum Listed {
    Whole,
    Project(String),
    /// A group of the plan, by its name and how deep it is, and the first and the last of its tests.
    Group(String, usize, (usize, usize)),
    Test(usize, usize),
    /// A scenario of a test.
    Part(usize, usize, trace::Part),
}

/// The rows of that list: the groups are as in the plan.
fn listed(v: &LogView) -> Vec<Listed> {
    let mut rows = vec![Listed::Whole];
    // In a run of one project, the first row is already that project.
    let mut project = v.past.of_project().unwrap_or("").to_string();
    let mut groups: Vec<String> = vec![];
    // What did not run has nothing to be seen: the summary says which ones.
    for (t, r) in v.tests.iter().enumerate().filter(|(_, r)| !r.skipped && (!v.only_bad || !r.errors().is_empty())) {
        if r.project != project {
            project = r.project.clone();
            groups.clear();
            rows.push(Listed::Project(project.clone()));
        }
        let mut path: Vec<String> = r.name.split(" / ").map(String::from).collect();
        path.pop();
        let same = groups.iter().zip(&path).take_while(|(a, b)| a == b).count();
        for (n, g) in path.iter().enumerate().skip(same) {
            let within = |x: &TestResult| x.project == r.project && x.name.split(" / ").zip(&path[..=n]).filter(|(a, b)| a == b).count() == n + 1;
            let last = (t..v.tests.len()).take_while(|i| within(&v.tests[*i])).last().unwrap_or(t);
            rows.push(Listed::Group(g.clone(), n + 1, (t, last)));
        }
        let depth = path.len() + 1;
        groups = path;
        rows.push(Listed::Test(t, depth));
        rows.extend(v.scenes[t].iter().filter(|p| !v.only_bad || p.worst == 2).map(|p| Listed::Part(t, depth + 1, p.clone())));
    }
    rows
}

/// The tests, by the projects that run them.
fn log_tests(ui: &mut Ui, v: &mut LogView) {
    theme::check(ui, &mut v.only_bad, t!("Only those with errors"));
    let rows = listed(v);
    let mut chosen = None;
    let here = |r: &Listed| match r {
        Listed::Whole => v.test.is_none(),
        Listed::Test(t, _) => v.test == Some(*t) && !v.scenes[*t].iter().any(|p| Some(p.line) == v.line),
        Listed::Part(t, _, p) => v.test == Some(*t) && v.line == Some(p.line),
        _ => false,
    };
    let at = rows.iter().position(here).filter(|_| v.follow > 0);
    let worst = |own: &dyn Fn(usize) -> bool| [How::Bad, How::Warned].into_iter().find(|h| v.hows.iter().enumerate().any(|(i, x)| x == h && own(i))).unwrap_or(How::Good).look();
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt("log tests").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
        if let Some(at) = at {
            theme::show_row(ui, at, range.start);
        }
        for r in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
            let (mut line, selected) = (Line::default(), here(r));
            match r {
                Listed::Project(name) => {
                    line.strong(name, look().strong);
                    let of = worst(&|i| v.tests[i].project == *name);
                    theme::row(ui, Row::flat(of.0, of.1, line)).response.on_hover_text(name);
                }
                Listed::Group(name, depth, (from, to)) => {
                    line.strong(name, look().text);
                    let of = worst(&|i| (*from..=*to).contains(&i));
                    theme::row(ui, Row { depth: *depth, tight: true, ..Row::flat(of.0, of.1, line) }).response.on_hover_text(name);
                }
                Listed::Whole => {
                    line.strong(&v.title, look().strong);
                    let of = worst(&|_| true);
                    if theme::row(ui, Row { selected, ..Row::flat(of.0, of.1, line) }).response.clicked() {
                        chosen = Some((None, None));
                    }
                }
                Listed::Test(t, depth) => {
                    let r = &v.tests[*t];
                    let done = theme::row(ui, Row { depth: *depth, selected, ..test_row(r, v.hows[*t], &v.again[*t], false) }).response;
                    if done.clicked() {
                        chosen = Some((Some(*t), None));
                    }
                    let more = v.again[*t].as_ref().map_or("", |a| if a.good { t!("\nUnstable: it went well when repeated") } else { t!("\nIt failed when repeated too") });
                    done.on_hover_text(format!("{}{}{more}", r.name, if r.label.is_empty() { String::new() } else { format!("\n{}", r.label) }));
                }
                Listed::Part(t, depth, p) => {
                    let done = theme::row(ui, Row { depth: *depth, selected, ..part_row(p) }).response;
                    if done.clicked() {
                        chosen = Some((Some(*t), Some(p.line)));
                    }
                    done.on_hover_text(&p.name);
                }
            }
        }
    });
    match chosen {
        Some((t, None)) => (v.test, v.line) = (t, None),
        Some((t, l)) => v.see(t, l),
        None => {}
    }
}

/// A scenario in a list, with how it went.
pub(super) fn part_row(p: &trace::Part) -> Row {
    let (symbol, mark, _) = [How::Good, How::Warned, How::Bad][usize::from(p.worst.min(2))].look();
    let mut line = Line::default();
    line.plain(&p.name, look().text);
    Row { mark, icon: symbol, tight: true, line, right: run_ui::time(p.seconds), ..Default::default() }
}

/// The line of a log, as it is in a list.
fn log_row(l: &trace::Line, worst: u8, columns: Option<(&[f32], String, f64)>) -> Row {
    let (symbol, mut mark, ..) = look_of(&l.level);
    let folder = l.level == "Folder";
    if folder {
        mark = [mark, look().warn, look().bad][usize::from(worst.min(2))];
    }
    let shade = match l.level.as_str() { "Error" => look().bad, "Warning" => look().warn, "Folder" => look().strong, _ => look().text };
    let mut line = Line::default();
    line.plain(l.told.as_deref().unwrap_or(first_line(&l.text)), shade);
    let Some((starts, when, since)) = columns else {
        if l.picture.is_some() {
            line.small(t!("   with picture"), look().faint);
        }
        return Row { mark, icon: symbol, line, right: openguitest_studio::lang::decimals(format!("{:.1} s", l.seconds)), ..Default::default() };
    };
    let (mut time, mut picture, mut past) = (Line::default(), Line::default(), Line::default());
    time.plain(&when, look().dim);
    if l.picture.is_some() {
        picture.add(icon::PICTURE, FontId::new(13.0, theme::icon_font()), look().accent);
    }
    // Where the time goes.
    past.plain(&openguitest_studio::lang::decimals(format!("{since:.2}")), if since >= 5.0 { look().warn } else { look().off });
    Row { mark, icon: symbol, line, cells: starts.iter().copied().zip([time, picture, past]).collect(), ..Default::default() }
}

/// The time of a message or, without knowing when its test began, the seconds since then.
fn when(r: &TestResult, l: &trace::Line) -> String {
    r.started.as_ref().map_or_else(|| openguitest_studio::lang::decimals(format!("{:.1} s", l.seconds)), |s| s.after(l.seconds))
}

fn log_lines(ui: &mut Ui, v: &mut LogView, t: usize, go: &mut Option<(usize, usize)>) {
    let r = &v.tests[t];
    let free = v.find.trim().is_empty() && v.filter.is_whole();
    let lines = v.seen(t);
    if lines.is_empty() {
        let text = if r.skipped { t!("Not run: another test failed before, or the run was aborted") } else if r.log.is_empty() { t!("This test left nothing in the log") } else { t!("Nothing of this test is like that") };
        ui.label(RichText::new(text).color(look().dim));
        return;
    }
    let names = [(t!("Message"), ""), (t!("Time"), t!("Without knowing when the test began, the seconds since then")), (t!("Picture"), ""), (t!("Diff. (s)"), t!("Seconds since the previous message"))];
    // What is not the message takes what it needs.
    let width = ui.available_width().max(420.0);
    v.parts = columns_ui::parts(&v.parts, &[218.0, 138.0, 74.0].map(|w| 1.0 - w / width));
    let (starts, _) = columns_ui::head(ui, "log lines", &[], &names, &mut v.parts);
    let (mut fold, mut chosen) = (None, None);
    let at = lines.iter().position(|l| Some(*l) == v.line).filter(|_| v.follow > 0);
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt(("log lines", t)).auto_shrink(false).show_rows(ui, ROW, lines.len(), |ui, range| {
        if let Some(at) = at {
            theme::show_row(ui, at, range.start);
        }
        for &i in &lines[range.start.min(lines.len())..range.end.min(lines.len())] {
            let l = &r.log[i];
            let folder = (l.level == "Folder" && free).then(|| !v.closed[t].contains(&i));
            let done = theme::row(ui, Row { depth: l.depth, fold: folder, selected: v.line == Some(i), ..log_row(l, v.outlines[t].worst[i], Some((&starts, when(r, l), l.seconds - if i > 0 { r.log[i - 1].seconds } else { 0.0 }))) });
            if done.fold_clicked {
                fold = Some(i);
            } else if done.response.clicked() {
                chosen = Some(i);
            }
            if done.response.double_clicked() && l.level == "Error" {
                *go = Some((t, i));
            }
        }
    });
    if let Some(i) = fold {
        if !v.closed[t].remove(&i) {
            v.closed[t].insert(i);
        }
    }
    if chosen.is_some() {
        v.line = chosen;
    }
}

fn log_summary(ui: &mut Ui, v: &mut LogView, go: &mut Option<(usize, usize)>) {
    let rows = v.summary();
    let mut to = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt("log summary").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
        for row in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
            match row {
                Said::Title(symbol, text, shade, more) => {
                    let mut line = Line::default();
                    line.strong(text, *shade).small(&format!("   {more}"), look().dim);
                    theme::row(ui, Row::flat(symbol, *shade, line));
                }
                Said::Test(t) => {
                    if theme::row(ui, test_row(&v.tests[*t], v.hows[*t], &v.again[*t], true)).response.clicked() {
                        to = Some((*t, None));
                    }
                }
                Said::Line(t, l) => {
                    let line = &v.tests[*t].log[*l];
                    let done = theme::row(ui, Row { depth: 1, tight: true, ..log_row(line, 0, None) }).response;
                    if done.double_clicked() && line.level == "Error" {
                        *go = Some((*t, *l));
                    } else if done.clicked() {
                        to = Some((*t, Some(*l)));
                    }
                    done.on_hover_text_at_pointer(&line.text);
                }
            }
        }
    });
    if let Some((t, l)) = to {
        // What was found here stays looked for in the test.
        v.see(Some(t), l);
    }
}

/// All that a line says, and its picture.
fn log_detail(ui: &mut Ui, v: &mut LogView, go: &mut Option<(usize, usize)>, accept: &mut bool, healed: &mut Option<(String, Healed)>) {
    let (Some(t), Some(i)) = (v.test, v.line) else { return };
    let Some(l) = v.tests[t].log.get(i).cloned() else { return };
    let (symbol, shade, name, _) = look_of(&l.level);
    ui.horizontal(|ui| {
        if l.picture.is_some() {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (text, symbol, name) in [(false, icon::PICTURE, t!("Picture")), (true, icon::COMMENT, t!("Whole message"))] {
                if theme::side(ui, symbol, name, v.text == text) {
                    v.text = text;
                }
            }
        } else {
            ui.label(theme::symbol(symbol, 14.0, shade));
            ui.label(RichText::new(format!("{}{} · {}", name[..1].to_uppercase(), &name[1..], openguitest_studio::lang::decimals(format!("{:.2} s", l.seconds)))).color(look().dim));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if theme::tool(ui, icon::CLOSE, t!("Close the detail"), "", true) {
                v.line = None;
            }
            let seen = l.picture.is_some() && !v.text;
            if theme::tool(ui, icon::COPY, if seen { t!("Copy the picture") } else { t!("Copy the message") }, "", true) {
                if seen { v.copy_picture(ui.ctx()) } else { ui.ctx().copy_text(l.text.clone()) }
            }
            if seen && theme::tool(ui, icon::UNFOLD, t!("Enlarge the picture"), "", true) {
                v.viewer = Some(Default::default());
            }
            if let Some(to) = &l.link {
                // Only what can be opened: an address of a page, or a file that is there.
                let page = ["http://", "https://"].iter().any(|p| to.to_ascii_lowercase().starts_with(p));
                if ui.add_enabled(page || Path::new(to).is_file(), theme::button(icon::OPEN, if page { t!("Open") } else { t!("See the folder") })).on_hover_text(to).on_disabled_hover_text(tf!("It cannot be opened from here: {}", to)).clicked() {
                    if page { run_ui::open_outside(Path::new(to)) } else { run_ui::show_in_folder(Path::new(to)) }
                }
            }
            if l.level == "Error" && ui.add(theme::main_button(icon::TEST, t!("Go to the step"))).on_hover_text(t!("Also with a double click on the error")).clicked() {
                *go = Some((t, i));
            }
            let new = l.level == "Error" && (l.table.is_some() || l.new.is_some() || trace::refused(&l.text).is_some_and(|r| ["equal to", "text that contains"].contains(&r.condition.as_str())));
            if new && ui.add(theme::button(icon::TICK, t!("Accept the new value"))).on_hover_text(t!("The test will expect what there was in the application. It can be undone")).clicked() {
                (*go, *accept) = (Some((t, i)), true);
            }
            if let Some(h) = Some(&l).filter(|l| l.level == "Warning").and_then(|l| Healed::read(&l.text)) {
                if ui.add(theme::button(icon::TICK, t!("Take it to the name mapping"))).on_hover_text(t!("From now on, the control is recognised by what it had in the run. It can be undone")).clicked() {
                    *healed = Some((v.tests[t].project.clone(), h));
                }
            }
        });
    });
    ui.add_space(4.0);
    v.load_picture(ui.ctx());
    let room = ui.available_size();
    if let Some((_, Some(texture))) = v.picture.clone().filter(|_| !v.text) {
        let (rect, _) = ui.allocate_exact_size(room, egui::Sense::hover());
        ui.painter().rect_filled(rect, 4.0, look().raised);
        let size = texture.resolution_vec2();
        // It is not made bigger than it is.
        let scale = (rect.width() / size.x).min(rect.height() / size.y).min(1.0);
        let r = ui.put(egui::Rect::from_center_size(rect.center(), size * scale), egui::Image::new(&texture).fit_to_exact_size(size * scale).sense(egui::Sense::click()));
        if let Some(m) = &l.mark {
            picture_ui::draw(ui.painter(), r.rect, scale, m);
        }
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t!("Click to enlarge it")).clicked() {
            v.viewer = Some(Default::default());
        }
        return;
    }
    ScrollArea::vertical().id_salt(("log text", t, i)).auto_shrink(false).show(ui, |ui| {
        if let Some(told) = &l.told {
            ui.add(egui::Label::new(RichText::new(told).color(look().strong)).selectable(true).wrap());
        }
        ui.add(egui::Label::new(RichText::new(&l.text).color(look().text)).selectable(true).wrap());
        if v.picture.as_ref().is_some_and(|p| p.1.is_none()) {
            ui.label(RichText::new(t!("Its picture is no longer there")).small().color(look().faint));
        }
    });
}
