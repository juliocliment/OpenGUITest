//! The window with all the settings, of the editor and of the runner. Each one is written in its file when it is changed: there is
//! nothing to accept. What each one is comes from the table `PAGES`; the rest only paints it.

use super::*;
use eframe::egui::{TextEdit, vec2};
use openguitest_formats::ini;
use openguitest_studio::settings::{Choices, FORMATS, formats};

#[derive(Clone, Copy)]
enum How {
    /// Value and how it is said.
    Choice(&'static [(&'static str, &'static str)]),
    Yes,
    /// Its unit, and between what numbers. With decimals or without them.
    Number { unit: &'static str, from: f64, to: f64, whole: bool },
    /// What is said when it is empty.
    Text(&'static str),
    Suite(&'static str),
    Folder(&'static str),
    /// A python.exe. The one that would be used is said below.
    Python(&'static str),
    Formats,
    /// One of the folder `lang`.
    Language,
    /// The real mouse: only until the editor is closed, because it takes the computer.
    RealInput,
}

struct Opt {
    /// In `runner.ini`, and not in the file of the editor.
    runner: bool,
    section: &'static str,
    key: &'static str,
    name: &'static str,
    about: &'static str,
    usual: &'static str,
    how: How,
}

const fn own(key: &'static str, name: &'static str, about: &'static str, usual: &'static str, how: How) -> Opt {
    Opt { runner: false, section: "Editor", key, name, about, usual, how }
}

const fn agent(key: &'static str, name: &'static str, about: &'static str, usual: &'static str, how: How) -> Opt {
    Opt { runner: false, section: "Agents", key, name, about, usual, how }
}

const fn run(section: &'static str, key: &'static str, name: &'static str, about: &'static str, usual: &'static str, how: How) -> Opt {
    Opt { runner: true, section, key, name, about, usual, how }
}

struct Page {
    icon: &'static str,
    name: &'static str,
    about: &'static str,
    list: &'static [Opt],
}

pub(super) const RUN: usize = 2;

const PAGES: [Page; 8] = [
    Page { icon: icon::SUN, name: n!("Appearance"), about: "", list: &[
        own("language", n!("Language"), n!("That of the windows and the messages of Studio. What a run writes in its log is in English."), "auto", How::Language),
        own("theme", n!("Colours"), "", "auto", How::Choice(&[("auto", n!("Those of Windows")), ("dark", n!("Dark")), ("light", n!("Light"))])),
        own("zoom", n!("Size of the interface"), n!("Also with Ctrl and + or -."), "100", How::Number { unit: "%", from: 60.0, to: 250.0, whole: true }),
        own("steps", n!("Steps of a test"), "", "columns", How::Choice(&[("columns", n!("In columns, as in TestComplete")), ("sentences", n!("In sentences"))])),
        own("values", n!("Values always in view"), n!("Those of the chosen step, at the right. If not, they unfold from a strip or with a double click on the step."), "yes", How::Yes),
        own("operations", n!("Operations always in view"), n!("Next to the steps, to drag them to the test. If not, they unfold from a strip."), "yes", How::Yes),
        own("description", n!("Column with the description of the steps"), n!("Without it, the others have more room, and it is said when the mouse is on the step."), "yes", How::Yes),
        own("tree", n!("Order of the tests in the tree"), n!("It does not change the order in which they run."), "list", How::Choice(&[("list", n!("As in their list")), ("name", n!("By name"))])),
        own("projects", n!("Projects always in view"), n!("If not, they unfold from a strip at the left."), "yes", How::Yes),
        run("Window", "position", n!("Status window of a run"), n!("Says which test is running and how many errors it has. With Ctrl pressed it is dragged to another place."), "top-right", How::Choice(&[
            ("top-right", n!("Top right")), ("top-left", n!("Top left")), ("bottom-right", n!("Bottom right")), ("bottom-left", n!("Bottom left")), ("no", n!("Do not show it"))])),
    ] },
    Page { icon: icon::EDIT, name: "Editor", about: "", list: &[
        own("open", n!("Open at the start"), n!("A suite or a project."), "", How::Suite(n!("The last thing that was open"))),
        own("invisibles", n!("Show the spaces and line breaks of the scripts"), "", "no", How::Yes),
        own("front", n!("Come to the front in each pause"), n!("When a run stops at a step, instead of the tested program. If not, a menu that it has open stays so."), "yes", How::Yes),
        own("program", n!("Program that the inspector looks at"), n!("Hardly ever needed: it is the one that TestedApps opens and is in the name mapping."), "", How::Text(n!("That of TestedApps"))),
        own("updates", n!("Say when there is a later version"), n!("When Studio is opened, once a day at most, it asks GitHub. Nothing is said of this computer or of the suites, and nothing is downloaded."), "yes", How::Yes),
        own("update_window", n!("Show what is new in a later version when Studio is opened"), n!("If not, it is only said at the bottom of the window."), "yes", How::Yes),
    ] },
    Page { icon: icon::PLAY, name: n!("Run¦noun"), about: n!("They count when running from here and from the console."), list: &[
        run("Run", "settings", n!("Pauses and windows in the way"), n!("With what each project says, it acts as TestComplete. With what the runner says there are no pauses and no window is closed."), "project",
            How::Choice(&[("project", n!("What each project says")), ("own", n!("What the runner says"))])),
        run("Run", "on_error", n!("If a test fails"), n!("What is chosen here goes before what each project says."), "", How::Choice(&run_ui::ON_ERROR)),
        run("Run", "close_windows", n!("Close the windows that a failed test leaves open"), n!("So they are not in the way of the next one. If the whole run stops, they stay as they are."), "no", How::Yes),
        run("Run", "retry", n!("Run again at the end the tests that fail"), n!("Those that go well the second time are marked as unstable."), "no", How::Yes),
        run("Run", "pace", n!("The least that each action lasts"), n!("So that it can be seen. What the program takes counts: a slow one does not wait more. With 0 it goes as fast as it can. It does not count with the real mouse."), "400", How::Number { unit: "ms", from: 0.0, to: 60000.0, whole: true }),
        run("Run", "python", n!("Python for the scripts"), n!("The python.exe that runs the scripts of Python: 3.8 or later, better the last 3.x. TestComplete brings 3.13, in case a script needs to be the same."), "", How::Python(n!("The last one that is installed"))),
        run("Run", "java", n!("Java for the scripts"), n!("The folder of the Java, 8 or later, that has the classes that the scripts use with JavaClasses."), "", How::Folder(n!("The one that is installed"))),
        run("Run", "fill_map", n!("Add to the name mapping the controls that are missing"), n!("When each project ends, those that its tests have used and were not there."), "yes", How::Yes),
        run("Run", "any_scale", n!("Find the images at any scale of the screen"), n!("Those of the image repository that are not seen as they were taken are looked for as they would be from 100 to 200 %. TestComplete does not do it."), "yes", How::Yes),
        run("Run", "heal", n!("Self-healing: use the control that is most like one that has changed"), n!("Next to where it was and of the same class. The log warns about it, and the name mapping does not change. In doubt none is used, and the step fails."), "no", How::Yes),
        Opt { runner: false, section: "", key: "physical", name: n!("With the real mouse and keyboard"), about: n!("The computer cannot be touched meanwhile: moving the mouse, or the Pause key, stops the run. It is turned off by itself when Studio is closed."), usual: "", how: How::RealInput },
    ] },
    Page { icon: icon::TIMER, name: n!("Waits"), about: n!("A test that goes well does not take longer with higher values."), list: &[
        run("Run", "wait", n!("Longest wait for a control"), n!("Only in the projects that do not say it in their properties."), "10", How::Number { unit: n!("seconds"), from: 0.0, to: 3600.0, whole: false }),
        run("Run", "patience", n!("Patience"), n!("By how much the waits are multiplied on a slow computer, such as a Jenkins node: 2 or 3."), "1", How::Number { unit: n!("times"), from: 1.0, to: 20.0, whole: false }),
        run("Run", "max_test", n!("Time limit of each test"), n!("After it, the test fails and the next one runs. With 0 there is no limit."), "0", How::Number { unit: n!("minutes"), from: 0.0, to: 100000.0, whole: true }),
        run("Run", "max_run", n!("Time limit of the whole run"), n!("After it, the test in progress fails and nothing else runs. With 0 there is no limit."), "0", How::Number { unit: n!("seconds"), from: 0.0, to: 4294967.0, whole: true }),
    ] },
    Page { icon: icon::REPORT, name: n!("Results"), about: "", list: &[
        run("Report", "pictures", n!("Keep pictures"), n!("In each step, everything that the test did is seen, but it takes longer and more space."), "errors", How::Choice(&run_ui::PICTURES)),
        run("Report", "formats", n!("What a run leaves"), n!("From Studio, the log and JUnit are always kept, because it needs them to show the run."), "tclog,html,junit", How::Formats),
    ] },
    Page { icon: icon::SHIELD, name: n!("Isolation"), about: n!("To leave alone the computer of whoever runs the tests. With programs that are not made with Delphi, the first two have no effect."), list: &[
        run("Isolation", "printers", n!("Print only on"), n!("The names, separated by commas. What the program sends to another printer goes to the last one."), "", How::Text(n!("Any printer"))),
        run("Isolation", "hold_documents", n!("Do not open documents or pages"), n!("Those that the program opens with others are written in the log. A test that waits for the browser will fail."), "no", How::Yes),
        run("Isolation", "files", n!("Leave in another folder what the tests write"), n!("What is out of the folder of the program."), "", How::Folder(n!("Where each test says"))),
        run("Isolation", "only_local", n!("Do not leave this computer"), n!("The tests do not reach databases or services of others. What the program does by itself is not prevented."), "no", How::Yes),
    ] },
    Page { icon: icon::POINTER, name: n!("Agents"), about: n!("What an agent of AI can do here, by OpenGUITestMcp.exe. It works with the suite that is open, and what it does is seen."), list: &[
        agent("agents", n!("Read the suite"), n!("Its tests, scripts, tables and logs, and the controls of the programs that it tests. Without it, an agent can do nothing."), "yes", How::Yes),
        agent("agent_run", n!("Run the tests"), n!("A test does all that it says, also when an agent runs it. It can also open the programs of the suite."), "no", How::Yes),
        agent("agent_edit", n!("Change the suite"), n!("In the window, without saving: it is seen, and Ctrl+Z undoes it."), "no", How::Yes),
        agent("agent_save", n!("Save what it changes"), n!("With this, it can change a test and run it by itself. With the other two, it can do in this computer all that a test can."), "no", How::Yes),
        agent("agent_folders", n!("Folders whose suites it can open"), n!("Separated by semicolons. Besides those that have been opened here."), "", How::Text(n!("Only those that have been opened"))),
        agent("agent_read_folders", n!("Folders where it can only read"), n!("Separated by semicolons. It does not run anything of them, whatever is chosen above."), "", How::Text(n!("None¦folder"))),
        agent("agent_options", n!("Options of its runs"), n!("As in the command line of the runner. For example, --only-local --hold-documents, to leave the computer alone."), "", How::Text(n!("None¦option"))),
    ] },
    Page { icon: icon::SLIDERS, name: n!("Advanced"), about: "", list: &[
        own("runner", n!("Folder of the runner"), n!("Where OpenGUITestRunner.exe is, with its settings."), "", How::Folder(n!("The same as Studio"))),
        run("Run", "suites", n!("Folder of the suites"), n!("Only for the console, when a suite is given by its name. It can have variables, such as %Work%."), "", How::Folder(n!("Around where it is run"))),
        own("graphics", n!("How the window is drawn"), n!("It is noticed when Studio is opened again."), "auto", How::Choice(&[("auto", n!("Automatic")), ("opengl", "OpenGL"), ("directx", "DirectX 12"), ("software", n!("DirectX 12, without a graphics card"))])),
    ] },
];

#[derive(Default)]
pub(super) struct Options {
    /// Where the runner is, that knows which Python there is.
    runner: PathBuf,
    page: usize,
    search: String,
    /// What is being typed, that is written when it is left.
    typing: Option<(&'static str, String)>,
    /// What could not be written, and why.
    wrong: Option<(&'static str, String)>,
    /// Whether to put everything as usual is being asked.
    asking: bool,
}

/// A value that is going to be written; without it, the usual one.
type Change = (&'static Opt, Option<String>);

fn all() -> impl Iterator<Item = &'static Opt> {
    PAGES.iter().flat_map(|p| p.list)
}

fn languages() -> Vec<(&'static str, &'static str)> {
    [("auto", n!("That of Windows")), ("en", "English")].into_iter().chain(openguitest_studio::lang::all().iter().map(|l| (l.code.as_str(), l.name.as_str()))).collect()
}

/// All that it says, also what can be chosen in it.
fn words(o: &Opt) -> String {
    let names: Vec<&str> = match o.how {
        How::Choice(list) => list.iter().map(|c| t!(c.1)).collect(),
        How::Language => languages().iter().map(|l| l.1).collect(),
        How::Formats => FORMATS.iter().map(|f| t!(f.1)).collect(),
        _ => vec![],
    };
    format!("{} {} {} {}", t!(o.name), t!(o.about), o.key, names.join(" "))
}

/// What is wrong with something typed, or how it is written.
fn checked(o: &Opt, text: &str) -> Result<Option<String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let text = match o.how {
        How::Number { from, to, whole, .. } => {
            let n = text.replace(',', ".").parse::<f64>().ok().filter(|n| (from..=to).contains(n) && (!whole || n.fract() == 0.0));
            n.ok_or_else(|| tf!("It has to be a{} number between {from} and {to}", if whole { t!(" whole") } else { "" }; from = from, to = to))?.to_string()
        }
        How::Folder(_) if !Path::new(text).is_absolute() && !text.starts_with('%') => return Err(t!("It has to be the whole path of a folder").into()),
        How::Suite(_) | How::Python(_) if !Path::new(text).is_file() => return Err(t!("That file is not there").into()),
        _ => text.to_string(),
    };
    Ok(Some(text).filter(|t| t != o.usual))
}

impl Studio {
    pub(super) fn open_options(&mut self, page: usize) {
        if self.set_aside() {
            self.options = Some(Options { page, runner: self.session.settings.runner_folder(), ..Default::default() });
        }
    }

    /// The settings of the runner, as they are now in its file.
    pub(super) fn run_choices(&self) -> Choices {
        Choices::load(Some(self.session.settings.runner_file()), self.session.settings.given())
    }

    fn own_choices(&self) -> Choices {
        Choices::load(self.recent.source(), self.session.settings.given())
    }

    /// Writes one, and uses it from now on.
    fn write_option(&mut self, o: &Opt, value: Option<&str>) -> Result<(), String> {
        if o.runner {
            return self.run_choices().set(o.section, o.key, value);
        }
        // What has been changed in the window and is not written yet would be lost when reading it again.
        self.recent.save();
        let mut now = self.own_choices();
        now.set(o.section, o.key, value)?;
        self.read_recent();
        if ["open", "runner", "program", "graphics"].contains(&o.key) {
            let settings = now.settings();
            self.session.use_settings(settings);
        }
        Ok(())
    }

    /// One of the runner, chosen in a menu.
    pub(super) fn choose_run_option(&mut self, key: &str, value: &str) {
        let Some(o) = all().find(|o| o.runner && o.key == key) else { return };
        if let Err(e) = self.write_option(o, Some(value).filter(|v| *v != o.usual)) {
            self.message = Some((false, e));
        }
    }

    fn change_options(&mut self, changes: Vec<Change>) {
        for (o, value) in changes {
            let done = self.write_option(o, value.as_deref());
            if let Some(w) = &mut self.options {
                w.wrong = done.err().map(|e| (o.key, e));
            }
        }
    }

    pub(super) fn options_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.options.take() else { return };
        let files = [self.own_choices(), self.run_choices()];
        let (mut changes, mut close, mut physical, mut project): (Vec<Change>, bool, bool, bool) = (vec![], false, self.running.physical, false);
        let set = |o: &Opt| if matches!(o.how, How::RealInput) { physical } else { files[usize::from(o.runner)].written(o.key).is_some() };
        let marked: Vec<bool> = PAGES.iter().map(|p| p.list.iter().any(set)).collect();
        let changed: Vec<&'static Opt> = all().filter(|o| !matches!(o.how, How::RealInput) && set(o)).collect();
        let height = (ctx.content_rect().height() - 190.0).clamp(260.0, 520.0);
        let (_, leave) = dialog_ui::bare(ctx, "options", 860.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t!("Settings")).font(FontId::new(18.0, theme::bold())).color(look().strong));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(TextEdit::singleline(&mut w.search).id(egui::Id::unique("options search")).hint_text(t!("Search for a setting")).margin(Margin::symmetric(8, 6)).desired_width(230.0));
                });
            });
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.allocate_ui_with_layout(vec2(176.0, height), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(176.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, p) in PAGES.iter().enumerate() {
                        let chosen = w.search.trim().is_empty() && w.page == i;
                        let mut line = Line::default();
                        line.plain(t!(p.name), if chosen { look().strong } else { look().text });
                        let mut row = Row::flat(p.icon, if chosen { look().accent } else { look().dim }, line);
                        row.selected = chosen;
                        let r = theme::row(ui, row).response;
                        if marked[i] {
                            ui.painter().circle_filled(r.rect.right_center() - vec2(12.0, 0.0), 3.0, look().accent);
                        }
                        if r.clicked() {
                            w.page = i;
                            w.search.clear();
                        }
                    }
                });
                Frame::new().fill(look().back).corner_radius(8.0).stroke(egui::Stroke::new(1.0, look().line)).inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(height - 28.0);
                    ui.visuals_mut().extreme_bg_color = look().field_over_back;
                    ui.visuals_mut().text_edit_bg_color = Some(look().field_over_back);
                    ScrollArea::vertical().id_salt(("options", w.page)).auto_shrink([false, false]).show(ui, |ui| {
                        let (wanted, page) = (folded(w.search.trim()), w.page);
                        let mut none = true;
                        for (i, p) in PAGES.iter().enumerate().filter(|(i, _)| !wanted.is_empty() || *i == page) {
                            let list: Vec<&'static Opt> = p.list.iter().filter(|o| wanted.is_empty() || folded(&format!("{} {}", t!(p.name), words(o))).contains(&wanted)).collect();
                            if list.is_empty() {
                                continue;
                            }
                            none = false;
                            if !wanted.is_empty() {
                                ui.label(RichText::new(t!(p.name)).small().color(look().accent));
                                ui.add_space(4.0);
                            } else if !p.about.is_empty() {
                                ui.add(egui::Label::new(RichText::new(t!(p.about)).color(look().dim)).wrap());
                                ui.add_space(12.0);
                            }
                            for o in list {
                                option(ui, &mut w, o, &files[usize::from(o.runner)], &mut physical, &mut changes);
                                ui.add_space(14.0);
                            }
                            if wanted.is_empty() && i == RUN && self.option_project().is_some() {
                                project = ui.link(t!("Properties of the project…")).on_hover_text(t!("What this project says: it is stored in it, for everybody who uses it")).clicked();
                            }
                            if wanted.is_empty() && i == PAGES.len() - 1 {
                                open_files(ui, &files);
                            }
                        }
                        if none {
                            ui.label(RichText::new(t!("No setting is called that")).color(look().dim));
                        }
                    });
                }));
            });
            let (mut again, asking) = (false, w.asking);
            dialog_ui::foot(ui, |ui| {
                if asking {
                    ui.label(tf!("Reset {} to the default?", plan_ui::count(changed.len(), t!("setting"), t!("settings"))));
                } else {
                    again = ui.add_enabled(!changed.is_empty(), dialog_ui::other(t!("Reset everything…"))).on_hover_text(t!("In Studio and in the runner")).clicked();
                }
            }, |ui| {
                if asking {
                    if ui.add(dialog_ui::danger(t!("Reset"))).clicked() {
                        changes = changed.iter().map(|o| (*o, None)).collect();
                        w.asking = false;
                        w.typing = None;
                    }
                    if ui.add(dialog_ui::other(t!("Cancel"))).clicked() {
                        w.asking = false;
                    }
                } else {
                    close = ui.add(dialog_ui::main(t!("Close¦button"))).clicked();
                }
            });
            w.asking |= again;
        });
        // What was being typed when it is closed counts too, unless it is wrong.
        let left = if close || leave { w.typing.take() } else { None };
        if let Some((key, text)) = left {
            if let Some((o, Ok(v))) = all().find(|o| o.key == key).map(|o| (o, checked(o, &text))) {
                changes.push((o, v));
            }
        }
        self.running.physical = physical;
        self.options = Some(w);
        let last = !changes.is_empty();
        self.change_options(changes);
        let failed = last && self.options.as_ref().is_some_and(|w| w.wrong.is_some());
        if project {
            self.options = None;
            if let Some(p) = self.option_project() {
                self.choose(Chosen::Project(p));
                self.show_side("properties");
            }
        } else if (close || leave) && !failed {
            self.options = None;
        }
    }

    /// The project that is being seen.
    fn option_project(&self) -> Option<usize> {
        match &self.chosen {
            Some(Chosen::Project(p) | Chosen::Item(p, _) | Chosen::Keyword(p, _) | Chosen::Part(p, ..) | Chosen::Extra(p, _) | Chosen::Map(p)) => Some(*p),
            _ => self.test.as_ref().map(|t| t.1),
        }
    }
}

