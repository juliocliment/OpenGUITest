# Reference: studio

`OpenGUITestStudio.exe`: the editor. The files that begin with `ui` are the window; the others do not need it.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## agents/app.rs

The applications that a suite tests: their controls, how the map calls them, and how they are seen. The runner looks inside, as for the inspector of Studio.

- `const TOOLS: &[Tool]`
- `fn release()`: Lets go of the program: a run needs it, or the inspector of the window.
- `fn stored(desk: &Desk, given: &Given, inside: bool) -> P<crate::objects::Kept>`: A control of the open application, as it would be kept in `Objects`: with all that it has, and the usual ones chosen.
- `fn rows(desk: &Desk, p: usize, given: &Given) -> P<(Shown, Option<String>)>`: What a grid or a list has, and its alias in a project, to make a table of it.

## agents/edits.rs

Changing a suite: its tests, scripts, tables, plans and the rest. Nothing reaches the disk until it is saved, and all that a tool does is undone at once.

- `const TOOLS: &[Tool]`
- `fn one_project(session: &Session, given: &Given) -> P<usize>`: The project that is given, or the only one.

## agents/mod.rs

What an agent of AI can ask Studio for. It comes through a pipe of Windows (`pipe`), from `OpenGUITestMcp.exe`, that only takes it from one side to the other.

The tools do not know the window: they ask it, through `Host`, for what is open and to do things. So they work with the same suite that the person has in front, also
with what is not saved, and what they do is seen.

## agents/pipe.rs

Where the agents come: a pipe of Windows, only for this user of this computer. A web page cannot reach it, as it could a port. Each line that comes is a question, and
has its answer in another one.

- `fn name() -> String`: The one of Studio. `OpenGUITestMcp.exe` looks for it by the same name.
- `struct Claim`: A name that is of this program, and of no other one while it lives.
- `fn claim(name: &str) -> Option<Claim>`: Takes a name, when no other program has it.

**`Claim`**

- `fn serve(self, answer: impl Fn(&str) -> String + Clone + Send + 'static)`: Attends whoever comes, each one in its thread, while the program lives.

**In the file**

- `fn serve(name: String, answer: impl Fn(&str) -> String + Clone + Send + 'static)`: The same with a name that another program may have now: it is taken when that one is closed.
- `fn tell(name: &str, line: &str, patience: Duration) -> Option<String>`: Says something to the program that has a name, and gives its answer. Nothing when there is none, or it does not answer.
- `fn window() -> String`: The window of this program: each copy of it, in its folder, has its own.

## agents/runs.rs

Running the tests, following a run and finding out what failed in it. The runner does it, in the same way as for Studio: the runs of both are seen in both.

- `const TOOLS: &[Tool]`

## agents/suites.rs

What Studio has open, and what a suite has: its projects, its tests, its scripts and its problems, as they are now, saved or not.

- `const TOOLS: &[Tool]`
- `fn projects(session: &Session) -> &[Project]`
- `fn chosen(session: &Session, given: &Given) -> Result<Option<usize>, String>`: The position of the project that is given, if any.
- `fn entries(project: &Project) -> Vec<(String, &TestItem, bool)>`: The entries of a plan, without its groups: their names, with those of their groups, and whether they run.
- `fn listed<'a>(session: &'a Session, project: Option<usize>, kind: ListKind, name: &str, what: &str) -> Result<(usize, &'a Listed), String>`: One thing of the lists of the projects by its name, and the project where it is. The same file in several projects is one.
- `fn at(path: &[usize]) -> String`
- `fn step_path(text: &str) -> Result<Vec<usize>, String>`: `4/1`, as it is written.
- `fn sentence(step: &Step) -> String`
- `fn told_step(session: &Session, project: &str, test: &str, path: &[usize]) -> Option<String>`: A step of a test by the name of the test, as the errors say it.
- `fn told_line(session: &Session, project: &str, key: &str, line: usize) -> Option<String>`: A line of a script by the key of the script, as the errors say it.
- `fn tell_step(s: &Step, path: &[usize], details: bool, out: &mut Vec<String>)`
- `fn tell_declared(title: &str, list: &[Declared], out: &mut Vec<String>)`
- `fn tell_plan(p: &Project, out: &mut Vec<String>)`: The entries of a plan, with what they run.
- `fn routines(file: &Path, code: &str) -> Vec<script::Place>`: The routines of a script, whatever its language is.
- `fn tell_object(kept: &crate::objects::Kept, all: bool) -> Vec<String>`: A stored control and what it has inside, each one with the place that leads to it: `1.0` is the first one inside of the second.
- `fn tell_table(t: &crate::table::Table) -> Vec<String>`
- `fn tell_app(e: &Entry) -> String`: A program of TestedApps, and how it is opened.
- `fn spot(s: &Spot) -> String`: Where something is inside of its file.

## agents/tools.rs

The tools that an agent has: how each one is told, what it needs and how what it says is cut. What they do is in a file for each part.

A new one is a `Tool` in the list of its part, and a new part, one more in `all`.

- `const INSTRUCTIONS: &str`: What an agent has to know before it begins.
- `enum Content`
- `type Answer = Result<Vec<Content>, String>`: What a tool says, or why it could not do it.
- `fn text(t: impl Into<String>) -> Answer`
- `type Parameter = (&'static str, &'static str, &'static str)`: Something that a tool takes: its name, its kind for JSON Schema and what it is. A kind that ends in `[]` is a list, `rows` is a list of lists of texts, and `any` takes anything.
- `struct Tool`
- `const PROJECT: Parameter`
- `const SKIP: Parameter`
- `struct Given<'a>(&'a Map<String, Value>)`: What an agent gives to a tool.

**`Given<'_>`**

- `fn text(&self, name: &str) -> Option<&str>`
- `fn value(&self, name: &str) -> &Value`: As it comes; nothing when it is not given.
- `fn raw(&self, name: &str) -> &str`: With its spaces.
- `fn needed(&self, name: &str) -> Result<&str, String>`
- `fn number(&self, name: &str) -> Option<u64>`
- `fn is(&self, name: &str) -> bool`
- `fn list(&self, name: &str) -> Vec<&str>`
- `fn skip(&self) -> usize`

**In the file**

- `fn page(lines: &[String], skip: usize) -> String`: The lines of an answer, up to what an agent can read at once.
- `fn list() -> Vec<Value>`: The tools, as the protocol tells them. All of them, also those that are not allowed: they say how to allow them.
- `fn call(host: &dyn Host, name: &str, given: &Value) -> Answer`
- `struct Desk<'a>`: Studio, as a tool finds it.

**`Desk<'_>`**

- `fn has_suite(&self) -> Result<(), String>`: There is a suite, or it is said how to open one.
- `fn near(&self, file: &Path) -> Result<(), String>`: Whether a file is with the suite, or in one of the folders of the settings: the others are not for the agents.
- `fn reaches(&self, file: &Path, run: bool) -> Result<(), String>`: Whether a suite can be opened or, with `run`, run: it has been opened in Studio, or is in one of the folders of the settings.

## engines.rs

What is not right in the scripts that are not of DelphiScript. Only the engines of their languages know, and it is the runner that has them.

- `fn problems(folder: &Path, language: Language, text: &str) -> Vec<Problem>`: The runner of a folder is asked, unless it is already known. Without it nothing is said.
- `fn follow(folder: &Path, language: Language, text: &str, wake: impl FnOnce() + Send + 'static) -> Option<Vec<Problem>>`: The same without waiting: nothing until it is known, and then `wake` is called.
- `fn python(folder: &Path, file: &str, wake: impl FnOnce() + Send + 'static) -> Option<Result<String, String>>`: Which Python runs the scripts, with its version, or why there is none: that of a file or, when it is empty, the one that the runner finds. Nothing until it is known.

## export.rs

A run that has ended, in another format: `runner export` writes it, with what the run left or with its messages, that are given to it.

- `const KINDS: [(&str, &str, &str); 7]`: Its ending, how it is called and what it is for.
- `fn can(run: &Path, kind: &str) -> bool`: Whether a run can be taken to that format. Only the one of TestComplete needs what the run left.
- `fn name(past: &Past, kind: &str) -> String`: `Suite 2026-12-29 13.05.10.html`
- `fn export(folder: &Path, past: &Past, file: &Path) -> Result<(), String>`: Blocks until it is written.

## files.rs

The window of Windows to choose a file.

- `fn choose_suite(folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_program(folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_python(folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_picture(title: &str, folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_any(title: &str, folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_workbook(title: &str, folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_pdf(title: &str, folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_log(folder: Option<&Path>) -> Option<PathBuf>`
- `fn choose_folder(title: &str, folder: Option<&Path>) -> Option<PathBuf>`: Asks for a folder, beginning in one.
- `fn choose_existing(title: &str, kinds: &[(&str, &str)], folder: Option<&Path>) -> Vec<PathBuf>`: Several files of some kinds: how each kind is called, and its extension. The first one offers all of them.
- `fn choose_new(title: &str, kind: (&str, &str), name: &str, folder: Option<&Path>) -> Option<PathBuf>`: Where to write a file of a kind: how it is called and its ending, that is put when it is not typed. Windows asks before going over another one.

## frame.rs

A red frame over the screen that points at a control, and what puts the windows of a program in front without giving them the focus.

- `type Area = [i32; 4]`: Left, top, width and height, in pixels of the screen.
- `struct Frame(Sender<Order>)`: It lets clicks through and never takes the focus. It goes away with this.

**`Frame`**

- `fn show(&self, area: Area)`: Until something else is said.
- `fn flash(&self, area: Area, back: bool)`: For a moment. At the end, with `back`, the windows of this program are in front again, unless the user has gone to another one.
- `fn hide(&self)`

**In the file**

- `fn process_at(x: i32, y: i32) -> Option<u32>`: The process whose window is at a point of the screen, in its real pixels.
- `fn raise(process: u32)`: Puts the windows of a process in front of the others, in the order that they had, without giving them the focus.
- `fn activate(process: u32)`: Gives the focus to the window of a process that is in front of the others of the same one, and can be used: a question, if there is one.
- `fn come_back()`: The windows of this program in front again, if it is still the one that is being used.
- `fn mark(process: u32) -> u64`: A number that changes when a window or a control of a process comes, goes, is shown or is hidden. Only Windows is asked, and not the program: it is not slowed down. What has no window of its own, like a label, does not count.

## graphics.rs

What draws the window. OpenGL is not everywhere: in some virtual machines and remote sessions there is only DirectX, that Windows can do
without a graphics card.

- `fn run(graphics: &str, mut options: NativeOptions, start: impl FnOnce(&CreationContext) -> Studio + 'static) -> Result<(), String>`: Opens the window, and returns when it is closed.
- `fn say(text: &str)`: There is no window to say it in.

## guide.rs

The guides, that go inside the program: few computers have something for the `.md` files. Here they are cut into what the window shows.

- `const CHANGES: usize`: The one with what is new in each version.
- `enum To`: Where a link goes.
- `struct Span`: Some text with the same look.
- `enum Block`
- `struct Guide`
- `fn all() -> &'static [Guide]`: All of them, read once.
- `fn notes(text: &str) -> Vec<Block>`: What the page of a version says of it. What is folded there is below a title, and the address of the changes is left out.
- `fn plain(spans: &[Span]) -> String`: The text without its looks.

## health.rs

Everything that would not work in a suite, before running it: names that do not exist, files that cannot be read, entries
with nothing to run.

- `enum Level`
- `struct Trouble`
- `struct Sick`: What is wrong in a file.
- `fn unmapped(map: &Map, language: Option<Language>, code: &str) -> Vec<(Level, String)>`: Names of the map that a code uses and that are not there: `Aliases.APP.Form`. Only the program and its windows: what comes after may be a member of the object.
- `fn of_step(project: &Project, catalog: Option<&Catalog>, test: &KeywordTest, path: &[usize]) -> Vec<(Level, String)>`: What a step needs and its project does not have. What only fails when a condition is met is a warning, and says so. `catalog` is that of the project, when it has been read.

**`Session`**

- `fn idle_files(&self) -> HashSet<(usize, PathBuf)>`: The tests, the scripts and the tables of each project that nobody uses in it: they are not in its plan, though disabled, and no other of its tests or scripts names them. By the place of the project and the file.
- `fn troubles(&self) -> Vec<Sick>`: Looks at all the projects of the suite as they are now, saved or not. What is the same in several projects is said once.

## icons.rs

Icons of the programs, as Windows shows them. Only what a file has inside is read: nothing is opened nor asked to the
Explorer. What goes wrong is only that there is no icon.

- `struct Icon`: A square picture, with its colours as red, green, blue and alpha.
- `fn of_program(program: &Path) -> Option<Icon>`: The icon of a program that is in this computer. A `.bat` has the one that Windows gives to all of them.

## inspect.rs

Looking at the controls of an open the program, through `runner inspect`: one JSON object per line in
each direction. Questions are numbered and nobody waits for the answers here.

- `struct Control`

**`Control`**

- `fn in_map(&self) -> (&str, &str)`: Class and name for the map.

**In the file**

- `enum MemberKind`
- `struct Member`

**`Member`**

- `fn is_added_value(&self) -> bool`: Whether it is a value that TestComplete adds, and that is asked for apart. **Asking for one of its actions does it**: `Click` clicks and `Close` closes. So only what is known to be a value.
- `fn signature(&self) -> String`: `Cells[ACol: Integer, ARow: Integer]: string`

**In the file**

- `fn controls(v: &Value) -> Vec<Control>`
- `fn picture(v: &Value) -> Option<Vec<u8>>`: The bytes of a picture, that come as two digits for each one.
- `fn rows(v: &Value) -> Shown`: What a grid has, or a list, of one column.
- `fn put_level(tree: &mut Vec<Control>, object: Option<u64>, mut read: Vec<Control>) -> bool`: Puts in its place what has been read inside a control, or the windows. What was known deeper stays.
- `fn keep_hidden(old: Vec<Control>, read: &mut Vec<Control>)`: What is seen has been read again: the hidden controls that were known stay in their place, until they are read again too.
- `fn members(v: &Value) -> Vec<Member>`
- `struct Inspector`

**`Inspector`**

- `fn attach(runner: &Path, pid: u32, wake: impl Fn() + Send + 'static) -> Result<Inspector, String>`: With the the runner of a folder, on an open the program.
- `fn start(order: Order, wake: impl Fn() + Send + 'static) -> Result<Inspector, String>`: `wake` is called when there is something to read.
- `fn ask(&mut self, mut question: Value) -> u64`: Asks something and gives the number that the answer will have.
- `fn tree(&mut self) -> u64`: Everything that is seen.
- `fn level(&mut self, object: Option<u64>) -> u64`: What is directly inside a control, also what is hidden, or the windows. The program keeps thousands of hidden controls: all of them at once take more than a minute.
- `fn whole(&mut self, object: u64) -> u64`: Everything inside a control, also what is hidden: only for one window, as a big one takes seconds.
- `fn members(&mut self, object: u64) -> u64`
- `fn value(&mut self, object: u64, member: &Member) -> Option<u64>`: Value of something that TestComplete adds. See `Member::is_added_value`.
- `fn at(&mut self, x: i32, y: i32) -> u64`: What is at a point of the screen, in its real pixels: the control, its area and those that contain it.
- `fn rows(&mut self, object: u64) -> u64`: What a grid or a list has, as a table is compared with it.
- `fn store(&mut self, object: u64, inside: bool) -> u64`: The file of `Objects` that would keep a control, with all its properties.
- `fn picture(&mut self, object: u64) -> u64`: How a control is seen now.
- `fn place(&mut self, object: u64) -> u64`: Where a control is, in real pixels of the screen.
- `fn next(&self) -> Option<(Option<u64>, Result<Value, String>)>`: Next answer: its number and what it says. An error without number means that it has ended.

**In the file**

- `fn place_of(number: u64) -> usize`: Place, in the list of programs, of the one that an object or an answer is of.
- `struct Links(Vec<Link>)`: The programs that are being looked at, each one with its runner. An object is asked to its own.

**`Links`**

- `fn add(&mut self, name: &str, process: u32, inspector: Inspector, outside: bool) -> usize`: Its place.
- `fn process_at(&self, place: usize) -> Option<u32>`: The number of its process, when it is known.
- `fn leave(&mut self, place: usize)`: Lets go of one of them. The others keep their places.
- `fn programs(&self) -> Vec<(usize, &str)>`: Those that are still there: their place and their name.
- `fn processes(&self) -> Vec<u32>`
- `fn is_outside(&self, object: u64) -> bool`: Whether an object is of a program of which only the outside is seen.
- `fn program(&self, object: u64) -> Option<&str>`: Name of the program of an object.
- `fn tree(&mut self) -> Vec<u64>`: Everything that is seen, one question for each program.
- `fn record(&mut self, on: bool, check: bool) -> Vec<u64>`: Whether what is done with them is taken note of.
- `fn recorded(&mut self) -> Vec<u64>`: The steps that have been done since the last time.
- `fn windows(&mut self) -> Vec<u64>`: The windows, also the hidden ones, in the same way.
- `fn level(&mut self, object: u64) -> u64`
- `fn whole(&mut self, object: u64) -> u64`
- `fn members(&mut self, object: u64) -> u64`
- `fn value(&mut self, object: u64, member: &Member) -> Option<u64>`
- `fn get(&mut self, object: u64, member: &str) -> u64`: A member of an object as it comes. The runner only reads.
- `fn rows(&mut self, object: u64) -> u64`
- `fn store(&mut self, object: u64, inside: bool) -> u64`
- `fn picture(&mut self, object: u64) -> u64`
- `fn place(&mut self, object: u64) -> u64`
- `fn at(&mut self, x: i32, y: i32, process: Option<u32>) -> Option<u64>`: What is at a point of the screen, asked to the program whose process is there. Nothing when it is of no one of them.
- `fn next(&mut self) -> Option<(usize, Option<u64>, Result<Value, String>)>`: Next answer: the place of the program, its number and what it says. Without a number, the program has gone.

**In the file**

- `fn of_program(tree: &mut Vec<Control>, place: usize, change: impl FnOnce(Vec<Control>) -> Vec<Control>)`: Puts what has been read of a program in place of what there was of it, and leaves the others.

## install.rs

Changes this program for a later version: its zip is taken from the page of the project, compared with the hash that GitHub gives of it, left next to the
program and, when it is going to be opened again, put in its place. If something cannot be changed, everything goes back to how it was.
When it was installed, what is taken is the installer of that version, so that Windows also knows which one there is.

- `const PROGRAM: &str`: The program that has to be in a version, and is opened again.
- `struct Progress`: How much has come, and how much there is.
- `fn prepare(folder: &Path, version: &str, progress: &Progress) -> Result<(), String>`: Takes a version and leaves it ready. It waits for the network: never in the thread of the window.
- `fn install(folder: &Path) -> Result<(), String>`: Puts in its place what `prepare` has left. What is open cannot be written, but it can be moved: it goes on until it is closed.
- `fn clean(folder: &Path)`: Takes away what another version left: what was open could not be deleted then. Only what has the mark of `install`.

## lib.rs

The part of the editor that does not need a window. How the files are is in `openguitest_formats`.

## log.rs

The log of a run that has ended, and those of before.

- `struct Past`: A run, by what its results say at the beginning.
- `type Results = HashMap<(String, String), (u8, SystemTime)>`: How each keyword test went the last time that it ran, by its project and its name, in lower case: the worst that it had, and when it began. Only the last runs are looked at, and the last one goes first.
- `fn last_results(past: &[Past]) -> Results`
- `const RESULTS: &str`: File with the results of a run, in its folder.

**`Past`**

- `fn read(folder: &Path) -> Option<Past>`: Reads only the first lines: there may be many runs, and some logs are long. Those of before did not say there their projects.
- `fn when(&self) -> String`: `24/12/2026 23:01:15`, in the time of here: when it began or, without knowing it, when it ended.
- `fn finished(&self) -> String`
- `fn of_project(&self) -> Option<&str>`: The project that was run. Nothing for a suite, or several.
- `fn short(&self) -> String`: `24/12 23:01`

**In the file**

- `fn tests(folder: &Path) -> Result<Vec<TestResult>, String>`: The tests of a run, whoever made it. Of those of the runner more is known: the step of each error, and what a table had.
- `fn all_runs(results: &Path, suite: &Path, projects: &[&Path]) -> Vec<Past>`: Runs of a suite and of its projects: those whose results are in a folder and those that each one has next to it, the last one first.
- `fn delete(folders: &[PathBuf]) -> Result<usize, String>`: Sends some runs to the Recycle Bin, and takes them out of the lists that TestComplete shows. Only folders with the results of a run. How many went.
- `fn runs(results: &Path, suite: &str) -> Vec<Past>`: Runs of a suite whose results are in a folder, the last one first.
- `struct Again`: A test that failed and was run again at the end.
- `fn again(folder: &Path, tests: &[TestResult]) -> Vec<Option<Again>>`: How each test of a run went when it was repeated. Each repetition has its folder; the tests that open the program go before.
- `fn local(days: f64) -> SystemTime`: A date of TestComplete: days since the 30th of December of 1899, in the time of here.
- `fn date(at: SystemTime) -> String`: `25/12/2026 17:08:46`, in the time of here.
- `const KINDS: [&str; 5]`: Kinds of message that can be hidden. The folders are seen when something in them is.
- `struct Filter`: What is seen of the log of a test.

**`Filter`**

- `fn is_whole(&self) -> bool`

**In the file**

- `struct Outline`: How the lines of a log are one inside another.

**`Outline`**

- `fn new(log: &[Line]) -> Outline`
- `fn quiet(&self, log: &[Line]) -> HashSet<usize>`: Folders where nothing went wrong: they begin closed.
- `fn above(&self, line: usize) -> Vec<usize>`: Folders that a line is in, the nearest first.
- `fn shown(&self, log: &[Line], filter: &Filter, looking: Option<&dyn Fn(&Line) -> bool>, closed: &HashSet<usize>) -> Vec<usize>`: Lines to be shown. Looking for something, or without some kinds, everything that is left is seen, whatever is closed.

## main.rs

## opened.rs

A program that is opened to talk with it by its input and its output: the runner. A part of this same program can take its place, that hears and says the same: with it,
what is around the runner is tested without opening anything.

- `struct Talk`: What the one that takes the place of a program has: what it was asked for, its input and its two outputs.

**`Talk`**

- `fn is_over(&self) -> bool`: Somebody has ended it, and nobody hears it any more.

**In the file**

- `type Player = Arc<dyn Fn(Talk) -> i32 + Send + Sync>`: Gives the code with which it ends.
- `fn play(folder: &Path, player: impl Fn(Talk) -> i32 + Send + Sync + 'static)`: Something of this program does as the runner of a folder, for the tests.
- `fn player(folder: &Path) -> Option<Player>`
- `struct Order`: What is going to be opened, and with what.

**`Order`**

- `fn new(program: impl Into<PathBuf>) -> Order`
- `fn played(player: Player) -> Order`
- `fn arg(mut self, a: impl AsRef<OsStr>) -> Order`
- `fn args<T: AsRef<OsStr>>(mut self, all: impl IntoIterator<Item = T>) -> Order`
- `fn open(self) -> io::Result<Opened>`: Without a window, and with its input and its outputs for whoever opens it.
- `fn ask(self, text: &str) -> io::Result<Said>`: Opens it with something in its input, and waits until it ends.

**In the file**

- `struct Said`: What it has said at the end.

**`Said`**

- `fn is_right(&self) -> bool`

**In the file**

- `struct Opened`

**`Opened`**

- `fn code(&mut self) -> Option<i32>`: The code with which it has ended, when it has.
- `fn end(&mut self)`
- `fn finish(mut self, text: &str) -> io::Result<Said>`: Gives it a text and waits until it ends. One that does not want it may have ended before: what it has said is what matters.

## plain.rs

Paints the window when there is no graphics card and Windows does its work with the processor. What the library uses reads each point of a texture
smoothed, also where there is only a colour, and there that is nearly all the time that a frame takes: 100 ms for a window of 2850 × 1575. The
letters are already in the points of the screen: they are read as they are, and what has only a colour is not read at all. Only the pictures are
smoothed, and the letters that are slanted or turned.

- `fn paint_with(ctx: &Context, format: wgpu::TextureFormat)`: Makes the window be painted in this way from now on.

## processes.rs

What Windows knows of the programs that are open. Nothing is asked to them, so it does not matter whether they answer.

- `const MOST_OBJECTS: u32`: How many of each kind a process may have in Windows.
- `struct Process`: A process, as it was at a moment. What Windows does not let see is missing.
- `fn can_be_known(program: &Path) -> bool`: Whether it can be known if a program is open: a `.bat` is run by another one.
- `fn can_be_read(p: &Process) -> bool`: Whether the runner can look inside a program that is open: one of Delphi, of 32 bits. It is known without touching it.
- `fn pretend(id: u32, file: &Path, command: &str)`: A process that nobody has opened, with the file of its program and how it was opened.
- `fn pretended(name: &str) -> Vec<Process>`: Those of a program that nobody has opened.
- `fn of(programs: &[PathBuf], before: &[Vec<Process>]) -> Vec<Vec<Process>>`: The processes of each program, that are looked for by their name in the session of the user. `before` is the last answer.
- `struct Listed`: One of a list of all that are open: only what is seen at once.
- `fn list() -> Vec<Listed>`: All those of the session of the user, by their name, those with a window first.
- `fn by_id(id: u32) -> Option<Process>`: One that is open, by its number.
- `fn parameters(command: &str) -> &str`: What goes behind the program in the order with which it was opened.
- `fn stop(id: u32, started: Option<SystemTime>) -> Result<(), String>`: Ends a process at once, without letting it save anything, and waits until it has gone. Not another one that has its number now.
- `fn close(id: u32)`: Asks the windows of a process to close, as with their cross: the program may ask before, or say no.
- `fn show(id: u32)`: Puts the windows of a process in front, and gives it the focus.
- `fn with_windows() -> std::collections::HashSet<u32>`: The processes with some window that is seen, also without a title.

## runner.rs

Running tests with the runner and following them through its local API.

Only one run fits in the computer, whoever started it.

- `const PORT: u16`
- `enum Scope`: What to run of a suite.

**`Scope`**

- `fn of_tests(&self) -> bool`: Whole tests, and not something else.

**In the file**

- `fn options(suite: &Suite, scope: &Scope) -> Result<Vec<String>, String>`: Options of the runner for a part of a suite.
- `enum Here`: A place of the stack of a run that is stopped.
- `struct Shown`: A value of a run that is stopped.
- `struct Halt`: A run that is stopped between two steps.
- `struct Status`: A run in progress, as the runner tells it.
- `fn pretend(port: u16, status: Arc<Mutex<String>>)`: From now on, this is the status that there is in a port.
- `fn status(port: u16) -> Option<Status>`: What is running now, whoever started it.
- `fn told(port: u16, path: &str) -> Option<Value>`: What a run says at a path of its API, such as `/log?after=12`, whole. Nothing when there is none, or it is another program.
- `fn picture_file(port: u16) -> Option<Vec<u8>>`: The picture of the program that is being tested, as a file.
- `fn check(settings: &Settings, suite: &Path) -> Result<String, String>`: What the runner says of a suite without running it. It waits for it.
- `fn do_code(settings: &Settings, project: &Path, process: u32, code: &[String]) -> Result<String, String>`: Does some code of DelphiScript, one after another, in a program that is open, with the name mapping of a project. What the runner says of each one.
- `type Picture = (usize, usize, Vec<u8>)`: Width, height and RGBA pixels.
- `fn picture(port: u16) -> Option<Picture>`: How the program looks now.
- `fn decode(png: &[u8]) -> Option<Picture>`
- `enum End`
- `struct Run`: A run started from here.
- `const PROGRAM: &str`: The runner, in its folder.
- `fn program(folder: &Path) -> Result<Order, String>`: The runner of a folder, or a script, `runner.ps1`, that does the same.

**`Run`**

- `fn start(settings: &Settings, suite: &Path, options: &[String], results: &Path, port: u16, calm: u32, first: &[String]) -> Result<Run, String>`: Starts a run. The runner gives up, without touching anything, when there is another one. `calm` is how many seconds it has to be free, and `first`, its first orders: it does not begin without them.
- `fn tell(&mut self, order: &str)`: Gives it an order. When it has already ended, nothing happens.
- `fn output(&self) -> Vec<String>`
- `fn port(&self) -> Option<u16>`: Where its status is, when it is not in the usual port.
- `fn begun(&self) -> bool`: Whether the launcher has found the way clear and begun.
- `fn poll(&mut self) -> Option<&End>`: Looks whether it has ended.
- `fn stop(&mut self)`: Stops the run: the runner ends it where it is and writes its results, as with the button of its window. The second time, when it does not answer or if it had not begun, it is closed.
- `fn stopping(&self) -> bool`: Whether it is ending, and has not done it yet.

**In the file**

- `fn open_program(settings: &Settings, project: &Path, name: &str) -> Result<std::sync::mpsc::Receiver<Result<String, String>>, String>`: Asks the runner to open a program of a project. The answer is what it says at the end: it comes later, and is an error when it has not been opened.
- `fn processes_of(name: &str) -> Vec<u32>`: Numbers of the processes of a program, with its extension or without it. Several programs may be called alike, as all those that are opened with `java.exe`: when only some of them have windows that are seen, those are the ones.

## search.rs

Looking for a text in everything that a suite has: steps, scripts, tables, scenarios, what runs and programs.

- `struct Query`

**`Query`**

- `fn find(&self, text: &str) -> Option<Range<usize>>`: First place of a text where it is, in bytes.
- `fn all(&self, text: &str) -> Vec<Range<usize>>`: All the places, one after another.
- `fn replaced(&self, text: &str, with: &str) -> String`: The text with something else in all of them.

**In the file**

- `enum Spot`: Where something has been found, inside its file.
- `struct Hit`
- `enum Of`: What a group of results is of.
- `struct Group`
- `struct Results`
- `fn names(s: &Step) -> Vec<String>`: Texts of a step that are not values of its own.
- `fn hit(spot: Spot, text: &str, found: Range<usize>) -> Hit`: One line around what was found.

**`Session`**

- `fn search(&self, q: &Query) -> Results`: Looks in the projects of the suite, as they are now, saved or not. A file of several projects is said once.

## session.rs

What is open and what has been changed: everything the window does, without the window.

- `enum Place`: Where a value is, so that it can be found again after the file changes.
- `struct Session`
- `type Defaults = HashMap<PathBuf, HashMap<String, String>>`: The defaults of the parameters of each test, by its file and their names in lower case.
- `fn recycle(files: &[PathBuf]) -> Result<(), String>`: Sends some files, or folders, to the Recycle Bin of Windows. It asks before deleting what the Recycle Bin does not take, such as that of a network.
- `struct Use`: A test or a script that uses something.
- `struct Added`: What has been added to a project with a test.
- `enum Problem`: Why something was not saved.
- `fn some_of(names: &[String]) -> String`: The first names of a list, and how many more there are.
- `fn new_id() -> String`
- `fn read_before(path: &Path)`: Begins to read a suite that is going to be opened at once: meanwhile, the window is made.

**`Session`**