/// One of them: its name, its value and what it does.
fn option(ui: &mut Ui, w: &mut Options, o: &'static Opt, file: &Choices, physical: &mut bool, changes: &mut Vec<Change>) {
    if let How::RealInput = o.how {
        theme::check(ui, physical, t!(o.name));
        note(ui, t!(o.about), 24.0);
        return;
    }
    let given = file.given(o.key);
    let written = file.written(o.key).is_some();
    let now = file.get(o.key).unwrap_or_else(|| o.usual.into());
    let mut new: Option<String> = None;
    ui.horizontal(|ui| {
        if let How::Yes = o.how {
            let mut on = now.eq_ignore_ascii_case("yes");
            if ui.add_enabled(!given, theme::Check::new(&mut on, t!(o.name))).changed() {
                new = Some(if on { "yes" } else { "no" }.into());
            }
        } else {
            ui.label(RichText::new(t!(o.name)).color(look().strong));
        }
        if written && !given {
            ui.painter().circle_filled(ui.cursor().left_center() + vec2(4.0, 0.0), 3.0, look().accent);
            ui.add_space(12.0);
            if theme::tool(ui, icon::UNDO, t!("Back to the default"), "", true) {
                changes.push((o, None));
                w.typing = None;
            }
        }
    });
    ui.add_enabled_ui(!given, |ui| match o.how {
        How::Choice(_) | How::Language => {
            let list = if let How::Choice(list) = o.how { list.to_vec() } else { languages() };
            let said = list.iter().find(|c| c.0.eq_ignore_ascii_case(&now)).map_or_else(|| if o.key == "position" { tf!("Where it was left ({now})"; now = now) } else { now.clone() }, |c| t!(c.1).into());
            egui::ComboBox::from_id_salt(("option", o.key)).selected_text(said).width(330.0).show_ui(ui, |ui| {
                for (value, name) in list {
                    if ui.selectable_label(value.eq_ignore_ascii_case(&now), t!(name)).clicked() {
                        new = Some(value.to_string());
                    }
                }
            });
        }
        How::Number { unit, .. } => {
            ui.horizontal(|ui| {
                typed(ui, w, o, &now, 90.0, "", changes);
                ui.label(RichText::new(t!(unit)).color(look().dim));
            });
        }
        How::Text(hint) => typed(ui, w, o, &now, 420.0, t!(hint), changes),
        How::Folder(hint) | How::Suite(hint) | How::Python(hint) => {
            ui.horizontal(|ui| {
                typed(ui, w, o, &now, 420.0, t!(hint), changes);
                if ui.button(t!("Choose…")).clicked() {
                    let from = Some(PathBuf::from(&now)).filter(|p| p.is_absolute());
                    let near = from.as_deref().and_then(Path::parent);
                    let found = match o.how {
                        How::Folder(_) => crate::files::choose_folder(t!(o.name), from.as_deref()),
                        How::Python(_) => crate::files::choose_python(near),
                        _ => crate::files::choose_suite(near),
                    };
                    if let Some(f) = found {
                        w.typing = None;
                        new = Some(f.display().to_string());
                    }
                }
            });
        }
        How::Formats => {
            let on = formats(&now);
            for (value, name) in FORMATS {
                let mut chosen = on.contains(&value);
                // Something has to be left.
                let only = chosen && on.len() == 1;
                if ui.add_enabled(!only, theme::Check::new(&mut chosen, t!(name))).changed() {
                    let list: Vec<&str> = FORMATS.iter().map(|f| f.0).filter(|f| if *f == value { chosen } else { on.contains(f) }).collect();
                    new = Some(list.join(","));
                }
            }
        }
        How::Yes | How::RealInput => {}
    });
    if let Some(v) = new {
        let same = v == o.usual || matches!(o.how, How::Formats) && formats(&v) == formats(o.usual);
        changes.push((o, Some(v).filter(|_| !same)));
    }
    let indent = if let How::Yes = o.how { 24.0 } else { 0.0 };
    if let Some((_, why)) = w.wrong.as_ref().filter(|x| x.0 == o.key) {
        ui.add(egui::Label::new(RichText::new(why).small().color(look().bad)).wrap());
    }
    if given {
        note(ui, &tf!("Fixed when Studio was opened, with --{}={now}", o.key; now = now), indent);
    }
    note(ui, t!(o.about), indent);
    if let How::Python(_) = o.how {
        let ctx = ui.ctx().clone();
        match openguitest_studio::engines::python(&w.runner, &now, move || ctx.request_repaint()) {
            None => note(ui, t!("Looking for Python…"), indent),
            Some(Ok(found)) => note(ui, &tf!("It is used now: {found}"; found = found), indent),
            Some(Err(why)) => drop(ui.add(egui::Label::new(RichText::new(why).small().color(look().bad)).wrap())),
        }
    }
}