- `fn new(settings: Settings) -> Session`
- `fn copy(&self) -> Session`: As it is now, to look at it from another thread.
- `fn open_suite(&mut self, path: &Path) -> Result<(), String>`: Opens a suite and forgets everything else, saved or not.
- `fn read_only(&self, path: &Path) -> bool`: Whether Windows keeps this file from being changed.
- `fn locked(&self, path: &Path) -> bool`: The same, remembered: for showing it all the time without asking the disk.
- `fn program(&self, p: usize) -> Option<String>`: Name of the program that a project tests: the one of the settings; if they do not say it, one that it opens, or that another project of the suite opens, and that is in its map; and, without any, the one with more controls in the map.
- `fn open_test(&mut self, path: &Path) -> Result<(), String>`
- `fn test(&self, path: &Path) -> Option<&KeywordTest>`
- `fn field(&self, place: &Place) -> Option<&Field>`
- `fn is_secret(&self, place: &Place) -> bool`: The value of a password, that is written as `secrets` does.
- `fn set(&mut self, place: &Place, value: &str) -> Result<(), String>`: Changes a value in memory. Nothing reaches the disk until it is saved.
- `fn as_one<T>(&mut self, change: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String>`: Several changes that are undone together, or none if something fails.
- `fn assign(&mut self, place: &Place, source: Source, value: &str) -> Result<(), String>`: Takes a value from another place: a variable, an expression...
- `fn copy_steps(&self, file: &Path, steps: &Steps) -> Result<String, String>`
- `fn group_steps(&mut self, file: &Path, steps: &Steps, name: &str) -> Result<Vec<usize>, String>`: Puts some steps inside a new group. Returns where it is.
- `fn wrap_steps(&mut self, file: &Path, steps: &Steps, text: &str) -> Result<Vec<usize>, String>`: Puts some steps inside of a new one, as it is when it is created. Returns where it is.
- `fn ungroup_steps(&mut self, file: &Path, path: &[usize]) -> Result<Steps, String>`: Takes a group out, without what it has. Returns where that is now.
- `fn insert_steps(&mut self, file: &Path, parent: &[usize], index: usize, text: &str) -> Result<Steps, String>`: Returns where the new steps are.
- `fn remove_steps(&mut self, file: &Path, steps: &Steps) -> Result<(), String>`
- `fn move_steps(&mut self, file: &Path, steps: &Steps, parent: &[usize], index: usize) -> Result<Steps, String>`
- `fn disable_steps(&mut self, file: &Path, steps: &Steps, disabled: bool) -> Result<(), String>`
- `fn set_wait(&mut self, file: &Path, path: &[usize], ms: &str) -> Result<(), String>`
- `fn set_method(&mut self, file: &Path, path: &[usize], id: &str) -> Result<(), String>`: Another operation for a step on an object, by its identifier in `steps::MENU`.
- `fn replace_step(&mut self, file: &Path, path: &[usize], fresh: &str) -> Result<(), String>`: Another kind of step in the place of one.
- `fn change_step(&mut self, file: &Path, path: &[usize], fresh: &str) -> Result<(), String>`: What a new step does, in the place of one of the same kind: another routine or another test, with what both have in common.
- `fn set_check(&mut self, file: &Path, path: &[usize], check: ObjectCheck) -> Result<(), String>`
- `fn add_comparison(&mut self, file: &Path, path: &[usize]) -> Result<(), String>`
- `fn add_argument(&mut self, file: &Path, path: &[usize], name: &str) -> Result<(), String>`
- `fn remove_argument(&mut self, file: &Path, path: &[usize], name: &str) -> Result<(), String>`
- `fn remove_comparison(&mut self, file: &Path, path: &[usize], index: usize) -> Result<(), String>`
- `fn add_variable(&mut self, file: &Path, name: &str, kind: Type) -> Result<(), String>`
- `fn add_csv(&mut self, file: &Path, csv: &Path) -> Result<String, String>`: A variable that goes through the rows of a CSV file. Its name.
- `fn data_path(&self, own: &Path, data: &Path) -> String`: A file of data as it is written: from the one that has the variable when both are of the same project, so that they can be taken to another place.
- `fn add_data(&mut self, file: &Path, data: &Data) -> Result<String, String>`: A variable with the rows of a file or of a database, called as the file, the sheet or the table. Returns its name.
- `fn set_data(&mut self, file: &Path, index: usize, data: &Data) -> Result<(), String>`: Another place for the rows of one of the variables.
- `fn set_rows(&mut self, file: &Path, index: usize, columns: &[(Option<usize>, String)], rows: &[(Option<usize>, Vec<crate::keyword::Cell>)]) -> Result<(), String>`: Other columns and rows for a variable that has them inside. Each one says which one it was, if it was there.
- `fn set_process_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String>`: Something else for a step on a process: another method, or a property.
- `fn set_image_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String>`: The same for a step on a control that is found by its picture.
- `fn set_ocr_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String>`: The same for a step on a text that is read.
- `fn set_call(&mut self, file: &Path, path: &[usize], object: Option<&str>, member: Option<&str>) -> Result<(), String>`: Another method for a `Call Object Method`, of its object or of another one. Without `member`, the same when that object has it.
- `fn set_found_action(&mut self, file: &Path, path: &[usize], id: Option<&str>) -> Result<(), String>`: Something else for what a step looks for: what the step `id` does, or only whether it is there.
- `fn remove_variable(&mut self, file: &Path, index: usize) -> Result<(), String>`: Only the variables that nobody uses can go.
- `fn add_parameter(&mut self, file: &Path, name: &str, kind: Type) -> Result<(), String>`: Adds a parameter to a test and to the lists of tests of all its projects.
- `fn remove_parameter(&mut self, file: &Path, index: usize) -> Result<(), String>`: Only the parameters that nobody uses or gives can go.
- `fn project_at(&self, file: &Path) -> Option<usize>`: Position of a project of the suite, by its file.
- `fn is_suite(&self, file: &Path) -> bool`
- `fn declared(&self, file: &Path, variable: bool) -> Option<&[Declared]>`: Variables or parameters of a test. A project and a suite have variables too.
- `fn rename_declared(&mut self, file: &Path, variable: bool, index: usize, new: &str) -> Result<usize, String>`: Another name for a variable or a parameter: also in the steps of its test, in what the projects run and in the tests that give it a value. Gives how many files have changed besides its own.
- `fn callers(&self, file: &Path, parameter: &str) -> Vec<PathBuf>`: Tests that give a value to a parameter of another one.
- `fn retype_declared(&mut self, file: &Path, variable: bool, index: usize, kind: Type) -> Result<(), String>`: Another kind, with the same value when it can be.
- `fn move_declared(&mut self, file: &Path, variable: bool, index: usize, up: bool) -> Result<(), String>`: Takes a variable or a parameter one place up or down.
- `fn uses_of(&self, code: &str) -> Vec<(PathBuf, Vec<Vec<usize>>)>`: Steps of all the tests that name an object, or something of it. In the order of the names of the tests.
- `fn changes(&self) -> usize`: How many changes can be undone.
- `fn can_undo(&self) -> bool`
- `fn can_redo(&self) -> bool`
- `fn last_change(&self, undone: bool) -> &[PathBuf]`: Files of the change that would be undone, or done again.
- `fn undo(&mut self) -> Option<PathBuf>`: Returns the file that changed.
- `fn redo(&mut self) -> Option<PathBuf>`
- `fn is_modified(&self, path: &Path) -> bool`
- `fn modified(&self) -> Vec<PathBuf>`
- `fn save_all(&mut self) -> Result<usize, Problem>`: Saves everything changed, or stops at the first problem. Returns how many files were written.
- `fn save(&mut self, path: &Path, overwrite: bool) -> Result<(), Problem>`
- `fn open_script(&mut self, path: &Path) -> Result<(), String>`
- `fn script(&self, path: &Path) -> Option<String>`: Text of a script, with `\n` as its line breaks.
- `fn ends_of_lines(&self, path: &Path) -> &'static str`: How the lines of a script end in its file: in the box they are all the same.
- `fn set_script(&mut self, path: &Path, text: &str) -> Result<(), String>`: Changes a script. Only the stretch that differs is touched.
- `fn test_now(&self, path: &Path) -> Option<KeywordTest>`: Text of any script, as it is now here or in the disk. A test as it is now: the one being changed, or that of the disk.
- `fn table_now(&self, path: &Path) -> Option<Table>`
- `fn script_text(&self, path: &Path) -> Option<String>`
- `fn units(&self, project: usize) -> HashMap<String, crate::syntax::Unit>`: The other scripts of a project, read, by their names in lower case.
- `fn uses_of_routine(&self, unit: &str, routine: &str) -> Vec<Use>`: Who calls a routine: steps of the tests, and lines of the scripts of the suite.
- `fn open_table(&mut self, path: &Path) -> Result<(), String>`
- `fn table(&self, path: &Path) -> Option<&Table>`
- `fn edit_table(&mut self, path: &Path, change: impl FnOnce(&Doc, &Table) -> Result<Vec<Edit>, String>) -> Result<(), String>`: Changes a table with one of the functions of `table`.
- `fn uses_of_table(&self, name: &str) -> Vec<Use>`: Steps that compare with a table.
- `fn programs(&self, file: &Path) -> Option<&[suite::Entry]>`: Programs of a `.tcTAs`.
- `fn add_program_to(&mut self, p: usize, program: &Path) -> Result<PathBuf, String>`: Adds a program to a project, that gets its list of programs when it has none. Returns the list.
- `fn add_map(&mut self, p: usize, file: &Path) -> Result<(), String>`: The same, with one that is already in the disk.
- `fn remove_whole(&mut self, p: usize, part: &Path, file: bool) -> Result<(), String>`: Takes a whole part out of a project: its map of names, its programs, its scripts, its `Stores` or one of the lists of these. With `file`, its file goes to the Recycle Bin when the suite is saved, and also what it names, as long as it is in its folder.
- `fn files_inside(&self, part: &Path) -> Vec<PathBuf>`: The files that a part of a project names and that are in its folder, also those of the lists that it has inside. Not the programs of `TestedApps`.
- `fn users_of_whole(&self, p: usize, part: &Path) -> Vec<String>`: Entries of the plan, tests and scripts that use something of a part of a project, that will fail without it.
- `fn folders_of_maps(&self, p: usize, near: &[near::Item]) -> Vec<PathBuf>`: Where the map of names of a project can be: next to it, next to its suite, or with those of others.
- `fn users_of_map(&self, p: usize) -> Vec<String>`: Tests, scripts and tables of a project that name something of its map.
- `fn create_map(&mut self, p: usize, name: &str, folder: &Path) -> Result<PathBuf, String>`: Gives a map of names to a project that has none.
- `fn add_program(&mut self, file: &Path, program: &Path) -> Result<(), String>`: Adds a program, that takes its name from its file.
- `fn shorter_program(&self, file: &Path, index: usize) -> Option<String>`: The path of a program with a variable, when it is a fixed one that can be written so: it is worth also in other computers.
- `fn copy_program(&mut self, file: &Path, index: usize) -> Result<(), String>`
- `fn remove_program(&mut self, file: &Path, index: usize) -> Result<(), String>`
- `fn add_region(&mut self, p: usize, picture: &Path) -> Result<(PathBuf, String), String>`: Puts a picture in a project, that gets its list when it has none, and copies its file next to the others. The copy is there at once, and the list when it is saved. Returns the list and the name of the picture.
- `fn add_file(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String>`: The same with a file of any kind, to compare others with it.
- `fn add_xml(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String>`: An XML document to compare others with, that is copied. It has to be right: with another one nothing could be compared.
- `fn add_pdf(&mut self, p: usize, pdf: &Path) -> Result<(PathBuf, String), String>`: The text of a PDF, to compare that of others with: as TestComplete, only it is kept, and not the PDF.
- `fn pdf_text(&self, file: &Path) -> Option<openguitest_formats::pdf::Content>`: The text of a PDF that a file of the project keeps, as it is now, saved or not.
- `fn ignore_text(&mut self, file: &Path, index: usize, on: bool) -> Result<(), String>`: Whether one of its texts is not compared.
- `fn xml_options(&self, checkpoint: &Path) -> Vec<Field>`: How an XML document is compared, as it is now, saved or not.
- `fn set_xml_option(&mut self, checkpoint: &Path, option: usize, on: bool) -> Result<(), String>`
- `fn uses_of_images(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`: Those of the controls of the image repository, `Set.Control`.
- `fn uses_of_xmls(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`
- `fn place_of_extra(&self, p: usize, kind: suite::ExtraKind) -> Result<PathBuf, String>`: Where a list of a project goes when nobody says another place: next to it or in its `Stores`, and where there is no other one.
- `fn create_extra(&mut self, p: usize, kind: suite::ExtraKind, folder: Option<&Path>) -> Result<PathBuf, String>`: Gives a project one of its lists, with nothing yet: its programs, its events, its scenarios or one of `Stores`. In a folder or, without it, in its place. Returns it, also when it was there.
- `fn replace_region(&mut self, list: &Path, index: usize, picture: &Path) -> Result<(), String>`: Another picture in the file of one of the list, that may have been missing. At once: it cannot be undone.
- `fn replace_stored(&mut self, list: &Path, index: usize, source: &Path) -> Result<(), String>`: Another file in the place of one that is kept, or of the document of an XML one: those that use it, and how it is compared, stay. At once, and the old one goes to the Recycle Bin.
- `fn remove_region(&mut self, list: &Path, index: usize) -> Result<(), String>`: Takes it out of the list. Its file stays, so that it can be undone.
- `fn uses_of_files(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`
- `fn uses_of_regions(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`
- `fn uses_of_programs(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`: Steps and scripts of a project that name one of its programs.
- `fn look_again(&self)`: Other settings, without losing anything. What is remembered of the disk may have changed.
- `fn use_settings(&mut self, settings: Settings)`
- `fn move_items(&mut self, p: usize, items: &Steps, parent: &[usize], index: usize) -> Result<Steps, String>`
- `fn remove_items(&mut self, p: usize, items: &Steps) -> Result<(), String>`: Takes entries out of the list. The tests stay in the project.
- `fn repeat_items(&mut self, p: usize, items: &Steps) -> Result<Steps, String>`: Repeats entries right after them: they run the same tests.
- `fn add_group(&mut self, p: usize, parent: &[usize], index: usize, name: &str) -> Result<(), String>`
- `fn put_tagged(&mut self, p: usize, at: (&[usize], usize), old: Option<&[usize]>, text: &str) -> Result<(), String>`: An entry that runs all the tests with some tags, or other ones for one that there is already.
- `fn with_tags(&self, project: &suite::Project, text: &str) -> Result<Vec<String>, String>`: The tests, the routines and the scenarios of a project that some tags choose, by their names. To ask for many, `tagged::Tagged`: this one reads all of them each time.
- `fn test_folders(&self, p: usize) -> Vec<PathBuf>`: Folders where the tests of a project are, the most used first.
- `fn create_test(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>, at: Option<(&[usize], usize)>) -> Result<PathBuf, String>`: Creates a keyword test, empty or as a copy of another one, in a project. `at` is where it goes in the list of tests; without it, only other tests can use it. Returns its file.
- `fn all_tests(&self) -> Vec<(String, PathBuf)>`: Every keyword test next to the suite: name and file.
- `fn add_test(&mut self, p: usize, test: &Path, at: Option<(&[usize], usize)>) -> Result<Added, String>`: Puts in the list of a project a test that exists. When the project does not have it, it is added with the tests, scripts and tables that it uses and that the project does not have either.
- `fn remove_test(&mut self, p: usize, index: usize) -> Result<(), String>`: Takes a test out of a project and of its plan.
- `fn move_project(&mut self, from: usize, to: usize) -> Result<(), String>`: Puts a project before the one at `to`.
- `fn add_project(&mut self, project: &Path) -> Result<(), String>`
- `fn same_keys(&self, project: &Path, others: &[&Path]) -> Vec<(usize, Vec<String>)>`: Elements of a project whose key is also in some of the others: which one, and their names. TestComplete does not open a suite with them.
- `fn remove_project(&mut self, index: usize) -> Result<(), String>`: Takes a project out of the suite. Its files stay.
- `fn reload(&mut self, path: &Path) -> Result<(), String>`: Reads a file again from the disk, losing its changes.

## session_convert.rs

A keyword test made a routine of a script, see `to_script`.

**`Session`**

- `fn routine_names(&self, script: &Path) -> Vec<String>`: The names of the routines of a script, as it is now.
- `fn free_unit(&self, p: usize) -> String`: A name for a script that the project does not have: `Unit1`, as TestComplete calls it.
- `fn convert(&mut self, p: usize, test: &Path, script: Result<&Path, &str>, name: &str) -> Result<(PathBuf, Vec<String>), String>`: Writes a test as a routine at the end of a script, or of a new one when `script` is only a name. The test stays as it is, and so does the plan. The script, and what could not be written.

## session_db.rs

The rows of databases that a project keeps, see `dbtable`.

**`Session`**

- `fn database(&self, table: &Path) -> Result<DbTable, String>`: One of them, as it is now, saved or not. `table` is its file in the list.
- `fn set_database(&mut self, table: &Path, new: &DbTable) -> Result<(), String>`
- `fn database_edits(&mut self, table: &Path, new: &DbTable) -> Result<(PathBuf, Vec<Edit>), String>`: The file with its data and what changes in it.
- `fn add_database(&mut self, p: usize, new: &DbTable) -> Result<(PathBuf, String), String>`: A new one, still without its data: its list and its name.
- `fn uses_of_databases(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`

**In the file**

- `fn read_again(settings: &crate::settings::Settings, t: &DbTable, wake: impl FnOnce() + Send + 'static) -> Result<Receiver<Result<DbTable, String>>, String>`: Asks the runner for the data that a database has now. It may take long to be reached, and the answer comes apart.

## session_disk.rs

What other programs change in the files of the suite while it is open: it is read again, unless there is something here to lose.

- `type Stamps = HashMap<PathBuf, Option<(SystemTime, u64)>>`: When each file was written, and its size. Nothing for one that is not there.
- `fn stamps(files: Vec<PathBuf>) -> Stamps`: It asks the disk: it is for another thread.
- `enum Outside`: What has been done with a file that has changed.

**`Session`**

- `fn watched(&self) -> Vec<PathBuf>`: Files of the suite that may change outside, with the ones that are open.
- `fn changed_outside(&mut self, path: &Path) -> Result<Outside, String>`: A file has changed outside. An error is that it cannot be read now, maybe because it is still being written.

## session_events.rs

Events of the projects: what answers each one.

- `type By = (String, String)`: What a test or a routine is called in the events: its name, and its key.
- `fn by_test(test: &Listed) -> By`
- `fn by_routine(script: &Listed, routine: &str) -> By`

**`Session`**

- `fn events_of(&self, project: &Project) -> Vec<Control>`: The events of a project as they are now, saved or not. One without a list has none.
- `fn create_events(&mut self, p: usize) -> Result<(), String>`: Gives a project its list, with nothing yet.
- `fn add_events(&mut self, p: usize, events: &[&str]) -> Result<(), String>`: Puts events in the list of a project, still without an answer.
- `fn remove_event(&mut self, p: usize, event: &str) -> Result<(), String>`: Takes an event out of the list, with its answer. The test or the routine stays.
- `fn answer(&mut self, p: usize, event: &str, by: Option<&By>) -> Result<(), String>`: What answers an event from now on, or nothing.
- `fn answer_with_new(&mut self, p: usize, event: &str, script: usize) -> Result<String, String>`: Writes a new routine at the end of a script for an event, and it is what answers it. Its name.
- `fn answers(&self, project: &Project, h: &Handler, routines: &[crate::steps::Routine]) -> bool`: Whether what answers an event is still in the project.
- `fn answered_by(&self, project: &Project, file: &Path, routine: Option<&str>) -> Option<(PathBuf, Vec<String>)>`: Events that a test, a script or one of its routines answers, with their list.

## session_files.rs

Files of the projects: other names for them, and new scripts and tables.

- `struct Belongings`: The lists of a project, saved or not.
- `type NewAndChanged = (Vec<(PathBuf, String)>, Vec<(PathBuf, Vec<Edit>)>)`: Files to be made, with their text, and changes in others.
- `fn kind_name(kind: ListKind) -> &'static str`: What a file is, to say it.

**`Session`**

- `fn belongings(&self) -> Vec<Belongings>`: The lists of all the projects next to the suite: a file may be of several.
- `fn belonging(&self, project: &Path) -> Belongings`
- `fn home(&self) -> Option<PathBuf>`: The folder that has the suite and what goes with it.
- `fn projects_near(&self) -> Vec<PathBuf>`: Projects next to the suite that are not in it.
- `fn list_now(&self, list: &Path) -> Vec<Listed>`: What a list has now, saved or not.
- `fn tables_of(&self, project: &Path) -> Option<(PathBuf, Vec<Listed>)>`: The list of tables of a project, and what is in it, as its files are now.
- `fn free_list(&self, list: &Path) -> PathBuf`: Where a new list goes: one that was taken out of the project stays on the disk, and the new one goes to another folder. TestComplete does not open a list whose file has another name.
- `fn place_of_list(&self, project: &Project, kind: ListKind) -> Option<PathBuf>`: The same, of that of the keyword tests or the scripts.
- `fn new_list(&mut self, p: usize, kind: ListKind) -> Result<PathBuf, String>`: Gives a project the list of keyword tests, or of scripts, that it does not have.
- `fn stores_of(&self, p: usize) -> Option<PathBuf>`: The `Stores` of a project.
- `fn place_of_stores(&self, project: &Path) -> PathBuf`: Folder of the `Stores` of a project or, when it has none, where TestComplete would make it.
- `fn stored_of(&self, project: &Path, what: crate::regions::Stored) -> Option<PathBuf>`: The list of pictures, or of files, of a project, as its files are now.
- `fn pictures_near(&self, p: usize) -> Vec<(String, PathBuf)>`: Pictures that are next to those of a project, and are not in its list.
- `fn list_tables(&mut self, p: usize, tables: &[Listed]) -> Result<NewAndChanged, String>`: Puts tables in the list of a project. One that has no list, or not even `Stores`, gets them, as when TestComplete adds its first table. Returns the files that have to be made, and the other changes.
- `fn list_in_stores(&mut self, own: &Path, list: &Path, text: String, fill: &dyn Fn(&Doc) -> Result<Vec<Edit>, String>, add: fn(&Doc, &str, &Path) -> Result<Vec<Edit>, String>) -> Result<NewAndChanged, String>`: A new list in the `Stores` of a project, that is made too when it is not there. `add` puts the list in it.
- `fn text_now(&self, path: &Path) -> Option<String>`: Text of a file as it is now, to know whether it has to be opened.
- `fn now_for_tests(&self, path: &Path) -> Option<String>`: The text of a file as it is now, open or not.
- `fn text_for_tests(&self, path: &Path) -> Option<String>`: The whole text of a file that is open, or nothing when it has been taken away.
- `fn free_file(&self, path: &Path) -> Result<(), String>`: Whether a file can be made: neither in the disk nor waiting to be saved.
- `fn apply_new(&mut self, new: &[(PathBuf, String)], others: Vec<(PathBuf, Vec<Edit>)>) -> Result<(), String>`: Puts files that did not exist, together with other changes, as a single step to undo.
- `fn rename_file(&mut self, kind: ListKind, file: &Path, new: &str) -> Result<(PathBuf, usize), String>`: Gives another name to a test, a script or a table: to its file, in the projects that have it, and wherever it is used. Returns its new file and how many others change.
- `fn folders_of(&self, p: usize, kind: ListKind) -> Vec<PathBuf>`: Folders where the files of a kind are, the most used first, and the one of their list.
- `fn add_part(&mut self, p: usize, kind: ListKind, file: &Path) -> Result<(), String>`: Puts in a project a script or a table that is already in the disk.
- `fn has_language(&self, p: usize) -> bool`: Whether a project cannot change its language any more: it has scripts or tests, that are written in it.
- `fn create_script_in(&mut self, p: usize, name: &str, folder: &Path, language: Option<Language>) -> Result<PathBuf, String>`: Creates a script in a language. TestComplete only admits one in each project: a project that has nothing yet takes it.
- `fn create_script(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>) -> Result<PathBuf, String>`: Creates a script with a routine to begin with, or as a copy of another one.
- `fn create_table(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>, object: &str, size: (usize, usize)) -> Result<PathBuf, String>`: Creates a table: a copy of another one, or an empty one with these columns and rows.
- `fn create_table_with(&mut self, p: usize, name: &str, folder: &Path, object: &str, shown: &table::Shown, partial: bool) -> Result<PathBuf, String>`: Creates a table with what a control has.
- `fn open_declaring(&mut self, file: &Path) -> Result<(), String>`: A project is not open until something of it changes; a test is, since it is shown.
- `fn defaults(&self) -> Defaults`: The defaults of the parameters of each test, by its file and its name in lower case.
- `fn steps_used(&self) -> HashMap<&'static str, usize>`: How many steps of each kind the tests of the suite have.
- `fn uses_of_variable(&self, p: usize, name: &str) -> Vec<Listed>`: Tests and scripts of a project that use one of its variables, and its plan.
- `fn uses_of_suite_variable(&self, name: &str) -> Vec<Listed>`: Tests and scripts of the projects of the suite that use one of its variables.
- `fn rename_suite_variable(&mut self, index: usize, old: &str, new: &str) -> Result<usize, String>`: Another name for a variable of the suite, also where its projects use it. Not when one of them is in another suite, that has its own variables.
- `fn rename_project_variable(&mut self, p: usize, index: usize, old: &str, new: &str) -> Result<usize, String>`
- `fn create_project(&mut self, home: Option<&Path>, name: &str, like: Option<usize>) -> Result<PathBuf, String>`: Creates a project, and adds it at the end: like another one of the suite, without its tests nor its tables, or empty. Its folder is written now; that it is in the suite, when it is saved.
- `fn create_project_in(&mut self, home: Option<&Path>, name: &str, like: Option<usize>, language: Option<Language>) -> Result<PathBuf, String>`: The same, with the language of an empty one.
- `fn create_suite(&self, home: Option<&Path>, name: &str, projects: &[usize]) -> Result<PathBuf, String>`: Creates a suite in a folder of its own, inside `home` or next to the one that is open: with some projects of this one, in its order, or with an empty one that has its name. It is written now.
- `fn create_suite_in(&self, home: Option<&Path>, name: &str, projects: &[usize], language: Option<Language>) -> Result<PathBuf, String>`: The same, with the language of its empty project.
- `fn remove_part(&mut self, p: usize, kind: ListKind, index: usize) -> Result<(), String>`: Takes a script or a table out of a project, when nothing in it uses it. The file stays.

## session_images.rs

The image repository of a project, see `images`: its sets, the controls of each one and their pictures, that are made with the first one.

**`Session`**

- `fn image_items(&self, set: &Path) -> Vec<Item>`: The controls of a set, as they are now, saved or not.
- `fn image_sets(&self, project: &suite::Project) -> Vec<(String, Vec<Item>)>`: The sets of a project, with their controls.
- `fn add_image(&mut self, p: usize, set: &str, name: &str, png: &[u8], area: [usize; 4]) -> Result<(usize, usize), String>`: Puts a control in a set by its picture, a `.png`, of which only an area is looked for. The repository and the set are made when they are not there. The picture is in its folder at once, and the lists when they are saved. Returns the places of the set and of the control.
- `fn add_look(&mut self, p: usize, set: &str, index: usize, png: &[u8], area: [usize; 4]) -> Result<usize, String>`: Another picture of a control that is already there: any of them is it. Its place among them.
- `fn remove_look(&mut self, p: usize, set: &str, index: usize, look: usize) -> Result<(), String>`: Takes one of the pictures of a control out. It stays in the disk.
- `fn remove_image(&mut self, p: usize, set: &str, index: usize) -> Result<(), String>`: Takes a control out of its set. Its picture stays in the disk.
- `fn remove_image_set(&mut self, repository: &Path, index: usize) -> Result<(), String>`: Takes a set out of the repository.
- `fn tolerate_image(&mut self, p: usize, set: &str, (index, look): (usize, usize), pixels: i64, colour: i64) -> Result<(), String>`
- `fn choose_part(&mut self, p: usize, set: &str, (index, look): (usize, usize), size: (usize, usize), area: [usize; 4]) -> Result<(), String>`: Another part of one of its pictures is looked for.
- `fn rename_image(&mut self, p: usize, set: &str, index: usize, new: &str) -> Result<(), String>`: Another name for a control, also in the steps that use it. Its picture is called as before.

## session_map.rs

The name mappings of the projects: controls that a test needs and they do not have.

**`Session`**

- `fn catalog(&self, project: &Project) -> Catalog`: Names that a project can use, as they are now, saved or not.
- `fn mapped(&self, p: usize, program: Option<&str>, chain: &[Control]) -> Result<Mapped, String>`: How a control would be called in a project, and what is missing for it.
- `fn map_control(&mut self, p: usize, program: Option<&str>, chain: &[Control], test: Option<&Path>) -> Result<(String, bool, Vec<String>), String>`: Puts a control in the map of a project, and in those of the other projects that have the same test: with only one of them, the test would fail in the others. Returns its alias, whether something has changed, and where it could not be.
- `fn accept_healed(&mut self, p: usize, healed: &crate::healed::Healed) -> Result<(), String>`: Takes to the map of a project how a run recognised a control that had changed. What it has now has to be what the run looked for.
- `fn language_of(&self, project: usize) -> Option<crate::languages::Language>`: The language of a project.
- `fn is_forms(&self, project: usize, alias: &str) -> bool`: Whether a name of the map is of a control of WinForms.
- `fn bring_names(&mut self, p: usize, test: Option<&Path>, text: &str) -> Result<(Vec<String>, Vec<String>), String>`: Brings to the map of a project, and to those of the others that have the same test, the names that a text uses and that only another project has: some steps, or a whole test, come from it. Returns those that have entered and those that could not, with their reason.
- `fn programs_used(&self) -> std::collections::HashSet<String>`: Programs that the tests, the scripts and the tables of the suite name, in lower case: `Aliases.explorer` is `explorer`.
- `fn apps(&self) -> Vec<String>`: The programs that the projects of the suite open, by their file, each one once.
- `fn opened(&self, program: &str) -> bool`: Whether some project of the suite opens a program.
- `fn aside(&self, p: usize, map: &Map, used: &std::collections::HashSet<String>) -> std::collections::HashSet<String>`: Programs of the map of a project that are out of place there: no project opens them and nothing names them. They come in while a test is recorded. As they are in the aliases, in lower case. `used` is what `programs_used` says.
- `fn bring_names_of(&mut self, p: usize, files: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), String>`: The names that some files use, as `bring_names` does with a text.
- `fn unused(&self, map: &Map) -> std::collections::HashSet<String>`: Objects of a map, in lower case, that are not in any test, script or table of the folder of the suites, nor anything inside them.
- `fn remove_unused(&mut self, p: usize) -> Result<usize, String>`: Takes out of the map of a project the objects that nothing uses. The program that is tested always stays. Returns how many have gone.
- `fn forget_maps(&mut self) -> bool`: The maps that are open and have no changes are read again from the disk when they are needed. Whether there was some.
- `fn rename_object(&mut self, p: usize, alias: &str, new: &str) -> Result<(usize, Vec<String>), String>`: Another name for an object of the map of a project, also in all that uses it in the projects with the same map. Gives how many files have changed besides the map, and where it may be used in a way that is not followed: a variable of a script with what contains it.
- `fn set_object(&mut self, p: usize, alias: &str, values: &[(String, String)]) -> Result<(), String>`: Other properties to recognise an object of the map.
- `fn remove_object(&mut self, p: usize, alias: &str) -> Result<Vec<String>, String>`: Takes an object out of the map, with what it has inside, when nothing names them. Gives where a script may use it through a variable.
- `fn compare_map(&mut self, p: usize, tree: &[Tree]) -> Result<Vec<Entry>, String>`: What the map of a project does not have of the controls of the program, or has in another way.
- `fn update_map(&mut self, p: usize, tree: &[Tree], chosen: &std::collections::HashSet<Vec<usize>>) -> Result<usize, String>`: Puts in the map the chosen controls, by their place in the tree, and what contains them. Gives how many.
- `fn join_last(&mut self)`: The last two changes are undone together. Only when they are of different files.

**In the file**

- `fn programs_of(projects: &[Project]) -> Vec<String>`: The programs that some projects open, as the maps call them.
- `fn opens(project: &Project, program: &str) -> bool`: Whether a project opens a program from its `TestedApps`. They have consoles and scripts too: only an `.exe` counts.

## session_near.rs

What there is around the suite that can be added to it. It may be a lot: it is looked for apart, and comes little by little.

- `enum Near`
- `type Item = (String, PathBuf)`: Its name and its file.
- `struct Search`: What has been found so far.

**`Search`**

- `fn all(&self) -> &[Item]`: All that is known now, each file once.
- `fn is_over(&self) -> bool`
- `fn take(&mut self) -> bool`: Takes what has come since the last time. Whether there is something.
- `fn wait(&mut self)`: Until it is over.

**`Session`**

- `fn near(&self, p: Option<usize>, what: Near, known: Vec<Item>, wake: impl Fn() + Send + Sync + 'static) -> Search`: Begins to look for something, with what is already known. `wake` is called when there is something more, and at the end.

## session_objects.rs

The controls that a project keeps with their properties, see `openguitest_formats::objects`.

**`Session`**

- `fn object(&self, file: &Path) -> Result<Kept, String>`: One of them, as it is now, saved or not. `file` is its file in the list.
- `fn select_in_object(&mut self, file: &Path, spot: Spot, on: bool) -> Result<(), String>`: Whether a control of one, or one of its properties, is compared.
- `fn set_in_object(&mut self, file: &Path, spot: Spot, value: &str) -> Result<(), String>`: Another value for a property of one, by hand.
- `fn renew_object(&mut self, file: &Path, now: &Kept) -> Result<usize, String>`: Puts in one of them what the same control has now: what is compared, and how, stays. Returns how many values are others.
- `fn free_object_name(&self, p: usize, kept: &Kept) -> String`: A name for a new one that no other has: that of its control, `WinFormsObject("save")`, when it can be.
- `fn add_object_file(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String>`: A file of one of them, that is copied. It has to be right: with another one nothing could be compared.
- `fn add_object(&mut self, p: usize, name: &str, kept: &Kept) -> Result<(PathBuf, String), String>`: Keeps a control in a project, that gets its list when it has none: its file and its place in the list are undone together. Returns the list and the name.
- `fn uses_of_objects(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>>`

## session_remove.rs

Taking things out of a project or of the suite, with their files or without them: what goes, and who uses it.

- `enum Goes`: Something of a project, that is known by its place.
- `struct Place`: Who uses something that is going to go.

**`Session`**

- `fn name_of_goes(&self, p: usize, goes: &Goes) -> Option<String>`: Its name, as it is asked for.
- `fn files_of_goes(&self, p: usize, goes: &Goes) -> Vec<PathBuf>`: The files that go with it when they are deleted too. The first one is its own.
- `fn users_of(&self, p: usize, goes: &Goes) -> Vec<String>`: The tests, the scripts, the events and the plan of a project that name something of it, and that will fail without it.
- `fn places_of(&self, p: usize, goes: &Goes, near: bool) -> Vec<Place>`: Who uses something: in its project and, with `near`, that is when its files go too, also in the rest of the suite and in what is around.
- `fn look_for_places(&self, p: usize, goes: &Goes, near: bool, wake: impl FnOnce() + Send + 'static) -> Receiver<Vec<Place>>`: The same, looked for apart: it may take a while. `wake` is called when it is known.
- `fn take_out(&mut self, p: usize, goes: &Goes, files: bool) -> Result<(), String>`: Takes it out. With `files`, they go to the Recycle Bin when the suite is saved, although others have them: who asks has been told.
- `fn still_has(&self, project: &Path, file: &Path) -> bool`: Whether a project of the suite has a file, once everything is saved: it has come back, or it never went.

## session_replace.rs

Changing what a search has found. What is a name of something else (a test, a routine, a table) is not touched here:
it has its own way to be renamed, that follows it everywhere.

- `type Marked = (String, Range<usize>)`: A text and the part of it that is looked at.
- `struct Change`: Something that would change in the place of a result.
- `type Fate = Result<Vec<Change>, String>`: What would happen with a result, or why it stays.
- `struct Replaced`

**`Session`**

- `fn preview(&self, q: &Query, with: &str, g: &Group) -> Vec<Fate>`: What replacing would do with each result of a file.
- `fn replace(&mut self, q: &Query, with: &str, chosen: &[(&Group, Vec<(Spot, Vec<Change>)>)]) -> Result<Replaced, String>`: Changes the chosen results of each file, all of it as a single step to undo. `seen` is what the preview said: what is not like that any more is not touched.
- `fn sharers(&self, groups: &[Group]) -> Vec<(usize, usize)>`: Projects that have each file, and how many of them are not in the suite: what they have is not looked at.

## session_scenarios.rs

The scenarios of a project, see `gherkin`: their files, the functions of the scripts that answer them, and their entries in the plan.

**`Session`**

- `fn feature(&self, file: &Path) -> Result<Feature, String>`: One of its files, as it is now, saved or not.
- `fn create_scenarios(&mut self, p: usize) -> Result<PathBuf, String>`: Gives a project its list of files, with nothing yet.
- `fn add_feature(&mut self, p: usize, name: &str, from: Option<&Path>) -> Result<PathBuf, String>`: A new file, with a scenario to begin with; or one that exists, that is copied when it is in another folder.
- `fn remove_feature(&mut self, p: usize, index: usize) -> Result<(), String>`: Takes a file out of the project. It stays on the disk.
- `fn plan_scenario(&mut self, p: usize, feature: &str, one: Option<&str>) -> Result<(), String>`: Puts a feature, or one of its scenarios, at the end of the plan.
- `fn plan_routine(&mut self, p: usize, unit: &str, routine: &str) -> Result<(), String>`: An entry at the end of the plan of a project that runs a routine of one of its scripts.
- `fn scenario_known(&self, project: &suite::Project, feature: &str, one: Option<&str>) -> bool`: Whether a scenario can be run by its name: there is one, and only one.
- `fn functions(&self, project: &suite::Project) -> Vec<(String, Written)>`: The functions of the scripts of a project that answer steps, with their unit.
- `fn function_of(&self, functions: &[(String, Written)], step: &Step) -> Option<(String, usize)>`: Where the only function that answers a step is: its unit and its line.
- `fn step_at(feature: &Feature, line: usize) -> Option<Step>`: The step that a line has. In an outline, with the values of its first example.
- `fn write_functions(&mut self, script: &Path, file: &Path, lines: &[usize]) -> Result<usize, String>`: Writes at the end of a script the functions that some steps of a feature lack. How many of them.

## settings.rs

What is said in the order goes first, as `--key=value`; then, `conf\OpenGUITestStudio.ini`, from the folder of the program;
and then, what is usual. The file is not needed. What changes in the window is written in it too, without touching the rest.
How the tests are run is not here, but in `runner.ini`: they run in the same way from the editor and without it.

- `fn windows_is_light() -> bool`: Whether the programs have light colours in Windows, as when it does not say.
- `fn windows_variables() -> Vec<String>`: The names of the variables that Windows keeps, for this user and for all of them. What only the program that opened Studio has is not there in another run.
- `fn order(args: impl Iterator<Item = String>) -> Result<(Vec<(String, String)>, Vec<String>), String>`: Splits what the order says: `--key=value` on one side, and the rest on the other.
- `struct Settings`

**`Settings`**

- `fn file() -> Option<PathBuf>`
- `fn load(order: Vec<(String, String)>) -> Settings`
- `fn given(&self) -> Vec<(String, String)>`: What was said when it was opened.
- `fn again(&self) -> Settings`: The same, as its file is now.
- `fn runner_folder(&self) -> PathBuf`: Where the runner is: next to the editor, unless it is said otherwise.
- `fn runner_file(&self) -> PathBuf`: The settings of that runner.
- `fn parse(text: &str, order: Vec<(String, String)>) -> Settings`

**In the file**

- `struct Recent`: What is chosen in the window, and what is remembered from one time to the next.

**`Recent`**

- `fn load(file: PathBuf, order: Vec<(String, String)>, keep: bool) -> Recent`: `keep` says whether it can be written.
- `fn speak(&self) -> bool`: From now on, all is said in the chosen language. Whether it was in another one.
- `fn source(&self) -> Option<PathBuf>`: The file that it is written in, when there is one.
- `fn use_operation(&mut self, id: &str)`: A kind of step that has just been added.
- `fn add(&mut self, suite: &Path)`
- `fn read_again(&mut self)`: What is chosen in the window, as the file says it now: somebody has changed it by hand.
- `fn save(&self)`

**In the file**

- `struct Choices`: One of the files, to see and change what it says one by one.

**`Choices`**

- `fn load(file: Option<PathBuf>, given: Vec<(String, String)>) -> Choices`
- `fn file(&self) -> Option<&Path>`
- `fn given(&self, key: &str) -> bool`
- `fn written(&self, key: &str) -> Option<String>`: What the file says; nothing when it leaves it as usual.
- `fn get(&self, key: &str) -> Option<String>`
- `fn is(&self, key: &str, value: &str) -> bool`
- `fn set(&mut self, section: &str, key: &str, value: Option<&str>) -> Result<(), String>`
- `fn settings(&self) -> Settings`: Those that the editor uses, when this is its file.

**In the file**

- `const FORMATS: [(&str, &str); 6]`: What a run may leave, as the runner calls it, and what it is.
- `fn formats(text: &str) -> Vec<&'static str>`: Those of a list, in the order of `FORMATS`.

## splash.rs

The small window that is seen while the editor opens. It is of Windows itself and has its own thread: it is there before anything else is read, and it goes when the
first frame of the editor is seen. For now it is only shown with `OPENGUITEST_STUDIO_SPLASH`.

- `fn show(title: &str, about: &str, light: bool, icon: &'static [u8])`: Shows it, with what is being opened. It does not wait for it.
- `fn close()`: The editor is seen: it is no longer needed.

## tagged.rs

What the tags of a project choose, ready to be asked many times: a plan can have a thousand entries that choose by them, and reading the tests, the scripts and the scenarios is what takes the time.

- `fn files_read() -> usize`: How many files have been read to know their tags, in this thread: the tests look at it.
- `struct Tagged`: The tests, the routines and the scenarios of a project with their tags, as they were when they were read.

**`Tagged`**

- `fn new(session: &Session, project: &suite::Project) -> Tagged`
- `fn with(&self, text: &str) -> Chosen`: Those that some tags choose, by their names: `Test`, `Unit.Routine` or `Feature: Scenario`. One that needs a value is said too, though it is left out when running.

## tclog.rs

The logs that TestComplete leaves in the `Log` folder of a suite, seen as those of the runner.

Each run is a folder: `Description.tcLog` says when and which one, `RootLogData.dat` has the tree of what ran, and there is
a file for each test, with its messages. All of them are `Node` with `Prp`.

- `const RESULTS: &str`: File that says what a run was.
- `fn past(folder: &Path) -> Option<Past>`
- `fn read(folder: &Path) -> Result<Vec<TestResult>, String>`: The tests of a run, in their order.
- `fn without(text: &str, folders: &[String]) -> Option<String>`: The list of logs of a suite, or of a project, without those of some folders. The others keep their order and are numbered again, as TestComplete has them. Nothing when none is there, or the list is not understood.

## theme.rs

Colours, fonts and the row that the tree and the steps share.