fn note(ui: &mut Ui, text: &str, indent: f32) {
    if text.is_empty() {
        return;
    }
    ui.scope(|ui| {
        // As high as its text, and not as a button.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.add(egui::Label::new(RichText::new(text).small().color(look().dim)).wrap());
        });
    });
}

/// A box that is written when it is left.
fn typed(ui: &mut Ui, w: &mut Options, o: &'static Opt, now: &str, width: f32, hint: &str, changes: &mut Vec<Change>) {
    let mut text = w.typing.as_ref().filter(|t| t.0 == o.key).map_or_else(|| now.to_string(), |t| t.1.clone());
    let r = ui.add(TextEdit::singleline(&mut text).id(egui::Id::unique(("option", o.key))).hint_text(hint).margin(Margin::symmetric(8, 6)).desired_width(width));
    if r.changed() {
        w.typing = Some((o.key, text));
    }
    if !r.lost_focus() {
        return;
    }
    if let Some((_, text)) = w.typing.take_if(|t| t.0 == o.key) {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        match checked(o, &text) {
            Ok(v) => changes.push((o, v)),
            Err(e) => w.wrong = Some((o.key, e)),
        }
    }
}

/// The files themselves, for who prefers them.
fn open_files(ui: &mut Ui, files: &[Choices; 2]) {
    ui.label(RichText::new(t!("The files")).color(look().strong));
    ui.horizontal(|ui| {
        for (f, name) in files.iter().zip([t!("Open OpenGUITestStudio.ini"), t!("Open runner.ini")]) {
            // While nothing has been changed there is only the example: it is copied, to write in it.
            let file = f.file().filter(|f| f.is_file() || ini::example(f).is_file());
            if ui.add_enabled(file.is_some(), dialog_ui::other(name)).clicked() && let Some(f) = file {
                if !f.is_file() {
                    let _ = ini::write(f, &ini::begun(f));
                }
                run_ui::open_outside(f);
            }
        }
    });
    note(ui, t!("They explain each setting. What is changed here is written in them, without touching the rest."), 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_of_the_files_is_in_the_window() {
        for (runner, text) in [(false, include_str!("../OpenGUITestStudio.ini")), (true, include_str!("../../runner/runner.ini"))] {
            for key in text.lines().filter_map(|l| l.strip_prefix(';')?.split_once('=').map(|k| k.0)).filter(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '_')) {
                // The real mouse is not left on.
                assert!(key == "input" || all().any(|o| o.runner == runner && o.key == key), "{key}");
            }
            for o in all().filter(|o| o.runner == runner && !matches!(o.how, How::RealInput)) {
                let line = text.lines().find(|l| l.starts_with(&format!(";{}=", o.key))).unwrap_or_else(|| panic!("{} is not explained", o.key));
                // The examples of a path or of a list are not what is usual.
                assert!(o.usual.is_empty() || line == format!(";{}={}", o.key, o.usual), "{line}");
            }
        }
    }

    #[test]
    fn what_is_typed_is_looked_at() {
        let o = |key: &str| all().find(|o| o.key == key).unwrap();
        assert_eq!(checked(o("wait"), " 2,5 "), Ok(Some("2.5".into())));
        assert_eq!((checked(o("wait"), "10"), checked(o("wait"), "")), (Ok(None), Ok(None)));
        assert!(checked(o("max_test"), "2.5").is_err() && checked(o("patience"), "0").is_err() && checked(o("zoom"), "x").is_err());
        assert!(checked(o("files"), "here").is_err() && checked(o("suites"), r"%Work%\x").is_ok());
    }
}