- `struct Look`: Colours of the window. There are two sets, and one of them is in use.
- `fn look() -> &'static Look`
- `const ROW: f32`
- `const OPEN: &str`
- `const SAVE: &str`
- `const UNDO: &str`
- `const REDO: &str`
- `const PLAY: &str`
- `const RECORD: &str`
- `const HALT: &str`
- `const PAUSE: &str`
- `const OVER: &str`
- `const ENTER: &str`
- `const DOWNLOAD: &str`
- `const LEAVE: &str`
- `const STOP: &str`
- `const SEARCH: &str`
- `const ADD: &str`
- `const OUT: &str`
- `const LIGHT: &str`
- `const CLOSE: &str`
- `const LESS: &str`
- `const DELETE: &str`
- `const UP: &str`
- `const DOWN: &str`
- `const UNFOLD: &str`
- `const FOLD: &str`
- `const FOLDER: &str`
- `const GROUP: &str`
- `const COPY: &str`
- `const PAGE: &str`
- `const CODE: &str`
- `const TABLE: &str`
- `const TEST: &str`
- `const LIST: &str`
- `const PROJECT: &str`
- `const DONE: &str`
- `const WELL: &str`: The same, filled: how a test went.
- `const BADLY: &str`
- `const WARNED: &str`
- `const FAILED: &str`
- `const ERROR: &str`
- `const WARNING: &str`
- `const INFO: &str`
- `const LOCK: &str`
- `const LOOK: &str`
- `const REPEAT: &str`
- `const TIMER: &str`
- `const COMMENT: &str`
- `const KEYBOARD: &str`
- `const MOUSE: &str`
- `const REPORT: &str`
- `const POINTER: &str`
- `const ACTIVITY: &str`
- `const DISABLE: &str`
- `const TAG: &str`
- `const EDIT: &str`
- `const PICTURE: &str`
- `const ACT: &str`
- `const QUESTION: &str`
- `const SHIELD: &str`
- `const COLUMNS: &str`
- `const LEFT: &str`
- `const RIGHT: &str`
- `const WALK: &str`
- `const PIN: &str`
- `const HIDE: &str`
- `const HIDE_RIGHT: &str`
- `const TOOLBOX: &str`
- `const MORE: &str`
- `const CUT: &str`
- `const PASTE: &str`
- `const TICK: &str`
- `const SUITE: &str`
- `const APPS: &str`
- `const SLIDERS: &str`
- `const CONTROL: &str`
- `const SUN: &str`
- `fn icon_font() -> FontFamily`
- `fn symbol(icon: &str, size: f32, color: Color32) -> RichText`
- `fn paint_symbol(painter: &egui::Painter, at: egui::Pos2, icon: &str, size: f32, color: Color32)`
- `fn button<'a>(icon: &'a str, text: &'a str) -> Button<'a>`: A button with an icon and a text.
- `fn keyboard_at(ui: &Ui, rect: Rect)`: Where the keyboard is, when it is not one of egui.
- `struct Check<'a>`: A box that is checked or not, with its text: the same as in the rows.

**`Check<'a>`**

- `fn new(on: &'a mut bool, text: impl Into<egui::WidgetText>) -> Check<'a>`

**In the file**

- `fn check(ui: &mut Ui, on: &mut bool, text: impl Into<egui::WidgetText>) -> Response`: The same, in its place.
- `fn main_button<'a>(icon: &'a str, text: &'a str) -> Button<'a>`: The button that is expected to be pressed.
- `fn tool(ui: &mut Ui, icon: &str, name: &str, keys: &str, on: bool) -> bool`: A button with only an icon: its name and its keys are said on top of it.
- `fn sign_tool(ui: &mut Ui, sign: &str, name: &str, keys: &str, on: bool, pressed: bool) -> bool`: The same, with a sign instead of an icon. `pressed` is for the ones that stay so.
- `fn bar_tool(ui: &mut Ui, (height, big): (f32, f32), icon: &str, shade: Color32, name: &str, said: &str, keys: &str, on: bool, pressed: bool, count: usize) -> bool`: One of the bar at the top: as high as that is, and with its own colour when it can be pressed. `count` is said beside it.
- `fn flat<R>(ui: &mut Ui, pressed: bool, add: impl FnOnce(&mut Ui) -> R) -> R`: Buttons without a frame until the mouse is on them.
- `fn small_tool(ui: &mut Ui, icon: &str, name: &str, on: bool) -> bool`: The same, for a row of a list.
- `fn end_tool(ui: &mut Ui, row: Rect, icon: &str, name: &str) -> bool`: The same, over a row that is already there, at its end.
- `fn place_tool(ui: &mut Ui, row: Rect, place: u8, icon: &str, shade: Color32, name: &str) -> bool`: The same with a colour, and in its place: 0 is the last one, 1 the one before it.
- `fn box_tool(ui: &mut Ui, field: Rect, icon: &str, name: &str, said: &str) -> bool`: The same, inside a box of text, at its right.
- `fn paint_target(painter: &egui::Painter, at: egui::Pos2, shade: Color32)`: A circle with a cross, that no font has.
- `fn target(ui: &mut Ui, text: &str, name: &str, said: &str, on: bool) -> Response`: A target that is dragged and not pressed. With a text, it is seen next to it.
- `fn told(_ui: &Ui, r: Response, _name: &str, said: &str, keys: &str) -> bool`: Says what a button is, and its keys, on top of it.
- `fn bold() -> FontFamily`
- `fn apply(ctx: &egui::Context)`
- `fn paint(ctx: &egui::Context, light: bool)`: Puts one of the two sets of colours.
- `fn title_bar()`: Colours of the title of the windows: with those of Windows it may be dark over dark, or light over light. The small ones open later, so each one is painted when it is first seen, and all of them again with another theme.
- `struct Line(pub LayoutJob)`: Text of a single line that ends in "…" when it does not fit.

**`Line`**

- `fn add(&mut self, text: &str, font: FontId, color: Color32) -> &mut Line`
- `fn plain(&mut self, text: &str, color: Color32) -> &mut Line`
- `fn strong(&mut self, text: &str, color: Color32) -> &mut Line`
- `fn shade(&mut self, color: Color32)`: Another colour for what it says first.
- `fn small(&mut self, text: &str, color: Color32) -> &mut Line`

**In the file**

- `fn side(ui: &mut Ui, icon: &str, name: &str, current: bool) -> bool`: One of the views of the same thing, side by side. Says whether it has been pressed.
- `fn sides(ui: &mut Ui, all: &[(&str, String, bool)]) -> Option<usize>`: The same for all of them, one after another: without room for their names, only the current one says its own. Gives the one that has been pressed.
- `fn under_tab(ui: &mut Ui, name: &str, current: bool) -> bool`: A tab with a line below. Whether it has been pressed.
- `struct Row`: How a row of a list looks.
- `fn before_name(depth: usize) -> f32`: How far the name of a row of a tree begins, after its boxes.

**`Row`**

- `fn flat(icon: &'static str, mark: Color32, line: Line) -> Row`: One that is in no tree.

**In the file**

- `struct RowResponse`

**`RowResponse`**

- `fn hint(&self, hint: String) -> String`: What is said of the row when the mouse is on it: first, whole, what did not fit.

**In the file**

- `fn show_row(ui: &Ui, at: usize, first: usize)`: Brings a row of a list into view, in the middle when it was not there. `first` is the first one painted.
- `fn just_come(painter: &egui::Painter, rect: Rect, fresh: f32)`: Over what has just come to a list: how much it stands out, from 0 to 1.
- `fn halt_arrow(painter: &egui::Painter, c: egui::Pos2)`: Where a run is stopped.
- `fn fold_mark(painter: &egui::Painter, c: egui::Pos2, open: bool)`: What says whether something is folded.
- `fn row(ui: &mut Ui, row: Row) -> RowResponse`

## trace.rs

From the log of a run to the steps of the tests.

the runner says in which step each error happened. For the results of before it did, and those of
TestExecute, it is found out by the folders of the log (groups and called tests open one) and by what
the error names. When several steps fit, all are given.

- `struct Mark`: Where something was done, on its picture.
- `struct Line`
- `struct Moment`: A day and a time of here.

**`Moment`**

- `fn parse(text: &str) -> Option<Moment>`: `2026-12-25T10:53:31`, or `20261225-105331` as the folders of the runs.
- `fn after(&self, seconds: f64) -> String`: The time some seconds later: `10:53:33`
- `fn text(&self) -> String`

**In the file**

- `struct TestResult`
- `struct Part`: A scenario in the log of its test: from its line to `end`, and the worst that there was, 2 an error and 1 a warning.

**`TestResult`**

- `fn errors(&self) -> Vec<usize>`: Positions of the errors in the log.
- `fn scenarios(&self) -> Vec<Part>`: The scenarios that an entry of the plan has run, when it is a file of them: TestComplete counts each one as a test.

**In the file**

- `fn read(path: &Path) -> Result<Vec<TestResult>, String>`: Reads the `junit.xml` of a run.
- `struct Refused`: A check that has failed: what there was and what had to be.
- `fn refused(error: &str) -> Option<Refused>`: «Aliases.X.Form.Edit.Text is '120' and should be equal to '12'». Nothing when it is another error, or had something that a test cannot expect, such as an object.
- `struct Found`: Steps that a line of the log may come from, all in the same test.
- `fn locate(project: &Project, test: &Path, log: &[Line], at: usize) -> Option<Found>`: Steps that explain a line of the log of a test, or nothing when it is not possible to know.

## ui.rs

The window: suite on the left, steps in the middle and values on the right.

- `struct Studio`
- `const TITLE: &str`

**`Studio`**

- `fn new(ctx: &egui::Context, settings: Settings, open: Option<PathBuf>) -> Studio`
- `fn complain(&mut self, what: String)`: Something that was wrong before the window was there.
- `fn is_light(&self) -> bool`: The colours chosen or, without any, those of Windows.
- `fn read_recent(&mut self)`: What is chosen in the window, as its file says it now.
- `fn remember_from(&mut self, recent: Recent)`: What is known from other times. Without a suite, it goes on where it was.
- `fn go_to(&mut self, name: &str, step: Option<usize>)`: Shows a test by its name in the list, or by the one of its file, and one of its steps by its number.
- `fn limit_box(&mut self, ui: &mut Ui, place: &Place, hint: &str)`: The longest time of something of the plan.
- `fn show_window(&mut self, name: &str)`: Shows one of the small windows, for the captures.

## ui_accept.rs

From an error of a run to the test: what the program had becomes what the test expects.

- `struct Offer`: What the program had when a step failed, or why it cannot be accepted here.

**`Studio`**

- `fn offer_from(&mut self, result: &TestResult, line: usize, sure: bool)`: After going to the step of an error: whether what it had can be accepted.
- `fn offer_side(&mut self, ui: &mut Ui, file: &Path, path: &[usize])`: In the values of the step that failed.
- `fn accept_offer(&mut self)`
- `fn failed_side(&mut self, ui: &mut Ui, file: &Path)`: Beside a table that has just been changed with what its control had in a run.

## ui_agents.rs

What the agents of AI ask for, done in the window: they work with what is open here, and what they do is seen.

- `struct Agents`
- `struct Wire`: The window, from the thread of an agent.
- `struct Wanted`: What was going to be opened in another window.
- `fn only_window(wanted: &Wanted) -> Option<Option<agents::pipe::Claim>>`: Takes the place of the only window of this program or, when there is one, gives it what was going to be opened. Nothing in the second case: there is nothing else to do. Without a claim, there is one that does not answer, and this one is opened all the same.

**`Studio`**

- `fn take_from_another(&mut self, ctx: &egui::Context, wanted: Wanted) -> bool`: Comes to the front with what somebody wanted to open in another window. Not when it is closing.
- `fn wire(&mut self, ctx: &egui::Context) -> Wire`: The way for the agents to get here.
- `fn attend(&mut self, ctx: &egui::Context, window: Option<agents::pipe::Claim>)`: From now on, the agents can come, and another Studio that is opened gives way to this one.
- `fn follow_agents(&mut self, ctx: &egui::Context)`: Does what they have asked for. Also with the window hidden.
- `fn agent_notice(&self, ui: &mut Ui)`: That one is here, and what it does, at the bottom.

## ui_aim.rs

Pointing at the controls of the open program: choosing one by dragging the target over it, and showing where one is.

- `enum To`: What the control under the target is for.
- `enum Seek`: What an object of the map is looked for in the open program for.
- `struct Aim`: The target, while it is dragged.
- `struct Light`: An object that is being looked for in the open program, to point at it.
- `struct Pointer`: What is drawn over the screen. The tests only take note.
- `struct Pointed`: A control as the program says it: its containers go first.
- `fn pointed(v: &serde_json::Value) -> Option<Pointed>`

**`Studio`**

- `fn aim_button(&mut self, ui: &mut Ui, to: To, text: &str)`: The button that is dragged.
- `fn wants_tree(&self) -> bool`: Whether all the controls are needed when connecting.
- `fn is_aiming(&self) -> bool`
- `fn aiming(&self) -> bool`: The program is needed for this, though no tab shows it.
- `fn show_program(&self, only: Option<&str>)`: The windows of the program in front, so that what is pointed at is seen.
- `fn use_program(&self)`: The program that is tested, or the one that is being looked at, gets the focus.
- `fn follow_aim(&mut self, ctx: &egui::Context)`: Every frame while the target is dragged.
- `fn ask_at(&mut self, (x, y): (i32, i32), what: Wanted)`
- `fn aimed(&mut self, v: &serde_json::Value)`: The control that is now under the target.
- `fn pointed_at(&mut self, v: &serde_json::Value)`: With the mouse over the program and Ctrl: the same frame.
- `fn keep_pointed(&mut self, at: (i32, i32))`: Ends with the control that is at a point, that is asked for again: nothing has to come to the front until it is known.
- `fn end_aim(&mut self)`: Nothing is pointed at any more, and the editor is in front again. With the small window, that is always seen, the program stays.
- `fn aim_failed(&mut self, why: &str)`
- `fn aim_ended(&mut self, v: &serde_json::Value)`: The target has been let go over something.
- `fn take_picture(&mut self, object: u64)`: Asks how a control is seen, to keep its picture.
- `fn alias_of(&mut self, project: usize, test: &Path, p: &Pointed) -> Result<(String, bool, Vec<String>), String>`: How the map calls a control. When it does not have it, it enters: whether it has, and what the other projects of the test lack.
- `fn light(&mut self, ctx: &egui::Context, project: usize, code: &str, what: Seek)`: Looks for an object in the open program: by the map or, when it is not there, by its name.
- `fn find_light(&mut self)`: The controls have come: where the one that is looked for is.
- `fn ask_where(&mut self, object: u64)`
- `fn light_control(&mut self, object: u64)`: Points at a control of the inspector.
- `fn light_button(&mut self, ui: &mut Ui, alias: Option<&str>)`
- `fn light_found(&mut self, v: &serde_json::Value)`: Where it is, at last.
- `fn pointed_for_tests(&self) -> &[Option<Area>]`

## ui_apps.rs

Programs that the tests of a project open: `TestedApps`.

- `struct Uses`: Who names each program of a list, and the changes that there were when it was looked for.
- `struct Stopping`: A process to be ended, that is asked before.
- `struct OnDisk`: What the disk says of a program. It is asked apart: a folder of the network may take long, and the file may be anything.
- `struct Open`: Which programs are open. It is asked apart every second, only while they are seen.

**`Studio`**

- `fn apps_view(&mut self, ui: &mut Ui, p: usize, e: usize)`: The programs at the left and, at the right, the values of the chosen one.
- `fn show_added_program(&mut self, p: usize, list: &Path)`: Goes to the programs of a project, to the one that has just been added, that is the last one and stands out for a moment.
- `fn stop_window(&mut self, ctx: &egui::Context)`: Before ending a process, that may have something without saving.
- `fn extra_at(&self, p: usize, file: &Path) -> Option<usize>`: The place of a part of a project, by its file.
- `fn follow_program(&mut self, ctx: &egui::Context)`: Every frame: whether the program that was asked for is open.
- `fn app_names(&self) -> Vec<String>`: Names of the programs of the project of the test.
- `fn picture_names(&self) -> Vec<String>`: The same, of its pictures.
- `fn file_names(&self) -> Vec<String>`: The same, of its files.
- `fn pdf_names(&self) -> Vec<String>`: Those of its files that keep the text of a PDF.
- `fn xml_names(&self) -> Vec<String>`
- `fn extra_names(&self, kind: suite::ExtraKind) -> Vec<String>`
- `fn watch_settings(&mut self)`: Reads the settings again when their file changes.

**In the file**

- `fn locked_bar(ui: &mut Ui)`: Why nothing can be changed, where nobody can miss it.

## ui_bar.rs

The bar below the menus: what is open, saving, what is going to run or how it goes, and the panels.

- `struct Which`: Projects that belong to several suites: which one is going to be opened.

**`Studio`**

- `fn top(&mut self, ui: &mut Ui)`: In groups: the files, running and recording, and what is looked at. What is said is on the right.
- `fn open_file(&mut self, file: PathBuf)`: Opens a suite, a project inside its suite, or a test, a script or a table inside its project.
- `fn show_project(&mut self, file: &Path)`
- `fn which_suite(&mut self, ctx: &egui::Context)`: Asks from which suite a project is opened.
- `fn target(&mut self) -> Option<Chosen>`: What the button runs: the last suite, project or test that was opened. A script, a table or an auxiliary test do not run by themselves: what was there before stays, and it is usually what uses them.

## ui_browse.rs

The object browser: the inspector with all the programs that are open, and not only those of the suite. A program is only looked into when it is
unfolded. From here a process goes to `TestedApps`, or is ended, and what a control has inside goes to the name mapping, all at once.

- `struct Browser`

**`Studio`**

- `fn browse(&mut self, what: &str)`: For the captures: all the programs, inside of one of them and with one of its controls.
- `fn follow_programs(&mut self, ctx: &egui::Context)`: Every frame, while they are seen.
- `fn program_rows(&self, fits: &dyn Fn(&str) -> bool) -> Vec<InspectRow>`: Those that nobody is looking into, as rows of the tree.
- `fn choose_process(&mut self, id: u32)`
- `fn look_into(&mut self, ctx: &egui::Context, id: u32)`: Begins to look into a program, whatever it is.
- `fn program_view(&mut self, ui: &mut Ui)`: What is known of the chosen program, and what can be done with it.
- `fn children_button(&mut self, ui: &mut Ui)`: The button of a control that has others inside.
- `fn ask_children(&mut self, object: u64)`
- `fn children_window(&mut self, ctx: &egui::Context)`: Which ones go to the map.
- `fn map_children(&mut self, objects: &[u64])`
- `fn row_menu(&mut self, ui: &mut Ui, spot: &Spot)`: What can be done with a row, with the other button of the mouse.

## ui_columns.rs

The steps in columns, as in TestComplete: object, operation, value and description.

- `fn cells(s: &Step, sentence: &[Part], starts: &[f32]) -> (Line, Vec<(f32, Line)>)`: The cells of a step: what goes in the first one, and the others where they begin.
- `struct Fixed`: A column with a fixed width, before the others: a number or a box.
- `fn parts(saved: &[f32], usual: &[f32]) -> Vec<f32>`: Parts of the width that were saved, when they are still good for a table, or the usual ones.
- `fn by_content(width: f32, wanted: &[f32], least: &[f32]) -> Vec<f32>`: Where the columns begin, as parts of the width, by what they have: `wanted` is how wide each one would be for all that it says, and `least` what it has whatever it is. What is missing is taken from the widest ones, and what is left is shared by how much they have.
- `fn widest<'a>(ui: &Ui, lines: impl Iterator<Item = (f32, &'a Line)>) -> f32`: How wide the longest of some texts is.
- `fn head(ui: &mut Ui, id: &str, fixed: &[Fixed], names: &[(&str, &str)], parts: &mut [f32]) -> (Vec<f32>, bool)`: Names of the columns of a table, that can be made wider: `parts` is where the second one and the following ones begin, in what the fixed ones leave. Returns it in points, and whether someone has moved one.

**`Studio`**

- `fn columns_head(&mut self, ui: &mut Ui, file: &Path) -> Vec<f32>`: Names of the columns, that can be made wider. Returns where they begin.

## ui_convert.rs

The window that appears when what is opened is of TestComplete 11 or earlier: it converts a copy, says what has been done, and opens it.

- `struct Converting`: What is being converted, from the question to what has been done.

**`Studio`**

- `fn offer_to_convert(&mut self, file: &Path) -> bool`: Offers to convert what could not be opened, if it is old. A project goes with its suite.
- `fn convert_window(&mut self, ctx: &egui::Context)`

## ui_create.rs

The window that adds something: new, or that already exists. It is always the same one, and what it offers, and what is chosen when it opens,
depend on where it is asked for.

- `enum New`: What can be created, as TestComplete calls it.

**`New`**

- `fn about(self) -> (&'static str, Color32, &'static str, &'static str, &'static str)`: Its icon, its colour, its name, what it is, and how the first one is called.
- `fn list(self) -> Option<(&'static str, ExtraKind)>`: The list of the project in which it goes, that is made with the first one or empty.

**In the file**

- `static SLOW: std::cell::Cell<bool>`: The tests wait for what is looked for, but for those of what is seen meanwhile.
- `enum Side`: The two sides of the window.
- `struct Adding`: The window, from where it has been opened, and what is chosen in it.

**`Studio`**

- `fn new_in(&self, node: &Node) -> Vec<New>`: What can be created in a place of the tree.
- `fn add_in(&mut self, node: &Node, all: bool, side: Option<Side>)`: Opens the window for a place of the tree. With `all`, with everything that its project can have, and what is being seen chosen.
- `fn add(&mut self, node: Node, kinds: Vec<New>, kind: New, side: Option<Side>)`: The same, with one of the things chosen. Without a side, on the one that is usually wanted.
- `fn add_copy(&mut self, node: &Node, kind: New, asking: Asking)`: The window with something that is made from another one.
- `fn adding_window(&mut self, ctx: &egui::Context, mut a: Adding, mut asking: Option<Asking>)`
- `fn why_not(&self, a: &Adding, kind: New) -> String`: Why something cannot be added from where the window has been opened, and where it can.
- `fn row_buttons(&self, ui: &mut Ui, node: &Node, row: egui::Rect) -> Option<Change>`: The other buttons of a row of the tree: a project is run, and the logs are deleted, all from their list and not one by one.
- `fn buttons_of(&self, node: &Node) -> u8`: How many buttons the two of them put at the end of a row: its name leaves their room.
- `fn new_button(&self, ui: &mut Ui, node: &Node, row: egui::Rect) -> bool`: The `+` at the end of a row of the tree. Whether it has been pressed.
- `fn add_menu(&self, ui: &mut Ui, node: &Node, all: bool) -> Option<Change>`: `Añadir`, in the menu of a place of the tree: what it is, when there is only one thing.
- `fn add_existing(&mut self, node: &Node, files: &[PathBuf], plan: bool) -> Result<(), (usize, String)>`: Files that already exist, each one by what it is. How many have entered, and why not the next one, when one cannot.
- `fn add_file(&mut self, p: usize, file: &Path, kind: New) -> Result<(), String>`: Any file, or an XML document, to compare others with it.

## ui_data.rs

Where the rows of a variable come from: the window that asks for one of the four places that TestComplete knows, with what each one needs.

- `struct AskingData`: The window, while it is open. What is typed for a place stays there when another one is looked at.
- `struct Rows`: The rows of a variable that has them inside, while they are changed.

**`Rows`**

- `fn of(file: &Path, index: usize) -> Rows`

**`AskingData`**

- `fn new(file: &Path, index: Option<usize>, data: Option<&Data>) -> AskingData`

**In the file**

- `fn shown(ui: &mut Ui, columns: &[String], rows: &[Vec<String>])`: The first rows of a file, under the names of its columns.

**`Studio`**

- `fn known_columns(&self, list: &[openguitest_studio::keyword::Declared], of: Source) -> Vec<String>`: The columns that some data have, when they can be known without asking a database: `People.Name`, `People.Age`…
- `fn rows_window(&mut self, ctx: &egui::Context)`: The rows that a variable has inside, to change them.
- `fn data_window(&mut self, ctx: &egui::Context)`

## ui_databases.rs

The rows of databases to compare with: where they come from, which columns are looked at and what they have.

- `struct Databases`

**`Studio`**

- `fn databases_view(&mut self, ui: &mut Ui, p: usize, e: usize)`
- `fn read_database(&mut self, ctx: &egui::Context, file: PathBuf, t: &DbTable) -> Result<(), String>`: Begins to read the data of one, that may take long.
- `fn follow_databases(&mut self, ctx: &egui::Context)`: Every frame: the data that have come.
- `fn create_database(&mut self, p: usize, t: &DbTable) -> Result<(), String>`: A new one is made at once, and its data are read behind.
- `fn last_connection(&self) -> String`: That of another one, that is usually the same.
- `fn database_names(&self) -> Vec<String>`

**In the file**

- `fn source_boxes(ui: &mut Ui, connection: &mut String, query: &mut bool, source: &mut String)`: The connection, and the table or the query.

## ui_debug.rs

Stopping a run between two steps, or two lines of a script: where it stops, how it goes on, and what there is meanwhile.

- `enum At`: Where a run stops: a step of a test, or a line of a script, from 0.
- `struct Debugging`

**`Studio`**

- `fn halted(&self) -> Option<&Halt>`: How the run that was begun here is stopped, if it is.
- `fn halt_shown(&self) -> Option<Halt>`: The pause that the panel shows: that of now or, for a moment, the one that has just ended.
- `fn toggle_stop(&mut self, file: &Path, at: At)`
- `fn toggle_stop_here(&mut self)`
- `fn drop_stops(&mut self)`
- `fn has_stops(&self) -> bool`
- `fn stops_of(&self, file: &Path) -> Vec<At>`: Those of a file, to be painted.
- `fn halted_in(&self, file: &Path) -> Option<(At, bool)>`: Where the run is in a file, and whether it is the last thing that it was doing or only called it.
- `fn settle_stops(&mut self)`: Something may have been added or taken away before them.
- `fn stops_told(&self) -> String`: What the runner is told before it begins: it waits for it.
- `fn go_on(&mut self, how: &str)`: Goes on, in one of the ways of the runner: `go`, `over`, `into`, `out` or `to` with a place.
- `fn go_on_to_here(&mut self)`
- `fn run_stopped(&mut self)`: Runs what the button of the bar says, stopping at its first step.
- `fn run_step_by_step(&mut self)`: The same, for the captures.
- `fn follow_halt(&mut self)`: Goes to where it has stopped, once for each time.
- `fn stops_panel(&mut self, ui: &mut Ui)`: All the places where a run stops: each one leads to its own, and may have a condition.
- `fn how_many_stops(&self) -> usize`
- `fn go_on_buttons(&mut self, ui: &mut Ui)`: The buttons to go on, instead of the one to run.
- `fn halt_next(&mut self, ui: &mut Ui)`: What it is going to do, how to go on and, when there is more than one, the calls that have led there.
- `fn halt_done(&self, ui: &mut Ui)`: What the log has since the last time that it stopped.
- `fn halt_values(&mut self, ui: &mut Ui)`: Variables and parameters: name, value and type. A value is changed by clicking on it.
- `fn halt_keys(&mut self, ctx: &egui::Context, pressed: &impl Fn(Modifiers, Key) -> bool)`: The keys of a pause. Says whether there was one.

## ui_declared.rs

The tabs below a test, as in TestComplete: its steps, its variables and its parameters.

- `enum Side`

**`Studio`**

- `fn show_side(&mut self, name: &str)`: Shows a tab, for the captures.
- `fn sides(&mut self, ui: &mut Ui)`: The tabs themselves.
- `fn project_variables(&mut self, ui: &mut Ui, p: usize)`
- `fn suite_variables(&mut self, ui: &mut Ui)`
- `fn declared_view(&mut self, ui: &mut Ui, file: &Path, variable: bool)`: Variables or parameters of a test, in a table where everything is changed in its place.

## ui_dialog.rs

The frame that all the small windows share: what it is about at the top, its contents, and the buttons at the bottom.

- `struct Head<'a>`
- `fn dialog<R>(ctx: &Context, name: &str, width: f32, head: Head, add: impl FnOnce(&mut Ui) -> R) -> (R, bool)`: Shows a window in the middle, with the rest dimmed. Returns what its contents say, and whether it has been left with `Esc` or by pressing outside.
- `fn bare<R>(ctx: &Context, name: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool)`: The same, without anything at the top.
- `fn foot(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui))`: The buttons: at the left, what is apart from the others; at the right, from the last one to the first one.
- `fn main(text: &str) -> Button<'_>`: What is expected to be done.
- `fn other(text: &str) -> Button<'_>`
- `fn danger(text: &str) -> Button<'_>`: What loses something.
- `fn label(ui: &mut Ui, text: &str)`: Name of what is asked for, above its box.
- `fn note(ui: &mut Ui, text: &str)`
- `fn files(ui: &mut Ui, list: &[PathBuf], home: Option<&Path>)`: A list of files: their names, and where they are from a folder.

## ui_disk.rs

The files of the suite are looked at now and then, in case another program changes them.

- `struct Disk`

**`Studio`**

- `fn follow_disk(&mut self, ctx: &egui::Context)`: Every frame.

## ui_document.rs

What a stored file has inside: an XML by its nodes and as a text, the cells of a book or of a CSV, a picture, or a text. The XML and the texts are
changed here.

- `struct Seen`
- `fn cursor_line(ctx: &egui::Context, file: &Path, text: &str) -> usize`: The line where the cursor of the box of a file is, from 1.

**`Studio`**

- `fn commit_document(&mut self) -> bool`: Takes what has been typed in the text of a document.
- `fn document_view(&mut self, ui: &mut Ui, file: &Path)`

## ui_drawers.rs

The columns at the sides: the projects, the operations and the values. Each one stays fixed or is put away: then only a strip with its
name is left, that unfolds it over the rest until something else is clicked.

- `enum Fit`: How a column of the sides is in the window, whatever somebody has chosen for it.
- `enum Drawer`
- `struct Drawers`

**`Studio`**

- `fn fit_drawers(&mut self, window: f32, values: bool, idle: bool) -> (Fit, Fit)`: How the projects and the values are in this frame. `values` is whether they have something to say of what is chosen.
- `fn values_are_folded(&self) -> bool`: Whether the values are only a strip, because somebody has put them away or because there is no room.
- `fn toggle_drawer(&mut self, which: Drawer)`: Fixed if it was put away, and the other way round.
- `fn drawer(&mut self, ui: &mut Ui, which: Drawer, fit: Fit)`: One of the columns, as it was left or as it fits.

## ui_events.rs

Events of a project: the test or the routine that answers each one.

- `struct Answers`: What was read of a project, as the session was then.

**`Answers`**

- `fn is_asking(&self) -> bool`

**`Studio`**

- `fn open_events(&mut self, p: usize)`: `Events`, for a project that does not have it yet.
- `fn ask_events(&mut self, p: usize)`
- `fn events_view(&mut self, ui: &mut Ui, p: usize, e: usize)`
- `fn add_events_window(&mut self, ctx: &egui::Context)`: The events that the project does not have yet, with what each one is, to mark one or several.

## ui_files.rs

Files and XML documents that others are compared with: their names, where they are, who uses them and how they are compared.

- `struct StoredFiles`: Who uses each file, as the session was then.

**`Studio`**

- `fn see_stored(&mut self, p: usize, e: usize, i: usize)`: Shows one of the pictures, files or documents, that has been chosen in the tree.
- `fn files_view(&mut self, ui: &mut Ui, p: usize, e: usize)`

## ui_find.rs

`Ctrl+P`: going to anything of the suite by its name.

- `struct Behind<T>`: Something slow to know of the suite, looked at apart so that the window does not wait. It is known for some changes: after others, it is looked at again when one stops.

**`Behind<T>`**

- `fn follow(&mut self, session: &Session, ctx: &egui::Context, look: fn(&Session) -> T) -> bool`: Every frame while it is needed. Says whether it has just been known.
- `fn wait_and_keep(&mut self)`: Waits for what is being looked at, that is taken in the next frame.
- `fn wait(&mut self)`: Until nothing is reading the files.

**In the file**

- `struct Named`
- `struct Finder`

**`Studio`**

- `fn open_finder(&mut self)`
- `fn finding(&mut self, ctx: &egui::Context)`

## ui_guide.rs

The window of the guides: which one, its index at the left, and what it says.

- `struct Reading`: What is being read.

**`Studio`**

- `fn open_guide(&mut self, guide: usize)`
- `fn guide_window(&mut self, ctx: &egui::Context)`

**In the file**

- `fn paint(ui: &mut Ui, blocks: &[Block], go: Option<&str>, to: &mut Option<To>)`

## ui_health.rs

What would not work in the suite: a list to go through.

- `struct Health`

**`Health`**

- `fn errors(&self) -> Option<usize>`: Those of what runs, when they are known.

**`Studio`**

- `fn toggle_health(&mut self)`
- `fn health_panel(&mut self, ui: &mut Ui)`
- `fn next_found(&mut self, by: isize)`: The next problem or result, of what is being seen.

## ui_images.rs

The image repository: the controls that are found by their picture, by sets, and the chosen one with the part that is looked for. The pictures are taken from the open
program or from a file.

- `struct Images`: What is known of the sets of a project, read again when something changes.

**`Images`**

- `fn see(&mut self, set: usize)`
- `fn go(&mut self, (set, item): (usize, usize))`
- `fn is_asking(&self) -> bool`

**`Studio`**

- `fn image_sets(&mut self, p: usize) -> Vec<(String, Vec<Item>)>`
- `fn images_view(&mut self, ui: &mut Ui, p: usize)`
- `fn commit_images(&mut self) -> bool`: Takes what is being written in a box, before going to another control or saving.
- `fn ask_which_part(&mut self, ctx: &egui::Context, p: usize, set: &str, name: &str, png: Vec<u8>) -> Result<(), String>`: Asks which part of a picture is looked for, and how it is called: at first, all of it.
- `fn image_window(&mut self, ctx: &egui::Context)`: What is asked for before a picture enters, or goes.
- `fn picture_taken(&mut self, ctx: &egui::Context, png: Option<Vec<u8>>)`: The picture of a control of the open program has come.

## ui_inspect.rs

Object inspector, in a window of its own: the objects of the name mapping and, when the program is open, its
controls with their properties and methods.

- `struct Inspecting`

**`Inspecting`**

- `fn leave_to_agent(&mut self)`: The same, for an agent of AI that is going to look at it.
- `fn leave(&mut self)`: Lets go of the program: a run needs it.

**`Studio`**

- `fn inspected_project(&self) -> Option<usize>`: Project whose map is seen or, with the open program, the one that its controls would enter: that of the test or, without a test, the last one.
- `fn load_map(&mut self)`
- `fn map_changed(&mut self)`: The map has other objects now: the positions are not the same.
- `fn enter_inspector(&mut self, chosen: &Chosen)`: Before showing a map or the open program: what was being seen of the other one is kept.
- `fn objects(&self) -> &[Object]`
- `fn inspect_alias(&mut self, code: &str)`: Opens the map on an object: the one named by an expression, or the closest above.
- `fn inspect_control(&mut self, name: &str)`: Opens the inspector on a control of the open program.
- `fn choose_by_name(&mut self, name: &str) -> bool`: Chooses the first control with a name.
- `fn learned(&self) -> &HashMap<String, Vec<openguitest_studio::complete::Offer>>`: What is known of the controls of the open program, to be offered in the code. It stays when the program is closed.
- `fn just_learned(&mut self) -> bool`
- `fn learn_members(&mut self, ctx: &egui::Context, alias: &str, asked: bool)`: The members of a control that is being named in some code, once each. When its list has been asked for, the program is connected for it if it is open.
- `fn tested_program(&self) -> Option<String>`: The program of the project that is being seen or, if there is none, of the first one that says it.
- `fn windows_left(&self) -> usize`: Windows that have not said yet what they have.
- `fn has_window(&self, class: &str) -> bool`
- `fn read_program(&mut self, ctx: &egui::Context) -> bool`: Asks for all the controls that are seen. Whether it could be.
- `fn inspector_said(&mut self) -> Option<String>`: The last message, taken from there.
- `fn inspector_says(&mut self, text: String)`
- `fn ask_rows(&mut self, object: u64)`
- `fn ask_store(&mut self, object: u64, inside: bool)`
- `fn is_storing(&self) -> bool`: Whether the answer to one of those may still come.
- `fn called(&self, map: &openguitest_studio::namemap::Map, alias: &str) -> Vec<u64>`: Controls that are seen with this alias in a map.
- `fn follow_inspector(&mut self, ctx: &egui::Context)`: Every frame: what the program answers. It is left alone when no tab needs it.
- `fn inspector_view(&mut self, ui: &mut Ui)`: The objects of a map, or the controls of the open program, and what is known of the chosen one.
- `fn clean_window(&mut self, ctx: &egui::Context)`: Before taking out of the map what nothing uses.
- `fn programs_aside(&mut self, p: usize) -> HashSet<String>`: Programs of the map of a project that are kept apart.
- `fn apply_object(&mut self) -> bool`: Does what was being changed of an object of the map. When it cannot be, it stays as it was written and the reason is said.
- `fn go_to_file(&mut self, file: &Path, step: Vec<usize>)`: Shows a test by its file, and one of its steps.
- `fn inspected(&self) -> (usize, Option<[i64; 4]>, &[Member])`: Controls read, and what is known of the one chosen: its place on the screen and its members.
- `fn ask_for_member(&mut self, member: &str)`: Asks for a member of the chosen control as it comes. An error stays as the message.
- `fn inspector_message(&self) -> Option<&str>`
- `fn aiming_for_tests(&self) -> bool`
- `fn choose_by_name_in_tests(&mut self, place: usize, name: &str) -> bool`: The first one with that name in one of the programs.
- `fn second_for_tests(&mut self, name: &str, fake: fn() -> openguitest_studio::opened::Order)`
- `fn inspect_for_tests(&mut self, fake: fn() -> openguitest_studio::opened::Order)`
- `fn programs_for_tests(&mut self, list: Vec<openguitest_studio::processes::Listed>)`: As if these were the programs that are open.
- `fn change_for_tests(&mut self, mark: u64)`
- `fn point_for_tests(&mut self, x: i32, y: i32)`
- `fn keep_for_tests(&mut self, x: i32, y: i32)`
- `fn objects_for_tests(&self) -> Vec<String>`
- `fn edit_object_for_tests(&mut self, name: &str, first: &str)`: As if it had been typed in the boxes of the chosen one.
- `fn forget_object_for_tests(&mut self)`
- `fn choose_object_for_tests(&mut self, i: usize)`

## ui_invent.rs

The window that makes up the rows of a CSV file: which columns, what each one has, how many rows and the seed that gives always the same ones.

- `struct Making`

**`Making`**

- `fn new(name: String) -> Making`
- `fn window(mut self, ctx: &egui::Context, folder: &Path) -> Result<Option<PathBuf>, Making>`: Shows it. The file when it is accepted, nothing when it is left, and itself while it goes on.

## ui_lists.rs

Creating and arranging tests, groups and projects in the tree.

- `enum Change`
- `enum Asking`: What is needed to create something.

**`Asking`**

- `fn fail(&mut self, why: String)`: What is wrong is said, and the name can be typed again.
- `fn refresh(&mut self)`: Its box takes the focus again.
- `fn is_copy(&self) -> bool`: Whether it is made from another one: its name comes from it.
- `fn name(&self) -> &str`

**In the file**

- `enum Identity`: Who is who in the tree, whatever their positions.
- `struct Memory`

**`Studio`**

- `fn projects(&self) -> &[Project]`
- `fn chosen_identity(&self) -> Option<Identity>`
- `fn chosen_at(&self, identity: &Identity) -> Option<Chosen>`
- `fn remember(&self) -> Memory`: What is open and chosen, before the positions change.
- `fn recall(&mut self, m: Memory)`
- `fn rearrange<T>(&mut self, change: impl FnOnce(&mut Studio) -> Result<T, String>) -> Result<T, String>`: Changes the lists and keeps open and chosen what was.
- `fn current_node(&self) -> Option<Node>`: The node on which the button of the tree acts: the one chosen, or the last project.
- `fn list_menu(&mut self, ui: &mut Ui)`
- `fn node_menu(&self, ui: &mut Ui, node: &Node) -> Option<(Node, Change)>`
- `fn where_is(&self, node: &Node) -> Option<PathBuf>`: The file of something of the tree, or of what an entry of the plan runs.
- `fn below_node(&self, node: &Node) -> (Vec<usize>, usize)`: Where something new goes: below an entry, or inside when it is an open group; at the end of a project.
- `fn ready_for(&mut self, change: &Change) -> bool`: What is half typed only stops what changes the file that it is in.
- `fn whole(&self, node: &Node) -> Option<(PathBuf, String)>`: The map of names or the list of programs of a node: what goes out of a project as a whole. With its name.
- `fn change_list(&mut self, node: &Node, change: Change)`
- `fn ask_for_new_suite(&mut self)`
- `fn choose_suite(&mut self)`: To open one or, if it is not there, to make it.
- `fn home_of_suites(&self) -> String`: Where the suites are: next to the one that is open, or to the last ones.
- `fn lists_asking(&self, node: &Node, kind: New, name: String) -> Result<Asking, String>`: What is asked for to create something in a place of the tree.
- `fn rename_chosen(&mut self)`: Asks for another name for what is being seen.
- `fn list_test(&mut self, p: usize, test: &Path, at: Option<(Vec<usize>, usize)>) -> Result<(), String>`: Puts an existing test in a project, and in its list when it has a place, and says what else has had to be added.
- `fn drag_node(&mut self, ui: &mut Ui, visible: &[(Node, Rect)])`: Shows where the entry or the project would go and takes it there when the button is released.
- `fn asked(&mut self, ctx: &egui::Context)`: Window that asks for what a new test or a new group needs.
- `fn form(&mut self, ui: &mut Ui, asking: &mut Asking, given: Option<&mut String>) -> bool`: The boxes of what is asked for. `given` is the name that the window gave, when it is the one that adds things. Whether `Intro` has been pressed in the name.
- `fn has_list(&self, p: usize, kind: suite::ExtraKind) -> bool`
- `fn create_asked(&mut self, asking: &Asking) -> Result<String, String>`: Makes what has been asked for, and says it.

**In the file**

- `fn with_button(ui: &mut Ui, text: &mut String, choose: impl FnOnce() -> Option<PathBuf>) -> egui::Response`: A box with a button that chooses what goes in it.
- `fn project_of(node: &Node) -> Option<usize>`

## ui_log.rs

The log of a run that has ended: its totals, what each test said, and its pictures.

- `enum How`: How a test went.
- `struct LogView`
- `fn first_line(text: &str) -> &str`

**`LogView`**

- `fn see(&mut self, test: Option<usize>, line: Option<usize>)`: Goes to a test, or to one of its lines, that has to be seen.
- `fn load_picture(&mut self, ctx: &egui::Context)`: Reads the picture of the chosen message, if it is not there yet.
- `fn copy_picture(&self, ctx: &egui::Context)`
- `fn pictures(&self, t: usize) -> Vec<usize>`: Messages of a test that are seen and have a picture.
- `fn go_along(&mut self, by: isize)`: To the next message that is seen, or the one before: their pictures, one after another.

**`Studio`**

- `fn note_runs(&mut self)`: Looks again at the runs of the suite that is open.
- `fn runs_of(&self, node: &Node) -> Vec<&Past>`: The runs of a node of the tree, the last one first, without the one in progress.
- `fn ask_to_erase(&mut self, node: Node)`
- `fn ask_to_export(&mut self, run: &Path, kind: &'static str)`: Asks where, and writes a log in another format. It may have many pictures: meanwhile Studio goes on.
- `fn export(&mut self, past: openguitest_studio::log::Past, file: PathBuf)`
- `fn follow_export(&mut self, ctx: &egui::Context)`: Every frame: what has been written is said.
- `fn erase_window(&mut self, ctx: &egui::Context)`: Before deleting logs: which ones.
- `fn put_log(&mut self, folder: &Path)`: Reads a log, unless it is the one that is being seen.
- `fn open_log(&mut self, folder: &Path)`
- `fn next_error(&mut self, forward: bool)`: The next error of the log that is being seen, or the one before.
- `fn go_to_offer(&mut self)`: To the first step with something to accept, for the captures.
- `fn ask_for_log(&mut self)`
- `fn log_name(&self, folder: &Path) -> String`
- `fn log_view(&mut self, ui: &mut Ui)`
- `fn log_sides(&mut self, ui: &mut Ui)`: The two views of a log, at the bottom as those of a test.
- `fn enlarge_picture(&mut self)`: The picture of the chosen message over the whole window.
- `fn log_details(&mut self)`: Looking for something in a log is done in its messages.

**In the file**

- `struct Last`: How each test went the last time: the logs are read apart, that may be long.

**`Last`**

- `fn follow(&mut self, ctx: &egui::Context)`: Every frame.

**In the file**

- `fn part_row(p: &trace::Part) -> Row`: A scenario in a list, with how it went.

## ui_log_summary.rs

The summary of a log: how it went in all, and its tests in a table.

**`How`**

- `fn look(self) -> (&'static str, Color32, &'static str)`

**In the file**

- `enum Order`: By what the tests are arranged, and whether it is backwards.
- `struct Table`
- `fn show(ui: &mut Ui, v: &mut LogView)`

## ui_low.rs

What is below the middle: the run, the problems and the search share the place, each one in its tab.

- `enum Low`
- `struct Lows`: Which one is seen, and where `F4` goes.

**`Lows`**

- `fn forget(&mut self)`: With another suite, only the run stays.

**`Studio`**

- `fn low(&self) -> Option<Low>`: The one that is seen. Without a suite there is only the run.
- `fn show_low(&mut self, which: Low)`: Puts one in front of the others.
- `fn press_low(&mut self, which: Low)`: Its button: it opens it, or closes it when it is the one in front.
- `fn close_low(&mut self)`
- `fn low_side(&mut self, ui: &mut Ui)`

## ui_mapping.rs

Bringing a name mapping up to date with the program that is open: what it has and the map does not know.

- `struct Updating`

**`Studio`**

- `fn update_button(&mut self, ui: &mut Ui)`
- `fn update_map(&mut self, ctx: &egui::Context, hidden: bool)`
- `fn controls_read(&mut self, controls: &[Control])`: The controls have come.
- `fn update_view(&mut self, ui: &mut Ui)`: What would change in the map, to choose.

## ui_members.rs

What an object of the open program has: its properties with their values, its methods and its picture. Also in a small window that is
always seen, to be used next to the program.

- `struct Shown`: How the members are seen.

**`Studio`**

- `fn pointing_buttons(&mut self, ui: &mut Ui) -> bool`: The two ways of choosing a control with the mouse. Whether it is being done with the second one.
- `fn picture_read(&mut self, object: u64, v: &serde_json::Value)`
- `fn full_name(&self, object: u64) -> Option<String>`: `Sys.Process('App').VCLObject('Form').VCLObject('Button')`, when all of them have a name.
- `fn object_members(&mut self, ui: &mut Ui, alias: Option<&str>)`: Its properties, or its methods.
- `fn spy_window(&mut self, ctx: &egui::Context)`: The small window: the chosen control, over everything else.
- `fn spying(&self) -> bool`
- `fn toggle_spy(&mut self)`
- `fn open_spy(&mut self)`: Opens it, for the captures.

## ui_menu.rs

The menus at the top, and the windows of help.

- `enum Do`: What a menu asks for.
- `enum Help`
- `struct Menus`

**`Menus`**

- `fn ask_box(&mut self, ctx: &egui::Context, id: Id, chosen: Option<CCursorRange>, what: Option<ViewportCommand>)`: Something to be done in a box in the next frame: a box loses the focus in the one of the click.

**In the file**

- `fn entry(ui: &mut Ui, symbol: &str, name: &str, keys: &str, on: bool) -> bool`: An entry of a menu: without icon, its place stays empty so that the texts are in line.
- `fn entry_of(ui: &mut Ui, symbol: &str, name: &str, keys: &str, on: bool) -> egui::Response`

**`Studio`**

- `fn menu_bar(&mut self, ui: &mut Ui)`
- `fn runs_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>)`
- `fn menu_done(&mut self, ctx: &egui::Context, what: Do)`
- `fn help_window(&mut self, ctx: &egui::Context)`

## ui_objects.rs

The controls that are kept with their properties, to compare those of the application with them; and the window that keeps one, from the inspector.

- `struct Objects`

**`Objects`**

- `fn is_reading(&self) -> bool`
- `fn is_asking(&self) -> bool`: Its window is open.

**`Studio`**

- `fn objects_view(&mut self, ui: &mut Ui, p: usize, e: usize)`
- `fn store_buttons(&mut self, ui: &mut Ui, object: u64)`: In the inspector, below what is known of a control of the application.
- `fn object_read(&mut self, object: u64, text: &str)`: What a control has now, to be kept.
- `fn object_not_read(&mut self, why: &str)`: The control could not be read.
- `fn storing_window(&mut self, ctx: &egui::Context)`: The window that keeps a control: its name, with what is inside or without it, and what is compared.
- `fn storing_starts_for_tests(&mut self, object: u64, text: &str)`: The window of a control, as if it had just been read.
- `fn storing_kept_for_tests(&mut self) -> &mut Kept`
- `fn storing_again_for_tests(&mut self, inside: bool)`
- `fn storing_for_tests(&self) -> Option<(&str, &Kept, bool, Option<&str>)>`

## ui_offers.rs

The list of names that can be typed, in the scripts and in the code of the steps.

- `struct Offered`: What can be typed where the cursor is.
- `struct Completing`: The box of a step where code is being written.
- `fn keys(ui: &Ui, offered: &mut Option<Offered>) -> (Option<(usize, String)>, bool)`: The keys that a list takes from its box: what has been chosen with them, with the place where its word begins, and whether the list has been asked for.
- `fn hold(ui: &Ui, id: Id)`: While there is a list, Esc closes it and does not take the box away: egui does so before anybody sees the key. The same with the tabulator.
- `fn show(ui: &Ui, id: Id, o: &Offered, word: Rect, clip: Rect) -> Option<usize>`: Shows what is offered below a word, or above it when there is no room. Which one has been clicked.

**`Studio`**

- `fn names_for(&self, p: usize) -> Names`: All that can be named in a script of a project.
- `fn follow_offers(&mut self, ctx: &egui::Context)`: Every frame: asks the open program what the control that is being written has, and offers it when it comes.
- `fn code_keys(&mut self, ui: &Ui, place: &Place, id: Id) -> (Option<(usize, String)>, bool)`: Before the box of a code: what has been chosen in its list with the keys, and whether the list has been asked for.
- `fn code_offers(&mut self, ui: &Ui, place: &Place, out: &egui::text_edit::TextEditOutput, text: &mut String, (mut put, ask): (Option<(usize, String)>, bool)) -> (bool, bool)`: After it: puts what has been chosen in the text, and shows what can go on. Whether the text is another one, and whether the box is still being used.

## ui_options.rs

The window with all the settings, of the editor and of the runner. Each one is written in its file when it is changed: there is
nothing to accept. What each one is comes from the table `PAGES`; the rest only paints it.

- `const RUN: usize`
- `struct Options`

**`Studio`**

- `fn open_options(&mut self, page: usize)`
- `fn run_choices(&self) -> Choices`: The settings of the runner, as they are now in its file.
- `fn choose_run_option(&mut self, key: &str, value: &str)`: One of the runner, chosen in a menu.
- `fn options_window(&mut self, ctx: &egui::Context)`

## ui_palette.rs

The bar with everything that can be added to a test, to be dragged to its place, and the window where an object is chosen.

- `const ROOM: f32`: Width that the steps need to have the bar at their side.
- `type Target = (Vec<usize>, usize, Rect, bool)`: Where a step would go: inside which one, in which place, the mark that says it, and whether it is inside the one below the mouse.
- `fn target_at(visible: &[(Vec<usize>, Rect, bool)], p: Pos2) -> Option<Target>`
- `fn paint_target(ui: &Ui, (_, _, mark, inside): &Target)`

**`Studio`**

- `fn folded_operations(&self, known: bool) -> Vec<String>`: The groups that are folded. At the beginning, all but the first one, as in TestComplete: the names of all are seen without moving the bar. `known`, whether there is something to know which ones are used; without it, in a suite without steps, the actions are open instead.
- `fn palette(&mut self, ui: &mut Ui)`: What can be added to a test, in the groups of TestComplete; while something is looked for, in one list. It is dragged to its place, or added below the chosen step with a double click.
- `fn drag_new(&mut self, ui: &mut Ui, file: &Path, visible: &[(Vec<usize>, Rect, bool)], area: Rect)`: One of the bar over the test: where it would go, and it goes there when it is let go. `area`, where the steps are seen.
- `fn picking_object(&mut self, ctx: &egui::Context, mut picker: Picker, place: Place)`: The objects of the map in their tree, with a box to look for one and the target to choose it in the program.

## ui_picture.rs

A picture of a log over the whole window: nearer and farther, moved, copied, and the one before and the next one.

- `struct Viewer`
- `fn draw(painter: &egui::Painter, picture: Rect, scale: f32, m: &Mark)`: The control in a box, and the place of the click.
- `fn show(ctx: &Context, v: &mut LogView)`: Shows it, if one is open.

## ui_plan.rs

What runs: the projects of the suite, the entries of a project, and the parts that are only shown.

- `fn in_stores(kind: ExtraKind) -> bool`: What is inside of `Stores`.
- `fn count(n: usize, one: &str, many: &str) -> String`
- `fn extra_name(kind: ExtraKind) -> (&'static str, &'static str)`
- `fn end_of_path(whole: &str, fits: impl Fn(&str) -> bool) -> String`: A path, or only its end when it does not fit: the beginning is the same for all of them.

**`Studio`**

- `fn suite_view(&mut self, ui: &mut Ui)`: The projects, in the order in which they run.
- `fn plan_view(&mut self, ui: &mut Ui, p: usize)`: The entries of a project, in the order in which they run. Not all its keyword tests are here: others call some of them.
- `fn open_item(&mut self, p: usize, path: &[usize])`: Opens what an entry of the list runs.
- `fn project_side(&mut self, ui: &mut Ui, p: usize)`: At the right of a project: whether it runs, and what it has.
- `fn part_idle_said(&self, l: &suite::Listed, project: &str) -> String`: The same, of a script or a table.
- `fn idle_said(&self, k: &suite::Listed, project: &str) -> String`: Of a test that nobody uses in a project, and whether others have it.
- `fn planned_side(&mut self, ui: &mut Ui, p: usize, i: usize)`: Below the values of a test: where it runs, or that it only helps others.

## ui_properties.rs

The settings of a project that say how it runs.

**`Studio`**

- `fn properties_view(&mut self, ui: &mut Ui, p: usize)`

## ui_record.rs

Recording: what is done with the open program becomes steps of the test that is being seen, or a new routine of the script, with a small window over the program.

- `struct Recording`: The recording in progress.
- `struct Fresh`: What has just been recorded or added: steps of a test, or programs of a list, by their position. It is forgotten in a few seconds, or when something changes.

**`Studio`**

- `fn recording(&self) -> bool`
- `fn start_recording(&mut self, ctx: &egui::Context)`: Begins below the chosen step or, without any, at the end of the test. With a script, it will be another routine at its end.
- `fn record_now(&mut self, ctx: &egui::Context, comments: &str)`: The same, for the captures, with these comments.
- `fn pause_recording(&mut self, ctx: &egui::Context)`
- `fn stop_recording(&mut self)`
- `fn follow_recording(&mut self, ctx: &egui::Context)`: Every frame while it is recording.
- `fn stand_out(&mut self, file: &Path, steps: Vec<Vec<usize>>)`: Steps that have just been added: for a moment, so that it is seen where they are.
- `fn not_seen_yet(&self) -> bool`: Whether what stands out has not been painted yet: only then it is brought into view.
- `fn just_recorded(&mut self, ui: &Ui, file: &Path) -> Option<(Vec<Vec<usize>>, f32)>`: The steps that have just been recorded or added while they stand out, and how much: they fade at the end.
- `fn under_mouse(&mut self, v: &serde_json::Value)`: What is under the mouse, to be seen in the small window.
- `fn recorded(&mut self, v: &serde_json::Value)`: Puts in the test what has been done since the last time.
- `fn recording_window(&mut self, ctx: &egui::Context)`: Over the program: how it goes, and to pause it, stop it or write a comment.

## ui_regions.rs

Pictures that the screen is compared with: the list at the left and, at the right, the chosen one.

- `struct Regions`: What is known of the list that is seen.

**`Regions`**

- `fn choose(&mut self, i: usize)`
- `fn see(&mut self, list: PathBuf, i: usize)`: One that has been chosen in the tree, before its list is seen.
- `fn is_asking(&self) -> bool`

**`Studio`**

- `fn regions_view(&mut self, ui: &mut Ui, p: usize, e: usize)`
- `fn region_window(&mut self, ctx: &egui::Context)`: Before writing over the file of a picture.

## ui_remove.rs

The window that asks before taking something out of a project or of the suite. It is the same for everything: before doing it, it looks for who uses it and, when
somebody does, it says where and asks again.

- `struct Removing`

**`Studio`**

- `fn ask_to_remove(&mut self, node: Node)`: Before taking something out, wherever it is asked for.
- `fn remove_window(&mut self, ctx: &egui::Context)`
- `fn look_who_uses(&mut self, files: bool)`: As if its button had been pressed, for the captures.

## ui_run.rs

Running tests from the window: what to run, how it goes and what went wrong.

- `struct Later`: A run that waits for the changes to be saved.
- `struct Running`
- `const ON_ERROR: [(&str, &str); 5]`: What the runner can do when a test fails, and how it is said. Without choosing, the first one: it is not said to the runner.
- `const PARTS: [(&str, &str, bool); 2]`: What can be done with the chosen step: its name, its keys and whether it stops there.
- `const PICTURES: [(&str, &str); 3]`: When there are pictures of the program in the log, as the runner calls it, and how it is said.
- `fn time(seconds: f64) -> String`
- `fn open_outside(path: &Path)`
- `fn show_in_folder(path: &Path)`: The folder of a file, with it chosen.
- `fn log_line(ui: &mut Ui, l: &str, whole: bool)`: A message as the runner tells it; `whole`, in all the lines that it needs.

**`Studio`**

- `fn run_setup(&self) -> (u16, u32, PathBuf)`: Port, seconds of calm and folder of the runs: next to the suite, as TestComplete.
- `fn names_of(&self, chosen: &Chosen) -> Option<(usize, Vec<String>, bool)>`: Names of the groups and of the test, and whether it is enabled.
- `fn stopping(&self) -> bool`: It has been told to end, and has not done it yet.
- `fn busy(&self) -> bool`
- `fn chosen_names_for_tests(&self) -> Scope`
- `fn begun_for_tests(&self) -> bool`
- `fn last_status(&mut self, s: Status)`
- `fn results_in_progress(&self) -> Option<PathBuf>`: Where the run in progress leaves its results.
- `fn running_end(&self) -> Option<End>`
- `fn tell_run(&mut self, order: &str)`
- `fn pause_run(&mut self)`: Stops it at its next step, to go on afterwards.
- `fn stop_run(&mut self)`
- `fn run_target(&mut self)`: Runs what the button of the bar says.
- `fn run_chosen(&mut self)`: Runs the test or the project that is being seen.
- `fn run_this(&mut self, chosen: &Chosen)`
- `fn run_part_or_say(&mut self, only: bool)`
- `fn run_part(&mut self, only: bool) -> Result<(), String>`: Runs the test from the chosen step, or only the chosen ones, in the program that is already open.
- `fn scopes(&self) -> Vec<(Scope, String, bool)>`: What can be run from here: with its name, and whether it is enabled.
- `fn run_whole(&mut self, suite: bool)`: The whole suite, or the project of what is open.
- `fn on_error(&self) -> &'static str`: What is done at the first error.
- `fn pictures(&self) -> &'static str`
- `fn last_log(&self) -> Option<PathBuf>`: Folder of the last run made from here, when it has left something.
- `fn last_report(&self) -> Option<PathBuf>`: Report of the last run made from here.
- `fn show_run(&mut self)`: Opens the panel, also for the captures.
- `fn start_run(&mut self, scope: Scope, title: String)`
- `fn ran(&self) -> (u16, Option<openguitest_studio::agents::Ran>)`: The last run of here, for the agents.
- `fn launch(&mut self, options: Result<(Vec<String>, Vec<String>), String>, whole: bool, project: Option<usize>, title: String, first: &[String])`: Runs what those options say: some go before those of the settings, and the others, after them, count more. `whole`, whole tests; `project`, when it is only of one; `first`, its first orders.
- `fn later_window(&mut self, ctx: &egui::Context)`: What runs is what is on the disk: with changes, it is asked whether they are saved.
- `fn follow_run(&mut self, ctx: &egui::Context)`: Every frame: what the thread has found out, and whether the run has ended.
- `fn run_panel(&mut self, ui: &mut Ui)`
- `fn go_to_line(&mut self, result: &TestResult, line: usize) -> Result<(), String>`: The step that a line of the log of a test is about.

## ui_scenarios.rs

The scenarios of a project: its files, what is written in one of them, and the steps that no function answers.

- `struct Scenarios`
- `fn coloured(text: &str) -> egui::text::LayoutJob`: The words of Gherkin, the comments, the tags and the values, each one with its colour.

**`Studio`**

- `fn open_scenarios(&mut self, p: usize)`: Makes the list of a project that does not have it, and shows it.
- `fn scenarios_at(&self, p: usize) -> Option<usize>`
- `fn see_scenario(&mut self, p: usize, feature: &str, one: Option<&str>)`: Shows what an entry of the plan runs.
- `fn are_scenarios(&self, p: usize, e: usize) -> bool`
- `fn feature_seen(&self) -> Option<PathBuf>`: The file of scenarios that is being seen.
- `fn land(&mut self)`: After going to the scenarios of a project: one of its files, or all of them.
- `fn head_for(&mut self, chosen: &Chosen, feature: Option<&Path>)`: Before going to a tab: its file, when it is one of scenarios. Nothing if it is no longer in the list.
- `fn see_line_of_scenarios(&mut self, p: usize, e: usize, file: &Path, line: Option<usize>)`: One of the files of a list, and one of its lines.
- `fn scenarios_view(&mut self, ui: &mut Ui, p: usize, e: usize)`

## ui_script.rs

Script editor.

- `struct ScriptView`

**`ScriptView`**

- `fn learned(&mut self, live: HashMap<String, Vec<complete::Offer>>)`: What the open program has said changes what is being offered.
- `fn show_place(&mut self, at: usize)`: Goes to a place without taking the focus.
- `fn look(&mut self)`: Colours, routines and problems of the text as it is now.
- `fn go_for_tests(&mut self, at: usize)`

**In the file**

- `fn declaration(text: &str, at: usize, own: &str, units: &HashMap<String, openguitest_studio::syntax::Unit>) -> Option<(String, String)>`: The script and the routine that a name of the code is: of its own unit, of the one that is before its point, or of those that it uses.

**`Studio`**

- `fn show_script(&mut self, project: usize, file: &Path)`
- `fn open_routine(&mut self, project: usize, unit: &str, routine: &str)`: Opens a script of a project on one of its routines.
- `fn open_line(&mut self, project: usize, unit: &str, line: usize)`: The same, at one of its lines, from 1.
- `fn fold_script(&mut self)`: Folds the first routines of the script, for the captures.
- `fn offer_names(&mut self)`: Opens the list of names in the script, for the captures.
- `fn script_changed(&self) -> bool`
- `fn commit_script(&mut self) -> bool`: Takes what has been typed in a script.
- `fn reread_script(&mut self)`: After undoing, the box has to show what there is.
- `fn script_view(&mut self, ui: &mut Ui)`
- `fn script_side(&mut self, ui: &mut Ui)`: Problems, routines and who uses the one of the cursor.
- `fn go_to_use(&mut self, u: &Use)`: Goes to the first place of a use.

## ui_search.rs

Looking for something in the whole suite.

- `struct Searching`
- `fn look_of(of: Of) -> (&'static str, Color32, &'static str)`

**`Searching`**

- `fn results_for_tests(&self) -> Vec<(String, Spot, Fate)>`: Name of the file, place and what would happen, of each result.

**`Studio`**

- `fn open_search(&mut self, ctx: &egui::Context)`: Opens the panel, with its box ready to type in.
- `fn open_replace(&mut self, ctx: &egui::Context)`: Opens the panel to put something else where a text is.
- `fn replace_with(&mut self, text: &str)`: The same, for the captures.
- `fn search_for(&mut self, text: &str)`: Looks for a text, also for the captures.
- `fn search_for_tests(&mut self, text: &str) -> &Results`
- `fn search_panel(&mut self, ui: &mut Ui)`
- `fn next_hit(&mut self, by: isize)`: The next result, or the one before.
- `fn go_to_spot(&mut self, group: &Group, spot: &Spot)`: Shows a place of a file.

## ui_steps.rs

Editing steps in the window: selection, menus, dragging, and the lists of objects, tests and routines.

- `enum Action`: What can be done with the selected steps, or next to them.
- `enum See`
- `fn contains(kind: &Kind) -> bool`: Steps that have others inside.
- `fn addable() -> Vec<(&'static str, &'static str, &'static str, Action)>`: The steps that can be added: identifier, name, what it does and how it is added. The operations of an object, that are chosen in the step, go after all of them, for who looks for one by its name.
- `fn offered(search: &str) -> Vec<(&'static str, &'static str, &'static str, Action)>`: Of those, the ones that have these words. Without any, only the kinds of step.
- `fn kind_look(id: &str) -> (&'static str, Color32)`: Icon and colour of one of `addable`, as those of its steps.
- `const WRAPPERS: [&str; 7]`: The steps that others can be put inside of, with the chosen ones.
- `fn step_menu(ui: &mut Ui, object: bool, change: Option<(bool, bool, bool)>) -> Option<Action>`: `object`, whether the step has one. `change`, when the test can be changed: whether the step is disabled, and whether there is something to paste.

**`Studio`**

- `fn selection(&self) -> Option<Steps>`: The selected steps: `step`, and up to `anchor` when there are several.
- `fn insert(&mut self, file: &Path, text: &str, beside: bool) -> Result<(), String>`
- `fn remove(&mut self, file: &Path, steps: &Steps) -> Result<(), String>`
- `fn ready_to(&mut self, action: &Action) -> bool`: New steps do not have to wait for what is half typed in others: it goes with its step. What moves, takes out or copies them does.
- `fn run(&mut self, ctx: &egui::Context, action: Action)`
- `fn new_step(&self, id: &str, near: &steps::Near) -> Result<String, String>`: A new step. That of a box of WinForms goes as TestComplete wants it.
- `fn names_came(&mut self, come: Result<(Vec<String>, Vec<String>), String>)`: What has entered in the map with a change is undone with it, and is said.
- `fn unmapped_note(&mut self, ui: &mut Ui, code: &str, locked: bool)`: Below the object of a step: when it is not in the map, and how to put it there.
- `fn pick_step(&mut self, ctx: &egui::Context)`: Opens the list of steps to add, also for the captures.
- `fn step_keys(&mut self, ctx: &egui::Context, pressed: &impl Fn(Modifiers, Key) -> bool)`
- `fn step_bar(&mut self, ui: &mut Ui, file: &Path, locked: bool)`: What can be done with the steps, and looking for them. Running and recording are in the bar at the top.
- `fn fold_all(&mut self, file: &Path)`
- `fn drag(&mut self, ui: &mut Ui, visible: &[(Vec<usize>, Rect, bool)])`: Shows where the selection would go and takes it there when the button is released.
- `fn catalog(&mut self) -> Option<&Catalog>`
- `fn problem(&self, file: &Path, path: &[usize]) -> Option<(health::Level, String)>`: Something that will not work when the test runs, or that may not.
- `fn picking(&mut self, ctx: &egui::Context)`
- `fn add_pdf_step(&mut self, file: &Path, pdf: &Path) -> Result<(), String>`: A step that compares a PDF with the text that it has now, that goes to the files of the project.
- `fn step_form(&mut self, ui: &mut Ui, file: &Path, project: usize, path: &[usize], step: &Step)`: All that a step is: its kind and, depending on it, the object, what it does and with which values.
- `fn sources(&mut self, ui: &mut Ui, place: &Place, f: &Field)`: List of the places a value can come from.
- `fn awaiting_box(&mut self, ui: &mut Ui, place: &Place, width: f32) -> bool`: The box to choose a variable, when a value is going to take one. Whether it is there.
- `fn first_value(&mut self, place: &Place, f: &Field, source: Source) -> Result<String, String>`: What a value starts with when it comes from another place: the same one if it is possible.

**In the file**

- `fn short(f: &Field) -> &'static str`: What a value is, in a few letters.

## ui_table.rs

Editor of expected tables.

- `struct TableView`

**`Studio`**

- `fn show_table(&mut self, project: usize, file: &Path)`
- `fn open_table_named(&mut self, project: usize, name: &str)`
- `fn table_view(&mut self, ui: &mut Ui)`
- `fn table_side(&mut self, ui: &mut Ui)`

## ui_tabs.rs

Tabs of what is open, and going back to where one was.

- `struct View`: How something was being seen.
- `struct Tab`
- `struct Tabs`

**`Studio`**

- `fn inspector_open(&self) -> bool`: Whether there is a tab of the inspector, seen or not.
- `fn beside(&self) -> Option<(PathBuf, usize)>`: The test that is being seen or, from the inspector, the one that was before: its file and its project.
- `fn on_test<R>(&mut self, what: impl FnOnce(&mut Self) -> R) -> R`: Does something in the test that was being seen before the inspector, where it was, and leaves its tab with the result.
- `fn has_tab(&self) -> bool`
- `fn leave(&mut self) -> Option<Tab>`: Before showing something else: keeps how this one is seen, and gives it to be able to come back.
- `fn arrive(&mut self, from: Option<Tab>)`: After showing something: its tab, that may be there already. `from` is what was being seen.
- `fn keep_tab(&mut self)`: What is being seen goes on having its tab when the log of a run is opened. The one of another run gives its place to it.
- `fn prune_tabs(&mut self)`: Without the tabs of what is no longer in the suite.
- `fn close_logs(&mut self)`: Without the tabs of the logs that are no longer there, also when one of them is being seen.
- `fn move_tab(&mut self, old: &Path, new: &Path)`: A file has another name now: its tab is still the same.
- `fn show_tab(&mut self, i: usize)`
- `fn show_changed(&mut self, file: &Path)`: The tab of a file, if there is one that is not being seen. Its view is of before the change.
- `fn fix_tab(&mut self)`
- `fn next_tab(&mut self, by: isize)`
- `fn close_current_tab(&mut self)`
- `fn can_travel(&self, back: bool) -> bool`
- `fn go_back(&mut self, back: bool)`: To where one was before, or again to where one came back from.
- `fn reopen(&mut self, names: &[String], current: Option<&str>)`: Opens again the tabs of another time.
- `fn tab_bar(&mut self, ui: &mut Ui)`
- `fn tabs_for_tests(&self) -> Vec<String>`: Names of the tabs: `*` the current one, `~` the one that gives its place.

## ui_taking.rs

Tables brought from a control of the program that is open: new ones, and those that exist, up to date.

- `enum Taking`: What is being read of the program, and what for.
- `struct Taken`: What a control has, for the window that asks for the name of the new table.

**`Studio`**

- `fn table_from(&mut self, object: u64, alias: &str, chain: Result<Vec<mapping::Control>, String>)`: Asks for what the control chosen in the inspector has.
- `fn bring_buttons(&mut self, ui: &mut Ui, file: &Path, t: &Table, editable: bool)`
- `fn taking_failed(&mut self, why: &str)`
- `fn find_table_control(&mut self)`: The controls have come: which one is that of the table.
- `fn rows_read(&mut self, shown: Shown)`: What the control has.
- `fn bring_into(&mut self, file: &Path, shown: &Shown, whole: bool)`: Changes a table with what a control has, or had, and says how much.
- `fn taken_choices(&self, ui: &mut Ui, project: usize, object: &str, size: &mut (usize, usize), t: &mut Taken)`: In the window of a new table, what there is to choose when it comes from a control.
- `fn keep_taken(&mut self, p: usize, name: &str, folder: &Path, object: &str, rows: usize, t: &Taken) -> Result<String, String>`: Creates the table, puts its control in the map if it was not there, and adds its step: all of it undone at once.

## ui_updates.rs

Later versions: once a day, unless the settings say no, and when it is asked for in the window of the program. It only says it, until somebody asks for it.

- `type Prepare = fn(&Path, &str, &Progress) -> Result<(), String>`: What takes a version to a folder.
- `struct Updates`

**`Studio`**

- `fn look_for_updates(&mut self, ctx: &egui::Context)`: By hand: it is asked now, whatever has been known before, and its window says it.
- `fn follow_updates(&mut self, ctx: &egui::Context)`: Every frame.
- `fn update_notice(&mut self, ui: &mut Ui)`: At the right of the bar at the bottom, when there is one, unless it is chosen not to be told. It opens the window that changes to it.
- `fn update_row(&mut self, ui: &mut Ui)`: In the window of the program.
- `fn change_version(&mut self)`: Puts the new version in its place and opens it with the same suite. This one is closed; what was not saved has already been asked for.
- `fn updates_window(&mut self, ctx: &egui::Context)`: What `look_for_updates` has found.

## updates.rs

Whether there is a later version, asked to the page of the project in GitHub. Nothing is said of the computer or of the suites. Only
`install` downloads something, when it is asked for. It uses what Windows has for it, with its proxy.

- `const REPOSITORY: &str`
- `enum Answer`
- `fn is_later(new: &str, now: &str) -> bool`: Whether a version such as `0.10.0` goes after another one. What is not one goes before all.
- `fn is_of_develop(version: &str) -> bool`: Whether it is one of develop, and not a release.
- `fn today() -> String`: Today, as it is written down when it has been asked.
- `fn page(version: &str) -> String`: Page of a version.
- `fn ask(develop: bool) -> Answer`: The last release or, for who has one of develop, the last of develop. It waits for the network: never in the thread of the window.
- `fn get(host: &str, path: &str, most: usize, done: Option<&std::sync::atomic::AtomicU64>) -> Result<(u32, Vec<u8>), u32>`: Status and body of a page, with https, up to a size. `done`: how much has come. Another page to which it leads is followed, also with https only.
