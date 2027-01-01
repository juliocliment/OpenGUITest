# Reference: runner

`OpenGUITestRunner.exe`: runs the suites.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## absent.rs

What a script does with an object of the program that does not exist. As in TestComplete it is not an exception: each use of it is an error in the log, it gives
nothing, and the script goes on. A `try` does not see it.

Only in the code of the scripts. What a step of a keyword test looks at is an answer for that step, that knows what to do when there is none.

- `struct Absent(String, bool)`: An object that was looked for and is not there, by the way that it was asked for: `Window("X")`. As a value it is nothing: false, zero and an empty text. It never comes, although what was looked for does: that has to be asked for again. Only an alias is looked for in each use.  The second is whether asking it for another object says nothing, and the other is called alone: so are those of a process that `Sys.Process` has not found. In the rest it is one more use, and the other has the whole path: `late.other`.

**`Absent`**

- `fn new(name: impl Into<String>) -> Absent`

**In the file**

- `fn written(name: &str, args: &[Value]) -> String`: As TestComplete writes what was asked for.
- `fn lacks(why: &str, name: &str) -> bool`: Whether an error says that an object does not have something. With a reason after it, it is not known, and it is another one.
- `struct Lost`: An object that is not there, as an error keeps it: what the error says, and which one it is.
- `fn lost<T>(rt: &Runtime, object: &str, why: String) -> Res<T>`: That an object does not exist: whoever uses it from a script goes on.
- `fn goes_on(rt: &Runtime) -> bool`: Whether the code that runs is that of a script, and not something that a step or a pause asks for.
- `fn stopped(rt: &Runtime) -> bool`: Whether somebody looks at the test while it is stopped.
- `fn as_testcomplete(rt: &Runtime, why: &str)`: How TestComplete says an error, when it is that of an object that is not there: by its own name. Here it is said whole.
- `fn says_lost(rt: &Runtime, why: &str) -> bool`: Whether an error is that of an object that is not there, and not another one.
- `fn checked(rt: &Runtime, o: &Rc<dyn Object>, property: &str) -> Res<Option<Value>>`: A property of an object for a check of a script. Without the object, or without the property, it is said and there is nothing to check.
- `fn asked(rt: &Runtime, o: &Rc<dyn Object>, name: &str, args: &[Value]) -> Res<Value>`: What a script gets when it asks an object for something.
- `fn assigned(rt: &Runtime, o: &Rc<dyn Object>, name: &str, args: &[Value], value: Value) -> Res<()>`: When a script gives a value to something of an object.
- `fn waited<T>(rt: &Runtime, times: u32, mut act: impl FnMut() -> T) -> T`: Does something that waits for as long as the project says, and looks that it has done it so many times and not once more. A computer that is slow is given longer waits, until what it takes of its own is little beside them: one wait too many grows with them.

## again.rs

What has to run with a test to repeat it, for `--retry`: what opened the program, in an earlier project or in its own, and what closes it.

- `struct Failed`: A test of the run, by its position in it.
- `enum Verdict`: How a test that failed has gone when it was repeated.

**`Failed`**

- `fn verdict(&self, failed: &[Failed], ran: &BTreeSet<usize>) -> Verdict`: By what failed in the repetition, and what ran in it.

**In the file**

- `type Open = Option<(u32, SystemTime)>`: The program that is used: its process, and when it was opened.
- `struct Again`

**`Again`**

- `fn project(&mut self, first: usize)`
- `fn begin(&mut self, at: usize, now: SystemTime, open: Open)`: A test begins, with the program that is open.
- `fn end(&mut self, at: usize, before: Open, open: Open, wrong: Option<String>)`: A test ends. Its name is only for one with errors.
- `fn finish(&mut self, next: usize, open: Open)`: The project ends, and `next` is where the following one begins.

## agent.rs

Starts the program, loads the agent in it and talks to it through a named pipe.

- `enum Val`: Same encoding as `agent/src/protocol.rs`.

**`Val`**

- `fn int(&self) -> i64`
- `fn str(&self) -> &str`
- `fn list(&self) -> &[Val]`

**In the file**

- `fn framed(request: &Val) -> Vec<u8>`: A request with its length before, as it goes.
- `fn parsed(body: &[u8]) -> Option<Val>`: An answer, without its length.
- `fn exchange(pipe: &mut File, request: &Val) -> std::io::Result<Val>`: Sends a request and gives its answer, both with their length before.
- `struct Agent`
- `enum Trouble`: How a request ended without a value.
- `fn now() -> std::time::SystemTime`: Now, by a clock that is never ahead of the one that says when a program was opened: the most exact one is, by some milliseconds.

**`Agent`**

- `fn start(exe: &Path, arguments: &str, folder: &Path) -> Result<Agent, String>`: Starts a program. The agent is loaded on the first request, once it has windows.
- `fn limit(&self, percent: u32) -> Result<(), String>`: Leaves it that part of a processor core, in percentage, as if the computer were slower.
- `fn attach(pid: u32) -> Result<Agent, String>`: A program that is already open.
- `fn keep_away(&mut self, away: &Away)`: Before anything else is done in it.
- `fn exe(&self) -> Option<PathBuf>`: Path of the program of a process that is open.
- `fn worked(&self) -> Duration`: Processor time it has used so far.
- `fn born(&self) -> std::time::SystemTime`: When it was opened.
- `fn alive(&self) -> bool`
- `fn wait(&self, time: Duration) -> bool`: Waits for the program to end; true when it did.
- `fn terminate(&self)`
- `fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble>`
- `fn ask_java(&mut self, request: Vec<Val>) -> Result<Val, Trouble>`: The same as `ask`, to the agent that a program of Java has inside.
- `fn inside_net(&mut self) -> Result<Rc<RefCell<crate::clr::Link>>, Trouble>`: The way into a program of .NET. It is tried once: one that does not let anything in will not do it later.

## alike.rs

Finds a picture that was taken with the screen at another scale. A program that adapts itself to the scale draws its texts and its boxes again, and no pixel is as it was:
they are compared by how alike they are, first whole and then in pieces, each of them in its place or very near it. A text that is another one fails in its piece, although
all the rest is the same.

What is asked for was measured with a window of WinForms at 100 and at 150 % (31/12/2026): all the controls that were tried are found, in both directions, and none of them where it is not.

- `struct Place`: Where it is, how big it is there and by how much its size has been multiplied.
- `fn find(all: &Picture, what: &Picture, dpi: u32) -> Option<Place>`: Where a picture is, in another one that was taken with a screen of `dpi`, when that of the picture had another scale. The most alike.
- `fn likeness(a: &Picture, b: &Picture) -> Option<f64>`: How alike two pictures of a control are, each one whole, from 0 to 1. They may have been taken at another scale, but not have another shape. Nothing when one of them is flat, as an empty box: it says nothing.

## apart.rs

`Runner.CallObjectMethodAsync` and `SetObjectPropertyAsync`: what is asked to the program goes on there while the script does other things, as closing the window that it has opened.

Only what is of the program itself is left behind. What TestComplete adds to its controls, as a click, does not wait for what it opens, and the other objects of the
scripts live in the runner: those have ended when the call is given back.

- `enum Inside`: Who is doing it, with the number that it gave.
- `struct Calls`: Those of a run.
- `fn wanted(rt: &Runtime, name: &str) -> bool`: Whether a member that goes now to the program is the one that nobody waits for: then it has to be begun there, and told with `begun`.
- `fn begun(rt: &Runtime, inside: Inside, number: &Val)`: The program has begun it.
- `fn call(rt: &Runtime, of: &Rc<dyn Object>, name: &str, args: &[Value], value: Option<Value>) -> Res<Value>`: Calls a method or, with a value, gives it to a property, without waiting for it.
- `fn forget(rt: &Runtime)`: At the end of a test: what went wrong in a call that the script did not ask about. One that is still running is left there.

## api.rs

```text
Read-only HTTP API, only for this computer, to follow a run from outside:
  /status    what it is doing, for how long, results so far and last lines of the log
  /log       messages of the log, with their numbers, to read them without losing any:
             ?after=120 only those after that number, and ?level=error (or warning, with the errors too)
  /windows   the program's open windows, front to back
  /picture   picture of those windows (PNG)
```

- `const PORT: u16`
- `const ELSEWHERE: &str`: How it says that it is not in the usual port. Studio looks for this line.
- `fn open()`: In its port or, when some other program has it, in any that is free.

## app/fx.rs

Controls of the programs with JavaFX, and with Swing, AWT or SWT, seen from the inside: the agent of `agent/java` says which ones there are and what they have. How
they are looked for and how they are named is decided here, as TestComplete does (measured with its version 15.86).

- `fn tell(rt: &Runtime, request: Vec<Val>) -> Res<Val>`: One request to the agent. While the program is busy, it is repeated.
- `fn inside(rt: &Runtime) -> bool`: Whether the program that is being used is one of these, and is already seen from the inside.
- `fn made(rt: &Runtime, n: u32) -> Made`: What a control is made with: they are not called in the same way, nor have the same classes.
- `fn javafx(rt: &Runtime, n: u32) -> bool`
- `fn swing(rt: &Runtime, n: u32) -> bool`: Whether it is of Swing or AWT.
- `fn swt(rt: &Runtime, n: u32) -> bool`: Whether it is of SWT, whose controls are all windows of Windows.
- `fn own_window(rt: &Runtime, n: u32) -> Res<Option<HWND>>`: The window of one of SWT, for what is asked to Windows.
- `fn native(rt: &Runtime, n: u32) -> Option<Place>`: A control of AWT that Windows draws, as a button or a list: it is used as any other one of Windows.
- `fn key(rt: &Runtime, n: u32, code: usize, text: &str, held: i64) -> Res<()>`: A key of Windows, or a character with its key when it has one, with Shift, Ctrl and Alt (1, 2, 4).
- `struct Node`: One of the tree of the program.

**`Node`**

- `fn read(n: &[Val]) -> Node`: As the agent gives it.
- `fn short(&self) -> &str`
- `fn twin(&self, other: &Node) -> bool`: Whether another one by its side has to be told from it by its position. In SWT it is that of its window among those of the same class, whatever the one of Java is.

**In the file**

- `fn short(class: &str) -> &str`
- `fn trees(rt: &Runtime, question: Vec<Val>) -> Res<[Val; 2]>`: All the windows of the program, asked with `all` or with `look`, and those of Swing and AWT that one of SWT has besides.
- `fn in_windows(rt: &Runtime, [first, second]: &[Val; 2]) -> Vec<Node>`: What `trees` gives, as TestComplete has it. The controls of SWT are windows, in the order of Windows, with the text and the position that Windows gives them, and with the ones that Windows puts inside of some; next to them are the other windows of the program. The position is from 1, among those of the same class of window.
- `fn windows(rt: &Runtime) -> Res<Vec<Place>>`: The windows of the program.
- `fn says(rt: &Runtime, n: u32, name: &str) -> Option<String>`: What tells a control apart, or any other of its properties.
- `fn find(rt: &Runtime, chain: &[&MapNode]) -> Res<Option<Place>>`: Follows a chain of the map from the windows, each one directly inside the one before.
- `fn child(rt: &Runtime, from: Option<u32>, how: &str, a: &[Value]) -> Res<Option<Place>>`: `JavaFXObject('id')` or `JavaFXObject('Button', 'Save', 2)`: class, text and position.
- `fn with_properties(rt: &Runtime, from: Option<u32>, wanted: &[(String, String)], depth: i64) -> Res<Option<Place>>`: First control with those values, for `FindChild`: those that are nearer go first.
- `struct Within`: Where something is in its scene, in the units of JavaFX, and how many pixels of the screen each one is.
- `fn spot(d: &[Val]) -> (Spot, Within)`: The same, of what the agent says.
- `fn describe(rt: &Runtime, n: u32) -> Res<Spot>`
- `fn waits(rt: &Runtime, n: u32) -> bool`: Whether the window of one of Swing or AWT waits for another one that is open.
- `fn exists(rt: &Runtime, n: u32) -> bool`
- `fn is(rt: &Runtime, n: u32, kind: Kind) -> bool`
- `fn hides(rt: &Runtime, n: u32) -> bool`
- `fn focus(rt: &Runtime, n: u32) -> Res<()>`
- `fn mouse(rt: &Runtime, n: u32, at: Option<(i32, i32)>, right: bool, times: i64, shift: i64, by: (i32, i32)) -> Res<()>`: A button at a point of a control, in pixels, as many times; moving it so much before it is released.
- `fn click(rt: &Runtime, n: u32, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()>`
- `fn set_text(rt: &Runtime, n: u32, text: &str) -> Res<()>`
- `fn items(rt: &Runtime, n: u32) -> Res<Vec<String>>`
- `fn checked(rt: &Runtime, n: u32) -> Res<i64>`
- `fn own_button(rt: &Runtime, n: u32) -> Option<String>`: The class of a button of Swing that is of the program, and not one of Java: TestComplete knows a control by what its class is called, and not by what it extends.
- `fn sort_for_log(rt: &Runtime, n: u32) -> &'static str`: What a control of Swing or SWT is called in the log of TestComplete, when it is not only a button.
- `fn tab_is_there(rt: &Runtime, n: u32, wanted: &Value) -> Option<String>`: The name of a tab of Swing or SWT that is asked for when it is the one that is seen.
- `fn choose(rt: &Runtime, n: u32, wanted: &Value, button: [u32; 3], double: bool, shift: i64) -> Res<()>`: Chooses an item by its text or its position. In a list, with a click in its cell, that is what the program may be waiting for; a list that has to be unfolded does not need it.
- `fn whole_table(rt: &Runtime, n: u32) -> Res<(Vec<String>, Vec<Vec<String>>)>`: The header of a table and its rows; a list has only one column.
- `fn cell_of_list(rt: &Runtime, n: u32, row: &Value, wanted: &Value) -> Res<Option<String>>`: What a table has in a column of a row. `None`: it has no columns.
- `fn below(rt: &Runtime, n: u32) -> Res<Vec<Place>>`: Members of TestComplete. `None`: the usual way of doing it is enough. What is directly inside of one.
- `fn member(rt: &Runtime, me: &dyn Object, n: u32, low: &str, a: &[Value]) -> Option<Res<Value>>`
- `fn menu(rt: &Runtime, n: u32, bar: bool) -> Res<Option<Menu>>`: The menu of a bar, or the one that a control unfolds with the other button of the mouse. When one is open, it is that one.
- `fn is_bar(rt: &Runtime, n: u32) -> bool`: Whether the menu of a control is that of a bar. A window of SWT has its own.
- `struct Menu`: A menu of JavaFX or one of its entries, with what TestComplete has in them: `Click`, `Check`, `Count`, `Items`, `Caption`, `SubMenu`…

**`Menu`**

- `fn click(&self, rt: &Runtime, path: &str, state: Option<bool>) -> Res<Value>`: `_File|_New` or `[0]|[1]`. With a state, only when it does not have it.

**In the file**

- `fn depth(a: &[Value]) -> i64`: How deep `FindChild` looks: only the first level, when it is not said.
- `fn property(rt: &Runtime, me: &dyn Object, n: u32, name: &str, a: &[Value]) -> Res<Value>`: Any other member of the object of Java: a method, or a property by its name.
- `fn assign(rt: &Runtime, me: &dyn Object, n: u32, name: &str, new: &Value) -> Res<()>`
- `fn path(rt: &Runtime, n: u32) -> Option<Vec<String>>`: How it is reached from its program, with the names of TestComplete: by its id or, when it has none, by its class and its text; and by its position too, when that is not enough.
- `fn named_in_map(rt: &Runtime, n: &MapNode) -> String`: The same, by what the map says of it.
- `fn quiet(rt: &Runtime)`: The program has attended all that it had pending: some times in a row, because what it does may leave more for later.
- `struct Control(pub u32)`: An object of the program, outside the map: a control, or anything that one of them gives.

## app/fx_look.rs

What the inspector and the recording need of a program with JavaFX, or with Swing, AWT or SWT: its tree with places, its members, and the control that a test would name for
what has been touched. The questions and the answers are those of `inspect.rs`.

- `struct Look<'a>`
- `fn serve(rt: &Runtime, pid: u32) -> Result<bool, String>`

**`Look<'a>`**

- `fn new(rt: &'a Runtime) -> Look<'a>`
- `fn members(&self, o: u32) -> Res<Json>`

## app/given.rs

Values of the controls of Windows that are neither a text nor a list: the number of a counter and the date of a calendar box.

- `fn date(rt: &Runtime, p: Place, time: bool) -> Option<Res<Value>>`: The day of a box, or its time. Without a day it is null, as in TestComplete.
- `fn set_date(rt: &Runtime, p: Place, value: &Value, time: bool) -> Option<Res<()>>`: Puts the day, or the time, and leaves the other one as it was.
- `fn number(rt: &Runtime, p: Place) -> Option<Res<Value>>`: The number of a counter, a bar or anything that has one.
- `fn set_number(rt: &Runtime, p: Place, value: &Value) -> Option<Res<()>>`

## app/hand.rs

The real mouse and keyboard, as a user and TestExecute do. Slower, and nobody else can use the computer
meanwhile. Every action checks before that what it is going to touch belongs to the program.

- `fn real(rt: &Runtime) -> bool`
- `fn available() -> Result<(), String>`: Whether there is a desktop to use: not with the session locked, or in a service.
- `fn front(rt: &Runtime, window: HWND) -> Res<()>`: Brings the program to the front, with that window. Windows only lets it to who has just used the keyboard: a key that does nothing is enough.
- `fn release()`: Releases what a test has left pressed: it would be so for whoever uses the computer after it.
- `fn hold_key(rt: &Runtime, code: u16, up: bool) -> Res<()>`: `Sys.Desktop.KeyDown` and `KeyUp`: whoever is in front gets it.
- `fn hold_button(rt: &Runtime, button: u16, x: i32, y: i32, up: bool) -> Res<()>`: `Sys.Desktop.MouseDown` and `MouseUp`, in a point of the screen.
- `fn holding(shift: i64, act: impl FnOnce() -> Res<()>) -> Res<()>`: Keys held during a click, as the tests give them.
- `fn click(rt: &Runtime, window: HWND, (x, y): (i32, i32), button: [u32; 3], double: bool, shift: i64) -> Res<()>`
- `fn hover(rt: &Runtime, window: HWND, (x, y): (i32, i32)) -> Res<()>`
- `fn drag(rt: &Runtime, window: HWND, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> Res<()>`
- `fn wheel(rt: &Runtime, window: HWND, (x, y): (i32, i32), turns: i64) -> Res<()>`
- `fn press_key(rt: &Runtime, window: HWND, code: usize) -> Res<()>`: Presses and releases a key, with the program in front.
- `fn type_char(rt: &Runtime, window: HWND, c: char) -> Res<()>`: Types a character with the keys that write it in the keyboard of the program. One that it does not have is sent as it is.
- `fn choose(rt: &Runtime, spot: &Spot, i: usize, combo: bool, shift: i64) -> Res<()>`: Chooses an item of a list with the mouse. That of a combo box has to be unfolded before.
- `fn menu(rt: &Runtime, way: &[usize], more: bool) -> Res<()>`: Goes through the menu that is open: the position of an option in each level. The last one may open another.

## app/heal.rs

Self-healing: a control of the map that is not found because the program has changed. The one that looks most like it is used for the rest of the run, and
the log says it. As TestComplete does, it is looked for only next to where it was, and among those of its class and its kind. TestComplete chooses with the
picture that the map keeps. Here the texts by which it was recognised go first, and the picture decides when they do not. In doubt, nothing is chosen: the step fails, as without it.

- `type Healed = HashMap<usize, Rc<MapNode>>`: The nodes of the map that are recognised in another way, only during this run.
- `fn chain<'a>(rt: &'a Runtime, healed: &'a Healed, at: &[usize]) -> Option<Vec<&'a MapNode>>`: The chain of the map with those that have changed, when there is any.
- `fn instead(rt: &Runtime, alias: &Alias) -> Res<Option<Place>>`: Called when the wait for a control of the map is over. The one that takes its place, if there is one that is clearly it.

## app/looking.rs

`FindAll`, `FindAllChildren`, `FindEx`, `FindChildEx` and `WaitChild`, of any object; and what `Sys.Desktop` says of the windows that there are.

- `fn looked(rt: &Runtime, low: &str, a: &[Value], itself: impl Fn() -> Option<Rc<dyn Object>>, below: impl Fn() -> Res<Vec<Rc<dyn Object>>>) -> Option<Res<Value>>`: What an object answers to them: itself, when it is looked for too, and how what is inside of it is got.
- `fn window_numbered(handle: &Value) -> Res<Value>`: The window of that number, of any program.
- `fn desktop(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `Sys.Desktop.…`, besides its size, where the mouse is and its picture.

## app/seen.rs

Controls of the programs that are not of Delphi, through UI Automation, the accessibility of Windows: any program says there which
buttons, texts and lists it has, and lets them be used without the mouse. Fewer things than an agent inside, but the same ones for all.

- `const NO_ANSWER: &str`: How an error begins when UI Automation, or the program, has failed: it does not say whether there is something.
- `fn forget_refused(rt: &Runtime)`: From now on, only what UI Automation answers to what comes next counts.
- `fn refused(rt: &Runtime) -> Option<String>`: Why what has just been looked for may be there without having been found.
- `static FAILS: Cell<u32>`: How many times more it fails, as it does by itself now and then.
- `fn element(rt: &Runtime, n: u32) -> Res<Element>`
- `fn sort(e: &Element) -> String`
- `fn pattern<T: Interface>(e: &Element, id: UIA_PATTERN_ID) -> Option<T>`
- `struct Kinds`: The types of what has been read of a program, as long as that is used: what is read again is asked again.
- `fn not_told(rt: &Runtime, path: &[&MapNode])`: The log says, once for each one, that a control of the map cannot be found here by what the map says of it.
- `fn loose(chain: &[&MapNode]) -> Vec<bool>`: Which levels of a chain do not have to be found. The accessibility does not show the panels of WPF, and a level may be told by something that is not known here: one that is only told by its type is left out then, with what contains it up to the last window. The last one is what is looked for.
- `fn told_windows(rt: &Runtime, n: &MapNode) -> Res<Vec<HWND>>`: The windows of the program that are as the map says of one of WPF without its class: its title and the type of what it shows, that is asked from inside. When the type cannot be known, its title has to be enough.
- `fn find(rt: &Runtime, window: Option<HWND>, chain: &[&MapNode], outside: &[&MapNode]) -> Res<Option<Place>>`: Follows a chain of controls, each one inside the one before at any depth, from a window or from all those of the program. `outside` are those that contain the first one and cannot be told: they are left out.
- `fn of_window(rt: &Runtime, h: HWND) -> Option<Place>`
- `fn children(rt: &Runtime, n: u32) -> Res<Vec<Place>>`: What is directly inside of one.
- `fn searched(rt: &Runtime, n: u32) -> Res<Vec<Place>>`: What is looked at by `FindAll` and the others inside of a control: what the accessibility gives and, in WinForms, those that are not shown, each one in its place. TestComplete gives them too.
- `fn all_children(rt: &Runtime, n: u32) -> Res<Vec<Place>>`: The same as `Child` counts them in TestComplete: in WinForms the windows that are directly inside, in their order, also those that are not shown. What has no window, as the title bar, a cell or an item, is not an object there.
- `fn child(rt: &Runtime, from: Option<Place>, how: &str, a: &[Value]) -> Res<Option<Place>>`: A control by one of its texts, for the scripts: `UIAObject('Save')`, `WinFormsObject('save')`. One of WinForms without a name, by its class, its caption and which one of those it is: `WinFormsObject('TabPage', 'Lines', 2)`.
- `fn with_properties(rt: &Runtime, from: Option<Place>, wanted: &[(String, String)]) -> Res<Option<Place>>`: First control with that value in a property, for `FindChild`. It is not waited for, but the program is, when it does not answer.
- `fn says(rt: &Runtime, n: u32, name: &str) -> Option<String>`: The same, of one that has been found.
- `fn describe(rt: &Runtime, n: u32) -> Res<Spot>`
- `fn exists(rt: &Runtime, n: u32) -> bool`
- `fn is(rt: &Runtime, n: u32, kind: Kind) -> bool`
- `fn hides(rt: &Runtime, n: u32) -> bool`
- `fn focus(rt: &Runtime, n: u32) -> Res<()>`
- `fn click(rt: &Runtime, n: u32, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()>`
- `fn written_in(e: &Element) -> String`: What is written in it or, when nothing can be, what it says.
- `fn set_text(rt: &Runtime, n: u32, new: &str) -> Res<bool>`: False when it does not let its text be changed at once: it has to be typed.
- `fn own_window(rt: &Runtime, n: u32) -> Res<Option<HWND>>`: The window that a control is, when it is one.
- `fn items(rt: &Runtime, n: u32) -> Res<Vec<String>>`
- `fn choose(rt: &Runtime, n: u32, wanted: &Value, shift: i64, double: bool) -> Res<()>`: Chooses an item by its text or its position. In a tree and in a menu, the path to it: `|File|Open`.
- `struct Strip(u32, &'static str, Rc<dyn Object>)`: The menu of a form of WinForms, `StripMainMenu`, and that of a `Menu` of WPF, `WPFMenu`: as TestComplete reaches them. With whose it is.
- `fn menu(rt: &Runtime, owner: Rc<dyn Object>, n: u32, wpf: bool) -> Res<Option<Strip>>`
- `fn checked(rt: &Runtime, n: u32) -> Res<i64>`
- `fn texts(s: &Seen, e: &Element) -> (Vec<String>, Vec<Vec<String>>)`: What a grid has, or a list, in one column: its header and its rows.
- `fn cell_of(s: &Seen, grid: &Element, cell: &Element) -> Option<(i64, i64)>`: Row and column of a cell of a grid.
- `fn chosen_text(e: &Element) -> Option<String>`
- `fn usual_members(sort: &str) -> Vec<&'static str>`: What a test can use of each kind of control, with the names of TestComplete, for the inspector.
- `fn usual_value(s: &Seen, e: &Element, name: &str) -> Option<String>`: The value of one of them, for the inspector: without unfolding anything.
- `fn cell_of_list(rt: &Runtime, n: u32, row: &Value, column: &Value) -> Res<Option<String>>`: What a list with columns has in one of them. `None`: it has no columns.
- `fn whole_table(rt: &Runtime, n: u32) -> Res<(Vec<String>, Vec<Vec<String>>)>`: A grid or a list, to compare it with a stored table.
- `fn member(rt: &Runtime, n: u32, low: &str, a: &[Value]) -> Option<Res<Value>>`: Members of TestComplete and of the accessibility itself. `None`: the usual way of doing it is enough.
- `fn identifier_of(name: &str, id: &str, sort: &str) -> String`
- `fn property(rt: &Runtime, me: &dyn Object, n: u32, name: &str, a: &[Value]) -> Res<Value>`: Any other property that the accessibility knows, with its type.
- `fn whole_window(rt: &Runtime, n: u32) -> Option<HWND>`: The window of something that is one by itself, and not a control: what can be made as big as the screen.
- `fn named_child(rt: &Runtime, n: u32, name: &str) -> Res<Option<Value>>`: What is directly inside of one of WinForms with that name, that its program gives it: `Form.save`. Capitals do not matter, and it is not looked for deeper.
- `fn of_peer(rt: &Runtime, window: isize, itself: bool, peers: &[i32]) -> Res<Option<u32>>`: The one that the accessibility calls so, in a window of WPF, or the window itself. Nothing when it does not have it.
- `fn child_object(rt: &Runtime, from: Option<Place>, how: &str, a: &[Value]) -> Res<Option<Value>>`: A control by what a script calls it, with what the accessibility does not show when it is of WPF.
- `fn named_form(rt: &Runtime, name: &str) -> Res<Option<Place>>`: A form of WinForms of the program, by its name: `Process.MainForm`.
- `fn is_written(rt: &Runtime, n: u32) -> bool`: Whether something can be written in it from outside. The text of a label only changes from inside.
- `fn of_net(rt: &Runtime, n: u32) -> Res<Option<Rc<dyn Object>>>`: The control as its program has it, when it is of .NET: all that it has, and not only what the accessibility tells. An entry of a menu of WinForms, that is not a control, has none.
- `fn given(rt: &Runtime, e: &Element) -> Res<u32>`: The number of an element that comes from somewhere else.
- `fn written_in_net(rt: &Runtime, n: u32) -> Option<String>`: How TestComplete writes a control of WinForms or of WPF: by the name that its program gives it or, without one, by its class and its text. The text of a box is not part of its name, as it changes. Nothing when it is not one of them.
- `fn path_in_net(rt: &Runtime, n: u32) -> Option<String>`: The same, from the window that contains it.
- `fn marked(rt: &Runtime, n: u32) -> Res<Option<String>>`: What is marked in a text box. Nothing when it does not say it.
- `fn path(rt: &Runtime, n: u32) -> Option<Vec<String>>`: How it is reached from the window that contains it, for the log.
- `struct Control(pub u32)`: A control reached from another one, outside the map.
- `fn chord(window: HWND, code: usize, held: i64)`: Presses a key with others held (1 Shift, 2 Ctrl, 4 Alt), in a program without an agent. A key that is sent does not say which ones are held: the program asks its own keyboard, that here is shared with it for a moment. The real one is not touched.
- `fn quiet(rt: &Runtime)`: The program has attended all that it had pending: its windows answer, some times in a row.
- `fn attended(pid: u32, times: u32, most: Duration)`: Waits until the windows of a program have answered so many times in a row, but not longer than that. While it does what it was asked, they do not.

## app/vcl.rs

What is only of programs made with Delphi (VCL): names of its classes, grids, tabs, boxes and menus.

- `fn class(k: Kind) -> &'static str`: Class from which all the controls of a kind come.
- `const TCM_GETITEMRECT: u32`
- `fn click_tab(rt: &Runtime, p: Place, wanted: &Value) -> Res<()>`
- `fn origin(rt: &Runtime, o: u32) -> Res<(i64, i64)>`: First row and column that count. For TestComplete, the fixed ones (headers) do not: row 0 is the first one with data. `Cells`, which is Delphi's, does count them.
- `fn row_count(rt: &Runtime, o: u32) -> Res<i64>`
- `fn click_cell(rt: &Runtime, p: Place, row: Option<&Value>, column: &Value, double: bool, shift: i64) -> Res<()>`: Grid cells are given as (row, column); the column may be its header text. A click on a header has no row.
- `fn checked(rt: &Runtime, p: Place) -> Res<i64>`
- `fn popup_menu(rt: &Runtime, place: Place) -> Res<Option<Menu>>`: Popup menu of a control, for TestComplete: the one that is open and, if none is, its own or that of its containers.
- `fn menu_text(caption: &str) -> String`: Text of a menu item as it is read: `&` only marks its key.
- `struct Menu(u32)`: Menu item of the program, that is also the menu it unfolds.

**`Menu`**

- `fn of(items: u32) -> Menu`
- `fn click(&self, rt: &Runtime, path: &str) -> Res<Value>`: `A|B|C`: finds the item and runs it, with the menu already closed.

**In the file**

- `struct WholeControl`: A grid or a list, as `inspect` gives it and as it is kept with the errors of the tables.

**`WholeControl`**

- `fn json(&self) -> serde_json::Value`

**In the file**

- `fn whole_control(rt: &Runtime, o: &Rc<dyn Object>) -> Res<WholeControl>`
- `fn control_rows(rt: &Runtime, o: &Rc<dyn Object>, columns: usize) -> Res<Vec<Vec<String>>>`: Contents of a list or grid as text, to compare with a stored table.

## app/win.rs

Windows, messages and menus: the same for any program.

- `fn hwnd(h: isize) -> HWND`
- `fn window_text(h: HWND) -> String`
- `fn send(h: HWND, msg: u32, w: usize, l: isize) -> usize`: Sends a message and waits for its answer. The program may take its time in a slow computer, and a message that is not waited for is lost without anybody knowing.
- `fn written(h: HWND) -> String`: What a box has written. The text of a window of another program does not tell it.
- `fn window_class(h: HWND) -> String`
- `fn windows_of(rt: &Runtime, parent: Option<HWND>) -> Vec<HWND>`: Windows of the program under test: all its top-level ones, or those inside another.
- `fn process_of(window: HWND) -> u32`
- `fn windows_of_process(pid: u32) -> Vec<HWND>`: The top-level windows of a process that are shown.
- `fn menu_on_screen(pid: u32) -> Option<(i32, i32)>`: The middle of the first menu that a program has unfolded, if there is one.
- `fn loose_windows(pid: u32) -> Vec<HWND>`: Those that no other one of its program that is shown owns.
- `fn main_window(pid: u32) -> Option<HWND>`: The window that closes a program when it is closed: the first one that is seen and that no other one owns. In Delphi it is usually that of `TApplication`, that has no size and passes it to the main form; when it is hidden, it is the owner of the others.

## app/wpf.rs

What a window of WPF has, as its program sees it: the accessibility does not show its panels, and TestComplete does. Each thing is asked from inside (`nodes`, in
`agent/net/Door.cs`), with what contains it, its place among those of its type and its text.

- `struct Node`: One thing of a window.
- `fn nodes(rt: &Runtime) -> Res<Vec<Node>>`: All of them, of all the windows of the program, each one before what it has.

**`Node`**

- `fn written(&self) -> String`: `WPFObject("save")`, or its class, its text and its place, also when it is the only one.

**In the file**

- `fn called(rt: &Runtime) -> Res<Vec<(Vec<i32>, String)>>`: How TestComplete calls each one that the accessibility has, with what it calls it by.
- `enum From`: Where something is looked for.
- `fn child(rt: &Runtime, from: From, a: &[Value]) -> Res<Option<Value>>`: `WPFObject('StackPanel', '', 1)`, `WPFObject('left')`, `WPFObject('HwndSource: MainForm')`: what is nearer goes first, and of those, the first one.
- `fn named(rt: &Runtime, from: From, name: &str) -> Res<Option<Value>>`: What is directly inside with that name, `Form.save`. Capitals do not matter.
- `fn path(rt: &Runtime, n: u32) -> Option<Vec<String>>`: How TestComplete reaches a control from the process, each part as it writes it. Nothing for what comes from a template, that is not an object there.
- `struct Inner`: A panel, or anything else that the accessibility does not show. It is not clicked nor typed in: it has what its program gives it and what it contains.

**`Inner`**

- `fn from(&self) -> From`

**In the file**

- `fn again(rt: &Runtime, id: i32, window: isize, name: &str, a: &[Value]) -> Res<Value>`: One of them, asked for something again.

## app.rs

The program as seen by the tests: mapped objects, their TestComplete members (`wText`, `ClickItem`...)
and the own members of each control. What depends on Windows is in `win.rs`; what depends on how the
program is made, in `vcl.rs` (Delphi). Another kind of program needs its own file like that one, another
`Place` and, if it is not enough with what Windows tells, its own agent.

- `fn trouble(t: Trouble) -> Flow`
- `fn ask(rt: &Runtime, request: Vec<Val>) -> Res<Val>`: One request; while the program is busy it is repeated.
- `fn to_value(v: Val) -> Value`
- `fn get_value(rt: &Runtime, o: u32, name: &str) -> Res<Value>`: Property of an object, for who looks at it from outside of a test.
- `fn get_with(rt: &Runtime, o: u32, name: &str, args: &[Value]) -> Res<Value>`
- `fn get_text(rt: &Runtime, o: u32, name: &str) -> Option<String>`
- `fn calm(rt: &Runtime, most: Duration)`: Waits until the program is idle, but not for long.
- `fn sort_of(rt: &Runtime, o: u32) -> &'static str`: How a control is used.
- `fn finish(rt: &Runtime)`: Waits for the step before, if nobody did.
- `fn attempt<T>(done: Res<T>, limit: Instant) -> Res<Option<T>>`: What an attempt has given, or nothing when it has to be made again: that is not that there is nothing. That the program does not answer is not an answer while there is time to ask again: what reads its controls fails now and then for a moment.
- `fn pause()`: Pause between two looks at the program.
- `fn own_folders(rt: &Runtime) -> Vec<PathBuf>`: Folders of the programs that the project tests.
- `fn numbered(o: u32) -> Rc<dyn Object>`: Object of the program by its number, to use it as from a script.
- `fn native(v: Value) -> Option<u32>`
- `fn click_menu(rt: &Runtime, o: &Rc<dyn Object>, args: &[Value]) -> Res<Value>`: `PopupMenu.Click('A|B|C')` of a control.
- `struct Region`: Part of a control: `Regions.CreateRegionInfo(control, x, y, width, height, mouse)`.
- `fn log_picture(rt: &Runtime, what: &Value, text: String, detail: String) -> Res<Value>`: `Log.Picture`: what is given may be a picture, or something that can be seen.
- `fn seen(rt: &Runtime, o: &Rc<dyn Object>) -> Res<crate::screen::Picture>`: What is seen of a control, or of all the screens.
- `fn picture_of(rt: &Runtime, o: &Rc<dyn Object>) -> Res<crate::screen::Picture>`: How a control, or a part of it, is seen now.
- `fn contents(rt: &Runtime, o: &Rc<dyn Object>) -> Value`: What a control says when it is used as a value: its text, or its items separated by '|'. Nothing when it does not exist.
- `struct AliasRoot`: `Aliases`.
- `struct Alias(usize, String)`: Object of the name map. It is looked for again each time it is used.

**`Alias`**

- `fn real(rt: &Runtime, node: usize) -> Alias`: An object by its real name, `NameMapping.Sys`, instead of by its alias.

**In the file**

- `fn is_found_by(rt: &Runtime, chain: &[(String, String)], object: u32) -> bool`: Whether looking for a control by these classes and names, as the map would, gives that same one. What has no name is not in the map.
- `struct Native(u32)`: Object of the program reached through another one, outside the map.
- `fn missing(what: impl Into<String>) -> Value`
- `fn picture_of_one_to_come(rt: &Runtime, program: &str, name: &str) -> String`: Why there is no picture of a control that was not in its program when it was looked for.
- `fn of_program(o: &dyn Object) -> bool`: Whether an object is a program or something of one.
- `fn is_process(o: &dyn Object) -> bool`
- `fn that_process(o: &dyn Object) -> Option<Value>`: A process that is open, as that very one and no other with its name.
- `fn is_missing(o: &dyn Object) -> bool`: What something that looks for objects gives when there is none.
- `fn children_of(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<Rc<dyn Object>>>`: What is inside of an object, as `Child` counts it.
- `fn inside(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<Rc<dyn Object>>>`: The same, of any object: the programs that are open, for `Sys`.
- `fn supports(rt: &Runtime, o: &Rc<dyn Object>, name: &str) -> Res<bool>`: Whether an object has a property or a method, without doing it. One that does not exist has them all, as in TestComplete.
- `fn members(rt: &Runtime, o: &Rc<dyn Object>) -> Res<serde_json::Value>`: What a control has, as the inspector shows it.
- `fn own_members(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<serde_json::Value>>`: The same, with nothing for what has no members of its own.
- `fn is_net(rt: &Runtime, o: &Rc<dyn Object>) -> bool`: Whether it is a control of WinForms or of WPF.
- `fn sort_for_store(rt: &Runtime, o: &Rc<dyn Object>) -> &'static str`: `objectType`, as TestComplete numbers it: 2 is a button, a check box or a radio button, 3 a text box, and 1 any other one.
- `fn own_in_net(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Option<Rc<dyn Object>>>`: A control of .NET as its program has it. Nothing when it is not of .NET.
- `fn written_path(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String>`: `FullName`, as TestComplete writes it.
- `fn is_mapped(o: &dyn Object) -> bool`: Whether it is reached by a name of the map.
- `fn written_name(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String>`: How TestComplete writes the name of a control from the one that contains it, `WinFormsObject("save")`. In one of .NET without a name, by its class and its text.
- `fn made_of_element(rt: &Runtime, e: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> Res<Rc<dyn Object>>`: A control that the inspector knows through UI Automation.
- `fn does_something(name: &str) -> bool`: Whether using a name does something in the program, instead of reading it.
- `fn arrived(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Rc<dyn Object>>`: Something that may still come, once it is there; any other object, as it is.
- `fn note_held(rt: &Runtime)`: Writes down what the program wanted to open with other programs, when it is not left to.
- `fn close_leftovers(rt: &Runtime)`: Closes the windows that a failed test left waiting for an answer, so that the next one does not fail because of them. Only those: when nothing blocks the first window, it does nothing.
- `fn act(rt: &Runtime, o: &Rc<dyn Object>, method: &str, args: &[Value]) -> Res<Value>`: Action of a keyword test: a method call, or an assignment when it names a property.
- `fn awaited_member(rt: &Runtime, o: &Rc<dyn Object>, name: &str, a: &[Value]) -> Res<Option<Value>>`: What a script or a step gets with a name that an object does not have, `Form.save`. In .NET it may be something directly inside with that name, and in any program it is waited for as any other object, as TestComplete does: the window or the control may not be there yet. Only for who writes that name, and not when properties are read or looked for.
- `fn has_members(o: &dyn Object) -> bool`: Whether what an object does not have is said as of a program: also a panel of WPF.
- `fn read_property(rt: &Runtime, o: &Rc<dyn Object>, property: &str) -> Res<Value>`: Property given as text in a checkpoint: `Caption`, `Cells[0, 1]`, `Items.Count`.
- `fn note(rt: &Runtime, me: &dyn Object, place: Option<Placed>, name: &str, a: &[Value])`: Writes it down with its picture, when they are wanted for each step.
- `struct Placed(Place)`: Where an object is, for the log.
- `fn shown(rt: &Runtime, me: &dyn Object) -> String`: How an object is called in the log: by its alias or, without one, by how it is reached. Never by its number, that changes in each run.
- `fn find_object(rt: &Runtime, parent: &Rc<dyn Object>, wanted: &[(String, String)]) -> Res<Rc<dyn Object>>`: What the step "Find Object" looks for, waiting for it as for any other object.
- `fn is_nowhere(o: &dyn Object) -> bool`: Whether it is an object of a program that was looked for and is not there.
- `fn process_missing(rt: &Runtime, o: &Rc<dyn Object>) -> Res<bool>`: Whether an object is a process that does not come, after waiting for it as for any other object.
- `struct Process`: A process of this session: the first one with that name or, when it was looked for, that very one.
- `const OF_PROCESS: [&str; 57]`: What a process can do here.
- `fn act_process(rt: &Runtime, name: &str, index: usize, method: &str, a: &[Value]) -> Res<Value>`: A step on a process: the one of that number, from 1, among those of the same program.
- `fn what_is_at(rt: &Runtime, o: &Rc<dyn Object>, x: i32, y: i32) -> Res<Option<(Rc<dyn Object>, i32, i32)>>`: The control with a window of its own that is in a point of another one, and that point in it. The real mouse finds it by itself; a message only gets to the one it is sent to.
- `fn windows_in_use(rt: &Runtime) -> Vec<Rc<dyn Object>>`: The windows of the program that can be used, the one in front first.
- `fn scale_of(rt: &Runtime, o: &Rc<dyn Object>, (width, height): (usize, usize)) -> (f64, f64)`: What to multiply the pixels of the picture of a control by, to have its measures: a program that adapts itself to the scale of the screen has more pixels.
- `fn dpi_of(rt: &Runtime, o: &Rc<dyn Object>) -> u32`: The dots per inch of the window of a control, that say its scale: 96, 100 %.
- `fn act_on_screen(rt: &Runtime, low: &str, (x, y): (i32, i32)) -> Res<()>`: Something with the mouse in a point of the whole screen, in its pixels. There is no control to send it to: only the real mouse does it.
- `fn keys_to_focus(rt: &Runtime, text: &str) -> Res<()>`: Writes in what has the keyboard of the window in use.
- `fn sys(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`
- `fn release_held()`: What a test has left pressed of the real keyboard and mouse.
- `fn windows_of_number(pid: u32) -> Vec<HWND>`
- `fn is_open(rt: &Runtime, name: &str) -> bool`: Whether some copy of a program of the project is open.
- `fn end_tested_app(rt: &Runtime, name: &str, how: &str, a: &[Value]) -> Res<Value>`: Closes all the copies of a program of the project, or ends them.
- `fn missing_copies(open: usize, wanted: i64, more: bool) -> i64`: How many copies of a program have to be opened, when there are some already: as TestComplete, those that are missing, or all of them if it is told so.
- `fn run_tested_app(rt: &Runtime, name: &str, count: Option<i64>, more: bool) -> Res<Value>`: Opens a program of the project, whatever it is, and gives the process of the last one. Without a number, as many as its list says; those that are already open count, unless `more`.
- `fn tree(agent: &mut Agent, hidden: bool) -> Result<(), String>`: Forms and controls of a program already open, as the agent sees them.

## aq.rs

Files, folders and the rest of the helpers of TestComplete whose name begins with `aq`, as its documentation says that they work. Those that
change the computer are left out on purpose: its clock, its language, starting it again.

- `fn has(object: &str, member: &str) -> Option<bool>`: Whether one of those objects has a member. Nothing for the other objects.
- `fn local_date(t: FILETIME) -> f64`: A time of Windows, in that of here, with the difference that there is today, also for one of summer: as TestComplete says it.
- `const ANSI: i64`
- `const UNICODE: i64`
- `const UTF8: i64`
- `fn from_ansi(bytes: &[u8]) -> String`: A text in the western code page of Windows.
- `fn encoded(text: &str, coding: i64) -> Vec<u8>`
- `fn read(path: &Path) -> Res<String>`
- `fn file(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`: `aqFile`
- `fn file_system(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`: `aqFileSystem`
- `fn other(rt: &Runtime, object: &str, name: &str, a: &[Value]) -> Option<Res<Value>>`: `aqEnvironment`, `aqUtils`, `aqPerformance` and `aqTestCase`.
- `fn object(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`: `aqObject`, except for its checks.

## atl.rs

The regular expressions of `aqString.StrMatches`, that are not those of the rest: they are of `CAtlRegExp`, a library of Microsoft. `\c` is a letter, `{}` groups and does not repeat, and `!`
says what must not go after. They are written again as those of here.

- `fn matches(expression: &str, text: &str) -> Result<Option<bool>, String>`: Whether an expression is in some part of a text. Nothing when it is not right, that is an error for the log and not for the script; it is one for the script when it is too much for what there is here.

## backtrack.rs

Regular expressions that point back to a part of what they have found, `(\w)\1`. The library that looks for the others does not have them, as they may take for ever; this one goes step by step,
and only looks for these, and for what does not have to go after, `(?!x)`, that only `atl` writes. It is given the expression as that library writes them: each class of letters is still of the library.

- `struct Expression`
- `const DEEPEST: usize`: How many groups can be one inside of another: the library has its own limit too.
- `fn points_back(text: &str) -> bool`: Whether an expression has any.

**`Expression`**

- `fn new(text: &str, on: &dyn Fn(char) -> bool) -> Option<Expression>`
- `fn find(&self, text: &str, from: usize) -> Result<Option<Places>, String>`: The parts of the first one that there is from a place, in bytes. When it would take for ever it is an error: it is not known whether it is there.

## binary.rs

`aqFile.OpenBinaryFile`, and what a file says of its version and of who has signed it, as TestComplete gives them.

- `fn open(rt: &Runtime, path: &str, access: i64, over: bool) -> Res<Value>`: `access`: 10 to write, 11 to read and 12 for both. One that is open to be written can be read too.
- `struct Version`: `FileInfo.VersionInfo`: what the resources of a file say. One without them has nothing.
- `fn version(path: &Path) -> Value`
- `fn certificate(path: &Path) -> Value`

## chakra.rs

The scripts of JavaScript, with the engine that Windows has for the programs that want one: Chakra. It has what JavaScript had in 2017, as the one of
TestComplete. All the units of a project are in the same engine, so what one gives to another is as if it were of its own.

- `struct Chakra`
- `fn call(rt: &Runtime, routine: &Routine, args: &[Value]) -> Res<Value>`: Runs a routine of a unit of JavaScript.
- `fn eval(rt: &Runtime, text: &str) -> Res<Value>`: What some code of a keyword test gives. It sees all the units of the project by their names.
- `fn answers(rt: &Runtime, unit: &str) -> Res<Value>`: The functions of a unit that answer steps, after those of the units before it.
- `fn answer(rt: &Runtime, number: usize, args: &[Value]) -> Res<Value>`
- `fn variable(rt: &Runtime, unit: &str, name: &str, value: Option<&Value>) -> Res<Value>`: A variable of a unit, or another value for it.
- `fn syntax(text: &str) -> Option<(u32, String)>`: What a script has that this engine does not understand, with its line. Nothing of it runs.
- `fn place_of(line: &str) -> Option<(String, u32)>`: `at name (Unit:3:5)`, a line of the stack of an error: the unit and its line.
- `fn stack(rt: &Runtime) -> Vec<(String, u32, String)>`: The functions in progress, from the last one: their unit, their line and their name, or nothing when they have none.
- `fn for_script(rt: &Runtime, v: &Value) -> Option<VARIANT>`: A list, a date or an object for the script that is running, that would not understand one of Windows.

## check.rs

Static check: reads everything a suite uses and lists what this runner would not know how to do.

- `fn run(files: &[PathBuf]) -> Result<bool, String>`
- `fn findings(files: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), String>`: The problems and the warnings.

## classes.rs

`JavaClasses`: the classes of Java that the project has chosen in its page `Java Bridge`. They are in a Java of its own, with `agent/java/Classes.java`, that the runner opens the first time
that a script asks for one. What is asked is in `net.rs`, as for `dotNET`; here is that program.

- `struct Link`: That Java, open.

**`Link`**

- `fn ask(&mut self, rt: Option<&Runtime>, request: &Val) -> Res<Val>`

**In the file**

- `fn call(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value>`: `JavaClasses.java_util`. The text of a PDF is read also without Java, with the classes of PDFBox that do it: when they cannot be reached, they are those of `pdf.rs`.
- `fn close()`: Ends it, that has its files open.
- `fn root(rt: &Runtime) -> Res<(Rc<RefCell<Link>>, i32)>`: All of them, for who asks for its members.

## clipboard.rs

`Sys.Clipboard`: a text, or a picture.

- `enum Content`
- `fn read() -> Result<Content, String>`
- `fn write(what: &Content) -> Result<(), String>`

## clr.rs

Gets into a program of .NET that is open, to see its controls from inside: their properties and methods, and not only what the accessibility tells. The machine of .NET can be
asked to load a library and to call something of it, by who is inside of the program: it is called from a thread that is started there, and nothing else is put in it. What it
loads is `net.dll`, that of `dotNET`, whose `Door` answers by a pipe. It works with the .NET Framework 4 and with the modern .NET, in 32 and in 64 bits.

- `struct Link(File)`: A connection with what has been loaded. When it is dropped, who answers ends too.

**`Link`**

- `fn open(process: HANDLE, pid: u32, small: bool) -> Result<Link, Trouble>`: `Busy` when .NET is still starting.
- `fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble>`

## com.rs

COM automation objects (ADO), called by name like scripts do.

- `const OF_SCRIPT: &str`: The name of what a script gives, that has none.
- `struct ComObject`
- `fn to_variant(v: &Value) -> VARIANT`
- `fn from_variant(v: &VARIANT, name: &str) -> Value`
- `fn amount(n: f64) -> Option<VARIANT>`: A number as an amount of money.
- `fn of_list(all: &[Value]) -> VARIANT`: A list for a script or for an object of Windows.
- `struct Table(pub VARIANT)`: A list of several dimensions, as the one of `GetRows`: it only goes from one side to the other, or gives one of its values.

**`Table`**

- `fn new(sides: &[(i64, i64)]) -> Res<Table>`: An empty one, with the first and the last place of each side.
- `fn side(&self, which: i64) -> Res<(i64, i64)>`: The first and the last place of a side, that begin at 1.
- `fn with(&self, args: &[Value], v: &Value) -> Res<Table>`: Another one with that value: whoever had the same one keeps its own, as with a list.
- `fn put(&self, args: &[Value], v: &Value) -> Res<()>`: Writes a value in it: for a table that nobody else has. A copy for each one would take minutes to fill a big one.

**`ComObject`**

- `fn new(disp: IDispatch, name: &str) -> ComObject`
- `fn create(prog_id: &str) -> Res<ComObject>`
- `fn run(&self, name: &str, args: &[Value], by_ref: &[bool]) -> Res<(Value, Vec<Value>)>`: A routine of a script: it only answers to a call. Those that are given by reference come back with what they have at the end.
- `fn of_script(&self) -> bool`
- `fn items(&self) -> Option<Vec<Value>>`: What a list of JavaScript or of JScript has, that comes as an object of its engine.
- `fn apply(&self, args: &[Value]) -> Res<Value>`: A function that a script gives.
- `fn get(&self, name: &str, args: &[Value]) -> Res<Value>`
- `fn put(&self, name: &str, args: &[Value], v: &Value) -> Res<()>`

**In the file**

- `fn each(o: &Rc<dyn Object>) -> Option<Res<Vec<Value>>>`: What a collection of Windows has, one after another. Nothing when it is not an object of Windows.
- `fn check(rt: &Runtime, name: &str, v: &Value) -> Res<()>`: When only this computer is to be reached, every connection string is checked before ADO sees it.
- `fn put(source: &str, rows: Rows)`: From now on, those of a source are these.
- `fn rows(source: &str) -> Option<Rows>`
- `fn rows(rt: &Runtime, connection: &str, source: &str, table: bool) -> Res<(Vec<String>, Vec<Vec<Value>>)>`: All the rows of a table or of a query, with the names of their columns: what a variable with data goes through.
- `fn first_rows(rt: &Runtime, connection: &str, source: &str, table: bool, most: usize) -> Res<(Vec<String>, Vec<Vec<Value>>)>`: Only so many of them.

## compat.rs

```text
Command line of TestExecute, for whoever launches the suites with it:
  runner suite.pjs /run /exit /project:P /test:"Grupo|Test" /ExportLog:x.tclogx /ErrorLog:x.txt
The options of this program, such as `--results`, can be added.
Ends with its codes: 0 right, 1 with warnings, 2 with errors, 3 could not run, 4 cut by /Timeout.
```

- `struct Order`
- `fn is_order(args: &[String]) -> bool`
- `fn translate(args: &[String]) -> Result<Order, String>`

## data.rs

Data for the tests: `DDT`, that goes through the rows of a sheet or of a CSV file, and the variables that are a table.

- `struct DataVariable`: A variable of the type `DB Table`: the rows of a file, that is read when they are needed.

**`DataVariable`**

- `fn new(name: &str, from: openguitest_formats::keyword::Data) -> DataVariable`
- `fn known(&self) -> bool`: Whether it is known where its rows are and how to take them.

**In the file**

- `struct Driver`: What `DDT` gives: it goes from one row to the next.
- `fn ddt(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `DDT`.
- `fn begun(v: &Value) -> Value`: The value with which a variable of a test begins. A table is its own in each run, and in its first row: what a script changes in it, and where it has got to, is not there in the next one. The rows that come from somewhere else are not asked for again.
- `fn original(v: &Value) -> Value`: The value that a variable has in its file, whatever a script has changed in it.
- `struct TableVariable`: A variable of the type `Table`: with the rows that it has in its file, or empty, for the script to fill it.

**`TableVariable`**

- `fn wrong(&self) -> Option<&str>`: Why it cannot be used, for `check`.
- `fn with(name: &str, inside: &openguitest_formats::keyword::Inside) -> TableVariable`: With the rows that its file has.

## databases.rs

`Database Table Checkpoint` and `DBTables`: the rows of a database with those that are kept. How they are is in `dbtable`, of `formats`; the data come through ADO.

- `fn check(rt: &Runtime, name: &str) -> Res<bool>`: Whether the database still has what is kept. What is not the same is said in one error.
- `fn table(rt: &Runtime, name: &str) -> Option<Res<Value>>`: `DBTables.Name`.
- `fn read_again() -> Result<bool, String>`: `runner rows`: reads the data of a database again, for Studio. The table comes through the standard input, as its file has it, because its connection may have a password; the new one goes to the standard output.

## dataset.rs

`ADO.CreateADOQuery`, `CreateADODataSet`, `CreateADOTable`, `CreateADOStoredProc`, `CreateADOCommand` and `CreateADOConnection`: those of TestComplete, that are the ones of
Delphi, over the ADO of Windows. A set of data is always in one of its rows: past the last one it stays there, and says that it is the end.

- `enum Kind`
- `struct Dataset(Rc<Data>)`
- `fn connect(rt: &Runtime, connection: &str) -> Res<ComObject>`: Opens a connection, when it can be reached.

**`Dataset`**

- `fn new(kind: Kind) -> Dataset`

**In the file**

- `struct Connection`: `ADO.CreateADOConnection`. Its window of the user and the password is never opened: nobody would answer it.

**`Connection`**

- `fn new() -> Res<Connection>`

## dates.rs

OLE dates: days since 1899-12-30. Before that day the whole part is negative and the time still goes forward: -1.25 is the 29th at 6:00.

- `struct Parts`
- `fn encode(p: Parts) -> f64`
- `fn passed(date: f64) -> f64`: How many days there are from the first one, to add and to compare.
- `fn after(days: f64) -> f64`: The date that is that many days after the first one.
- `fn decode(date: f64) -> Parts`
- `fn add_months(date: f64, months: i64) -> f64`: The same time of another month, on its last day when it has fewer.
- `fn now() -> f64`: Local time.
- `fn iso(date: f64) -> String`: `2026-12-25T10:53:31`
- `fn iso_here(date: f64) -> String`: The same with its thousandths and how far this computer is from the universal time: `2026-12-25T10:53:31.250+01:00`
- `fn format_default(date: f64) -> String`
- `fn read(text: &str) -> Option<f64>`: A text that a script asks to turn into a date, as Windows does it for TestComplete, in Spanish: `12,5` is the 12th of May of this year, and `12.5` a time.
- `fn parse(text: &str) -> Option<f64>`: `dd/mm/yyyy [hh:mm[:ss]]` or `yyyy-mm-dd ...`.
- `fn zone(date: f64) -> String`: The name that Windows gives to the time of a day in this computer, of winter or of summer.

## debug.rs

```text
Stops a run between two steps, or two lines of a script, and lets whoever launched it look and go on. Orders come through the
standard input, one per line with tabulators between its parts, and how it is comes out in `/status` of the local API:

  breaks [step|<test>|4/1] [line|<unit>|33|<code>]...   where it stops: all of them each time. With code, only when it gives true
  to     step|<test>|4/1                         goes on up to there
  go, into, over, out, pause
  stop                                          ends the run there, with its results
  aside                                         in a pause, the window of the run hides: whoever gives the orders shows the same
  set    <parameter|variable|project|local> <name> <value>
  eval   <code>

  watch  <code>...                              what is calculated each time it stops

In a value, `\t`, `\n` and `\\` are a tabulator, a new line and a bar. When the input ends it does not stop any more, and if it was stopped it ends there:
nobody would let it go on.
```

- `enum Place`: A step of a test, or a line of a script.
- `struct Debugger`: Whoever gives the orders of a run.
- `fn current() -> Option<Arc<Debugger>>`
- `struct Shown`: A value that can be seen in a pause.
- `struct Paused`: How it is while it is stopped.
- `trait Scope`: What can be seen and changed where it stops.

**`Debugger`**

- `fn new() -> Debugger`
- `fn is_asking(&self) -> bool`: Whether something that was asked for in a pause is running.
- `fn paused(&self) -> Option<Paused>`
- `fn listens(&self) -> bool`: Whether somebody is still at the other side: if not, it does not stop.
- `fn end_for_tests(&self)`: As the order, without ending the run of all the tests, that are at the same time.
- `fn hides(&self) -> bool`: Whether the window of the run is not to be seen now.
- `fn now(&self) -> Now`: How it is, for the window of the run.
- `fn turn(&self)`: The button of that window: whoever is at the other side sees the same pause as if it were theirs, and either of both can go on.
- `fn tell(&self, line: Option<&str>)`: A line of the input; `None`, that it has ended.

**In the file**

- `fn open()`: Takes orders from the standard input. It waits for the first one, that says where to stop: a run must not go past a place before knowing it.
- `fn typed(before: &Value, text: &str) -> Result<Value, String>`: Text for a variable, with the type of what it had.
- `fn shown(scope: &'static str, name: &str, v: &Value) -> Shown`
- `fn may_stop(rt: &Runtime, at: &Place) -> bool`: Whether it may stop at a place, before knowing how deep it is. What has been asked for in a pause does not stop.
- `struct Pause`: A run that is stopped. Whoever makes it says what there is to see and answers what is asked for.
- `enum Next`: What to do in a pause.

**`Pause`**

- `fn begin(rt: &Runtime, at: impl FnOnce() -> Place, quiet: bool) -> Option<Pause>`: It stops before a step or a line, if it has to.
- `fn holds(&mut self, code: String, v: Res<Value>) -> Res<bool>`: Whether it stops, with what its condition has given. One that cannot be calculated also stops, and says why: going past it would hide it.
- `fn watched(&self) -> Vec<String>`: What is calculated each time.
- `fn asking(&self, yes: bool)`: While something is calculated, it does not stop inside.
- `fn watch(name: &str, v: Res<Value>) -> Shown`
- `fn answered(&mut self, code: String, v: Res<Value>) -> Res<()>`: What the code that was asked for gives.
- `fn next(&self, rt: &Runtime, values: Vec<Shown>) -> Next`: Shows how it is and waits for an order.
- `fn end(self, rt: &Runtime)`: It goes on. The time that somebody looks at it is not of the test.

**In the file**

- `fn before(rt: &Runtime, at: impl FnOnce() -> Place, quiet: bool, scope: &mut dyn Scope) -> Res<()>`: Before a step or a line. `quiet`, it does nothing: it stops there only when it has been told to.

## engine.rs

The scripts of JScript and VBScript, with the engines that Windows has for them. They see our objects as any other automation object.

These engines do not say where they are while they run. With `--debug`, their code goes with a call before each statement (`stops.rs`).

- `const FUNCTIONS: &[&str]`: The functions that go without an object. Those that both languages already have, as `Trim` or `Date`, are theirs.
- `const CONSTANTS: &[&str]`
- `fn objects() -> impl Iterator<Item = &'static str>`
- `fn base() -> usize`: How many routines there were when the last script was called, itself included.
- `fn stop(why: Flow)`: The run is over: whoever called the script has to know.
- `fn has_stopped() -> bool`
- `struct Inside(*const Runtime, bool)`: While it lives, the objects answer with this project.

**`Inside`**

- `fn new(rt: &Runtime, js: bool) -> Inside`: `js`: the script is of JavaScript, that does not understand the lists of Windows.

**In the file**

- `struct Engine`
- `fn stopped() -> Option<Flow>`: What stops the run, once.
- `fn call(rt: &Runtime, routine: &Routine, code: &Foreign, args: &[Value]) -> Res<(Value, Vec<Value>)>`: Runs a routine of another language: what it gives, and its parameters at the end.
- `const ANSWERING: &str`: How the scripts of JScript and JavaScript say which steps they answer: `Given("the form is open", function () { ... })`.
- `enum Answer`: Who answers a step.
- `fn declares(code: &Foreign) -> bool`: Whether a script may have some function that answers steps.
- `fn answers(rt: &Runtime, unit: &str, code: &Foreign) -> Res<Vec<(String, String, Answer)>>`: The functions of a unit that answer steps: their word, their text and how to call each one. Its code runs, if it has not yet.
- `fn answer(rt: &Runtime, who: &Answer, args: &[Value]) -> Res<Value>`: Calls one of them.
- `fn eval(rt: &Runtime, language: Language, text: &str, whole: bool) -> Res<Value>`: What some code of a keyword test gives. It sees all the units of the project.
- `fn located(rt: &Runtime, unit: &str, line: u32, text: String) -> Flow`: An error with its place, unless it comes from a routine that already said it.
- `fn syntax(language: Language, text: &str) -> Option<(u32, String)>`: What a script has that its language does not understand, with its line. Nothing of it runs.
- `enum What`
- `struct Bridge`: One of our objects, for the engine.
- `struct Spoken`: Puts again the one that there was.

**`Spoken`**

- `fn new(language: Option<Language>) -> Spoken`: What runs now is of another language; without one, of DelphiScript or a step.

**`What`**

- `fn invoke(&self, rt: &Runtime, name: Option<&str>, args: &mut Vec<Value>, flags: DISPATCH_FLAGS) -> Res<Value>`: The arguments are left as the routine leaves them.

**In the file**

- `fn here(rt: &Runtime)`: Where a script of VBScript is now, when it is what runs: it does not say it until somebody asks.
- `fn running<T: Default>(ask: impl FnOnce(&Runtime) -> T) -> T`
- `struct OtherUnit(pub String)`: A unit that a script uses, on its way to the engine.
- `fn give(v: &Value) -> VARIANT`: A value of ours for the engine.
- `fn read(v: &VARIANT) -> Value`: A value of the engine. An object of ours comes back as it was.
- `fn read_as(v: &VARIANT, name: &str) -> Value`: The same, with the name that it has if it is an object of others.

## events.rs

`Events`: the tests and the routines of a project that answer what happens while it runs. What is written in the log goes through here, because
they can change it or keep it out.

- `struct LogParams`: `LogParams`: something that is going to be written.

**`LogParams`**

- `fn new(text: &str, more: &str, look: Look) -> Rc<LogParams>`
- `fn text(&self) -> String`

**In the file**

- `struct Style(pub Cell<Look>)`: `LogAttributes`: the colours and the letters of a message.
- `struct Case`: A test case that has begun: where it is in the log.
- `struct Events`: What the events of a run need to remember.
- `struct Session`: Whether the session of Windows is locked, as it was the last time that it was asked.

**`Runtime`**

- `fn answers(&self, event: &str) -> bool`: Whether somebody answers an event now.
- `fn tell(&self, event: &'static str, given: &[(&str, Value)])`: Tells an event to all those that answer it, in the order of the project. What goes wrong in one of them is an error of the test, that goes on.
- `fn over(&self) -> Res<()>`: What somebody has asked in a handler, or the end of the time of the test.
- `fn note(&self, level: Level, text: impl Into<String>, more: impl Into<String>)`: Something for the log that TestComplete would write too: it is told before.
- `fn note_with(&self, level: Level, text: String, more: String, picture: &crate::screen::Picture) -> String`: The same, with a picture that the script gives.
- `fn note_table(&self, text: String, table: Option<String>)`
- `fn note_picture(&self, text: String, more: String, picture: &crate::screen::Picture) -> String`
- `fn note_file(&self, source: &str, text: String, more: String) -> std::io::Result<String>`: `Log.File`: a copy of a file goes with the results. Says where it is, or nothing when this run keeps none.
- `fn note_link(&self, to: &str, text: String, more: String)`: `Log.Link`: only where it is.
- `fn action(&self, said: impl FnOnce() -> Action)`: Something that is going to be done in the program.
- `fn open_folder(&self, name: &str, more: &str) -> i64`: Opens a folder in the log. Whether it has been opened: only then it has to be closed. Its number, or -1 when it is not written. What comes next goes in it.
- `fn new_folder(&self, name: &str, more: &str) -> i64`: The same, and nothing goes in it until it is chosen.
- `fn close_folder(&self)`
- `fn begin_case(&self, name: &str)`
- `fn begin_own_case(&self, name: &str) -> Res<()>`: One of a script does not go inside of another one.
- `fn open_cases(&self) -> usize`: Those that are open. What is begun after them is ended with `end_cases`.
- `fn end_cases(&self, but: usize)`
- `fn end_case(&self)`
- `fn begin_test(&self, name: &str, case: bool) -> Res<()>`: Before the first step of an entry of the plan. A handler can end it here.
- `fn end_test(&self) -> bool`: After its last one, whatever has happened. Whether nothing else has to run.

## export.rs

`runner export <folder of a run> <file>`: takes a run that has ended to another format, by the ending of the file. What the run left is used as it is; what it did not
leave is made with its messages, that whoever asks for it gives in JSON through the standard input: the editor does, that also reads the logs of TestComplete.

- `const KINDS: [&str; 7]`: The endings that can be asked for.
- `fn links(page: &str) -> Vec<String>`: What the page of a run points to in its own folder.
- `fn plain(link: &str) -> String`: The name of a file as a page writes it.
- `fn enlarging(page: &str) -> String`: The pictures of a page that goes in a single file. No browser lets a link open what is inside of the file: they get bigger where they are, while they have the focus: in a `.mht` there are no scripts nor boxes to check. A second click goes through, and takes it away.
- `fn export(folder: &Path, file: &Path, messages: &str) -> Result<(), String>`: `messages`, those of the run in JSON, or nothing.

## filling.rs

Controls that the tests use and that are not in the name mapping: they are found by their Delphi name, it is said in the log and, unless it is
asked not to, they are added to the map at the end of the project.

- `struct Found`: One of them: the program, how the test calls it, and what contains it, from its window down to itself.
- `fn note(rt: &Runtime, alias: &str, shown: impl FnOnce() -> String, object: u32)`: Called each time that one is found. It is said once in each project, with the name that the log gives it.
- `fn fill(rt: &Runtime) -> Vec<String>`: Adds to the map of the project what has been found, and says how it went. Each one has to keep the name that the tests use.

## format.rs

How numbers, dates and money are written as texts: `aqString.Format`, as in C; `aqConvert.DateTimeToFormatStr`, also as in C; and `Format` and `FormatDateTime`
of DelphiScript. All of them as TestComplete does, with what Windows says of the language of the computer.

- `fn printf(pattern: &str, args: &[Value]) -> Res<Value>`: `aqString.Format`, that writes as C does: the decimals always go after a point.
- `fn strftime(date: f64, pattern: &str) -> Res<String>`: `aqConvert.DateTimeToFormatStr`, with the letters of `strftime`; `#` takes the zeros of the beginning away.
- `fn currency(n: f64, digits: i64, leading: i64, parentheses: i64, thousands: i64) -> Res<String>`: `aqConvert.CurrencyToFormatStr`. Each of the last three is -1, yes; 0, no; and -2, as the computer has it.
- `fn delphi(pattern: &str, args: &[Value]) -> Res<String>`: `Format` of DelphiScript: `%[index:][-][width][.precision]letter`.
- `fn delphi_float(pattern: &str, n: f64) -> String`: `FormatFloat` of DelphiScript: `#,##0.00`, and other parts, after a `;`, for a negative number and for zero.
- `fn delphi_text(n: f64, kind: i64, precision: i64, digits: i64) -> String`: `FloatToStrF` of DelphiScript, with the numbers of `ffGeneral` and the others. Of the precision, from 2 to 17 digits count, though they are zeros from the fifteenth; when the number has more before the comma it is written with an exponent, that has at least `digits` when they are not more than 4.
- `fn delphi_date(pattern: &str, date: f64) -> String`: `FormatDateTime` of DelphiScript. An `m` after an hour is of minutes. Without a pattern, the date and the time as they are always written.

## guard.rs

`--only-local`: the tests do not reach databases nor services of other computers. Only what the tests do is looked at: what
the program itself does is a matter of the firewall of Windows.

- `fn check_url(url: &str) -> Result<(), String>`
- `fn check_connection(text: &str) -> Result<(), String>`: A connection string without a server, or whose server is not this computer, is rejected.

## hold.rs

What somebody asks of a run with the buttons of its window: to wait between two steps, to go on, or to end it there.

- `const ABORTED: &str`: How the log says it, and how those that did not run are told from those that another one stopped.
- `struct Hold`
- `enum Now`: How it is, for its window.
- `fn now() -> Now`: How this run is, and what its button does. With somebody that follows it step by step, as Studio, the pause is theirs.
- `fn turn()`
- `fn shared() -> Arc<Hold>`: That of this run.

**`Hold`**

- `fn now(&self) -> Now`
- `fn turn(&self)`: Waits, or goes on.
- `fn stop(&self)`
- `fn stops(&self) -> bool`: Whether it has to end and has not done it yet.
- `fn take_stop(&self) -> bool`: The same, once: what a test does to clean up afterwards still runs.
- `fn aborted(&self) -> bool`

**`Log`**

- `fn paused(&self, time: Duration)`: Once it goes on: a handler of the messages would find it still waiting.
- `fn longer(&self, by: Duration)`: The time that somebody looks at a run that waits is not of the test.

**`Runtime`**

- `fn between(&self) -> Res<()>`: Between two steps, or two lines: the only places where it waits. In the middle of one, the time of what it looks for would go by.

## host.rs

TestComplete's global objects and functions, limited to what the program suites use.

- `const GLOBALS: &[&str]`: Objects reachable by name from any script.
- `struct Global(&'static str)`
- `fn is_global(o: &dyn Object) -> bool`: Whether an object is one of those that a script names by itself.
- `fn member_known(object: &str, name: &str) -> bool`: Whether one of them has a member with that name, among those that are known.
- `fn global(key: &str) -> Option<Value>`
- `fn constant(key: &str) -> Option<Value>`
- `fn arg(args: &[Value], i: usize) -> Value`
- `fn text(args: &[Value], i: usize) -> String`
- `fn delay(rt: &Runtime, ms: i64)`: A pause of the test. It is cut when its time, or that of the run, is over.
- `fn function(rt: &Runtime, key: &str, a: &[Value]) -> Option<Res<Value>>`: Functions called without an object.
- `fn call_method(rt: &Runtime, a: &[Value]) -> Res<(Value, Vec<Value>)>`: `Runner.CallMethod("Unit.Routine", …)`: what it gives, and its parameters at the end.
- `fn value_member(v: &Value, name: &str) -> Option<Value>`: Members of plain values: `Items(0).Text`.
- `fn date_of(v: &Value) -> Res<f64>`
- `fn writable(rt: &Runtime, path: &str) -> Res<PathBuf>`: Where a script really writes or deletes: in that very place, unless a folder has been given for what the tests write. Then, what is out of the folder of the program goes there, under the same path.
- `fn readable(rt: &Runtime, path: &str) -> PathBuf`: Where a file is read from: what a test wrote before, or else the path given.
- `fn lent(rt: &Runtime, path: &str) -> Res<PathBuf>`: A file that the program is going to open: a copy in the work folder, because programs also write next to what they open.
- `fn matches_pattern(pattern: &str, name: &str) -> bool`
- `fn io<T>(r: std::io::Result<T>, what: &str) -> Res<T>`
- `struct Caller(Option<Language>)`: While it lives, the objects are asked by a script of this language; without one, by DelphiScript or by a step. Nothing and nulls are not the same in all of them.

**`Caller`**

- `fn new(language: Option<Language>) -> Self`
- `fn is(language: Language) -> bool`

**In the file**

- `fn checked_condition(rt: &Runtime, code: i64, actual: &Value, expected: &Value, case: bool) -> Res<bool>`: The same as `check_condition` in a run: a regular expression that is not right is not in any text, and is an error in the log.
- `fn check_condition(code: i64, actual: &Value, expected: &Value, case: bool) -> Res<bool>`: Comparison of `aqObject.CheckProperty` and `CompareProperty`, and of their steps. A text that cannot be as the expected one is not equal to it, and is greater.
- `fn holds(code: i64, a: &Value, b: &Value) -> Res<bool>`: The condition of the steps If and While, and of those that wait for one. Neither is turned into the other: a text that is not a number is not equal to one, nor less, nor greater; and so is what has no value with anything but another one without it, that is equal. A null is only different from the rest, also from an empty text.
- `fn condition_name(code: i64) -> &'static str`
- `fn dress(rt: &Runtime, a: &[Value], from: usize, folder: usize) -> Res<()>`: What a message says of how it is seen and of where it goes: its priority and its attributes from an argument on, and its folder in another one.
- `fn log(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`
- `fn small(rt: &Runtime) -> bool`: Whether true and false are written in small letters in the log, by the language of the project.
- `fn report_check(rt: &Runtime, ok: bool, what: &str, code: i64, actual: &Value, expected: &Value, good: Level)`
- `fn forget_stacks(rt: &Runtime)`: What a test has changed of them does not reach the next one.
- `struct HttpRequest`

**`HttpRequest`**

- `fn new(method: String, url: String) -> HttpRequest`
- `fn header(&self, name: &str, value: &str)`
- `fn send(&self, rt: &Runtime, body: &str) -> Res<HttpResponse>`: Through Windows, as any program.

**In the file**

- `fn fetched(rt: &Runtime, url: &str) -> Res<String>`: What there is in an address.
- `struct HttpResponse`
- `fn ole_object(rt: &Runtime, name: &str) -> Res<Value>`: `Sys.OleObject`: any that this computer has.
- `enum Excel`: For when there is no Excel, what the scripts use of `Excel.Application`, to read files: `Workbooks.Open`, `Worksheets`, `UsedRange` and `Cells`. Nothing is written, and Excel does not take part.

## images.rs

`ImageRepository` and the step `Image Based Action`: controls that are found by their picture. What each thing gives, how long it is waited for and what is said were
seen in TestComplete 15.86 (31/12/2026). Unlike there, the windows of the program are looked at also when something covers them, unless the real mouse is used.

- `fn set(rt: &Runtime, name: &str) -> Option<Res<Value>>`: `ImageRepository.Set`.
- `fn step(rt: &Runtime, set: &str, item: &str, action: &str, a: &[Value]) -> Res<Value>`: The step, with its values in their order.

## inspect.rs

```text
`inspect <pid>`: what an object inspector needs, asked by another program. One JSON object per
line on standard input and one per line as the answer, until the input is closed.

  {"id":1,"do":"tree","hidden":false}                       everything
  {"id":1,"do":"tree","hidden":true,"object":n,"depth":1}   only what is inside a control, so many levels
  {"id":2,"do":"members","object":n}
  {"id":3,"do":"get","object":n,"member":"Cells","args":[0,1]}
  {"id":4,"do":"at","x":100,"y":200}                        in real pixels of the screen, as the area that it gives
  {"id":6,"do":"where","object":n}                          its area, in the same way
  {"id":7,"do":"picture","object":n}                        how it is seen now: a PNG, with two digits for each byte
  {"id":8,"do":"record","on":true}                          takes note of what is done with the program (`record.rs`), or not any more
  {"id":8,"do":"record","on":true,"check":true}             the next click does not get to the program: it says what has to be checked
  {"id":9,"do":"recorded"}                                  the steps since the last time
  {"id":5,"do":"rows","object":n}                           what a stored table is compared with, whole
  {"id":10,"do":"store","object":n,"inside":true}           the file of `Objects` that would keep it, with all its properties: only the usual ones are chosen
```

- `fn serve(rt: &Runtime) -> Result<bool, String>`
- `trait Program: record::Eyes`: A program that can be looked at, whatever it is made with.
- `fn attend(program: &mut dyn Program, pid: u32) -> Result<bool, String>`: Answers what is asked about a program, and takes note of what is done with it when it is told to.
- `fn stored(rt: &Runtime, o: &std::rc::Rc<dyn crate::value::Object>, request: &Json) -> Res<Json>`: The answer to `store`, whatever the program is made with.
- `fn children(rt: &Runtime, of: Val) -> Res<Vec<u32>>`
- `fn members(rt: &Runtime, o: u32) -> Res<Json>`
- `fn real<T>(what: impl FnOnce() -> T) -> T`: Does something seeing the screen with its real pixels, whatever the scale of each monitor.
- `fn named(rt: &Runtime, o: u32) -> Res<Json>`: Name and class of a control, as in the chain that `at` gives.
- `fn inside(rt: &Runtime, o: u32, x: i32, y: i32) -> Res<(i64, i64)>`: A point of the screen, in its real pixels, inside a control and with the measures of the program.
- `fn at(rt: &Runtime, x: i32, y: i32) -> Res<Json>`: Deepest visible control at a point of the screen, in its real pixels, if it is of the program: with those that contain it, and whether it can be told from the ones next to it.

## java.rs

Which Java a program runs with, from outside, and what its windows are made with. What is done with them is in `jvm.rs` and `app/fx.rs`.

- `struct Java`
- `fn of(pid: u32) -> Option<Java>`: Nothing when it does not use Java.
- `enum Made`: What the controls that can be seen from the inside are made with.

**`Made`**

- `fn named(name: &str) -> Option<Made>`: As `made` of the agent says it.
- `fn loaded(windows: &[&str]) -> Result<Made, String>`: The same, by the libraries that it has loaded. For a program that is open with the agent of an earlier version, that does not say it and does not know SWT.

**In the file**

- `fn seen_inside(pid: u32) -> bool`: Whether its windows can be seen from the inside. With which of them they are made, when it has several, only the agent knows.
- `fn tell(process: &str) -> Result<bool, String>`: `runner java <process>`.

## jvm.rs

Loads the agent for JavaFX (`agent/java`) in a program that is open, and talks to it.

It gets in as the tools of Java itself do (`jcmd`, `jstack`): the machine of Java has a function, `JVM_EnqueueOperation`, that receives an order and
the name of a pipe for the answer. It has to be called from inside, so a thread is started there that only does that. Nothing changes in how the
program is opened, and the program does not have to be prepared.

- `const ANSWER: Duration`: How long the machine of Java may take to attend, in a slow computer that is starting it.
- `struct Link(File)`: A connection with the agent. When it is dropped, the agent ends too.

**`Link`**

- `fn open(process: HANDLE, pid: u32, small: bool) -> Result<Link, Trouble>`: Loads the agent in a program, that may be of 32 bits. `Busy` when Java is still starting.
- `fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble>`

**In the file**

- `fn own_name(start: &str) -> String`: One that no other has: neither another runner nor another connection of this one.
- `fn pipe(name: &str) -> Result<OwnedHandle, String>`: The end of a pipe that waits for the program, only for this computer.
- `fn connected(pipe: OwnedHandle, time: Duration) -> Option<File>`: The pipe, once the program is at the other end.
- `fn module_of(process: HANDLE, small: bool, wanted: &str) -> Option<usize>`: Where a library is in the program, when it has loaded it.
- `fn entry_of(process: HANDLE, small: bool, library: &str, wanted: &[u8]) -> Result<usize, Trouble>`: Where one of the functions that a library offers is, by its name, that ends in 0.

## kept.rs

The persistent variables of a project and of a suite: they begin with what they kept, and what has changed is written when the run ends, however it ends.

- `struct One`: A variable, as its file declares it.
- `fn all(list: &[Declared]) -> Vec<One>`
- `struct Keeper`: Those of a file while the run goes on.

**`Keeper`**

- `fn begin(own: &Path, suite: bool, list: &[One], now: &mut HashMap<String, Value>) -> Keeper`: Gives the variables what they kept. `own` is the project or the suite.
- `fn given(&mut self, names: impl Iterator<Item = String>, now: &HashMap<String, Value>)`: After the command line has given some of them.
- `fn end(&mut self, now: &HashMap<String, Value>)`: Writes what has changed since the last time. Without any change the file is not touched.

## keyword.rs

Runs keyword tests (.tcKDTest) operation by operation.

- `struct Part<'a>`: Part of a test: from one step to another, both included, by their positions from the outside in. No position, from the beginning or to the end.

**`Part<'a>`**

- `fn check(self, ops: &[Op]) -> Result<(), String>`: Whether those steps exist and can be the first and the last one.

**In the file**

- `fn run(rt: &Runtime, name: &str, args: Vec<Option<Value>>) -> Res<Value>`: Arguments by position; `None` keeps the default value of the parameter.
- `fn planned(rt: &Runtime, test: &crate::project::KeywordTest, given: &[(String, Arg)]) -> Vec<Option<Value>>`: What the plan gives to each parameter of a test. A variable is read now, and keeps its own kind; one that does not exist gives nothing, as in TestComplete.
- `fn from_plan(rt: &Runtime, a: &Arg) -> Value`: The value of something of the plan.
- `fn run_part(rt: &Runtime, name: &str, args: Vec<Option<Value>>, part: Part) -> Res<Value>`
- `fn tagged(rt: &Runtime, text: &str) -> Res<()>`: Runs all the tests and routines of the project that fit some tags, each one in its own folder of the log.
- `fn tagged_entry(rt: &Runtime, text: &str) -> Res<()>`: The same as an entry of the plan: each one of them is a test of the summary.
- `fn compare_files(rt: &Runtime, args: &[Value]) -> Res<Value>`: `Files.Compare`, and its step: two files, or the names that they have in the project, the difference that is allowed, whether it is said and how: a warning, unless another thing is said.
- `fn files(rt: &Runtime, name: &str, args: &[Value]) -> Option<Res<Value>>`: `Files` in the scripts: `Files.Report.Check(path)` and `Files.Compare(one, other)`. What `Check` finds different is an error of the test.
- `fn xmls(rt: &Runtime, name: &str, args: &[Value]) -> Option<Res<Value>>`: `XML.Name`.
- `fn table_object(rt: &Runtime, name: &str) -> Option<Res<Value>>`: `Tables.X` for scripts.

## library.rs

The libraries of the scripts, each kind in a program of its own: `library32.exe` for those of 32 bits, and another runner for those of 64. What they are asked is in `host`. Here is how
it goes and comes: a structure does not measure the same in both, and what it points to has to go with it.

- `const ORDER: &str`: With this order the runner is where the libraries of 64 bits are loaded.
- `fn leave(id: u64)`: A structure or a text is no longer used.
- `fn tie(child: &Child)`: It ends when the runner does, however it ends.
- `fn read_whole(m: &Memory, bytes: &[u8], narrow: bool) -> Res<()>`: The bytes of a structure that a library has, in one of ours.
- `fn write_whole(m: &Memory, narrow: bool) -> Res<Vec<u8>>`: The other way.
- `enum One`: What goes to a function and may come back changed.
- `enum Went`: What a function has given.
- `fn as_variant(v: &Value) -> Res<Vec<u8>>`: A value as a variant, for a library.
- `struct Ended`: How a call has ended.
- `enum Given`: What is given to a function.
- `struct Library`: A library that a script has loaded. If what has it fails, it is loaded again when it is needed.

**`Library`**

- `fn load(rt: &Runtime, path: &str, first: bool) -> Res<Library>`: Of 64 bits or of 32: it is seen when it is loaded. `first` says which one is tried before, as those of Windows are in both.
- `fn find(&self, rt: &Runtime, name: &str) -> Res<Option<u64>>`: Where a function is, or nothing when it does not have it.
- `fn call(&self, rt: &Runtime, name: &str, at: u64, gives: u8, failed: u32, args: &[Given]) -> Res<Ended>`: Calls it. `failed` is the error of Windows that it finds.

**In the file**

- `fn environment(a: &[Value]) -> Res<bool>`: Whether the first libraries that are tried are those of 32 bits, as the script says it; without saying it, they are.
- `fn environment_of(rt: &Runtime, a: &[Value]) -> Res<bool>`: The same, as a library is: what its file says.
- `static APART: std::cell::Cell<bool>`: The libraries are loaded in another program, as out of the tests.

## limit.rs

Cuts the scripts of the engines of Windows when their time is over. They ask nobody while they run, and in a loop that calls nothing of ours nobody else could.
It is the only thing that can be asked of them from another thread.

- `enum Target`: Something that runs, by its place in memory: whoever puts it here takes it away before it is gone.

**`Target`**

- `fn cut(self)`

**In the file**

- `struct Running`: While it lives, what runs is cut when the time of the test or of the run is over.

**`Running`**

- `fn new(rt: &Runtime, target: Target) -> Running`

**In the file**

- `fn counts(rt: &Runtime, yes: bool)`: While somebody looks at a pause, the time does not count.
- `fn soon()`: The run is over, and nothing answers to the scripts any more: one that catches its errors and does not end is cut.
- `fn all_soon()`: Somebody wants the run to end. A script that calls something of ours knows it then; one in a loop that calls nothing is cut.
- `fn was_cut() -> bool`: Whether something has been cut, once.

## listed.rs

`aqObject.GetProperties`, `GetMethods` and `GetFields`: what an object has, one by one.

- `enum Kind`
- `fn list(rt: &Runtime, of: &Rc<dyn Object>, kind: Kind) -> Res<Value>`

## machine.rs

What `Sys` says of the computer: its name, who uses it, its Windows and how busy it is.

- `fn locked() -> bool`: Whether somebody has to sign in before this session of Windows can be used, or its lock screen is over everything. When Windows does not say it, it is not.
- `fn covered() -> bool`: The lock screen is seen before the session is locked, and also when it never asks for the password: for Windows it is not locked, but it does not give the focus nor open the menus of what is behind.
- `fn class_value(key: &str) -> Option<String>`: The value without a name of a key of the classes of Windows.
- `fn sys(name: &str) -> Option<Value>`
- `fn desktop(name: &str) -> Option<Value>`

## main.rs

Runs TestComplete suites against the program without TestComplete or TestExecute.

## native.rs

`Win32API` and `DLL`: the functions of Windows, with their constants and their structures, and those of any other library, once the script says what they take and what
they give. Those of Windows are called from here, because many of them are about the program that calls them; the others are in a program of their own: see `library`.

- `enum Kind`: What something is for a library. The letters are those of `win32.txt`.
- `struct Layout`

**`Kind`**

- `fn size(&self) -> (usize, usize)`

**In the file**

- `fn is_constant(name: &str) -> bool`: Whether a member of `Win32API` is only read.
- `fn has(name: &str) -> bool`
- `const TYPES: [(&str, i64); 30]`: `vt_i4` and the like. Those that Windows does not have, from 100, are only known here.
- `struct Memory`: Where a structure or a text is. It does not move while somebody has it.

**`Memory`**

- `fn new(size: usize, of: Option<(Rc<Layout>, usize)>) -> Rc<Memory>`
- `fn keep_text(&self, at: usize, bytes: Vec<u8>)`: A text of its own in one of its pointers.
- `fn write_wide(&self, at: usize, bytes: &[u8])`: A number in the place of a pointer, that may come with only four bytes.
- `fn write(&self, at: usize, bytes: &[u8])`
- `fn all(&self, at: usize, size: usize) -> Vec<u8>`

**In the file**

- `struct Routine`: A routine of the script that a function of a library calls: `DLL.Callback("Unit.Routine", vt_ptr, vt_ptr, vt_b4)`, with what it takes and, at the end, what it gives. TestComplete has nothing like it.

**`Routine`**

- `fn does(&self, rt: &Runtime, given: &[(u64, Vec<u8>)], narrow: bool) -> Res<(u64, Vec<Vec<u8>>)>`: Runs it with what a library has given: each thing as it comes and, of a text or of a structure, what there is where it says. Gives its value and, of the structures that it has changed, their bytes.

**In the file**

- `fn win32(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value>`: `Win32API.…`
- `fn dll(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `DLL.…`

## net.rs

`dotNET`: the types of the libraries of .NET in the scripts. What reaches them is `net.dll`, made from `agent/net/Bridge.cs`, that is loaded in the runner with the .NET Framework of Windows the
first time that a script asks for it. Here is what is asked to it; each thing of .NET is a number. Those of Java are asked the same: see `classes.rs`.

- `const OPEN: i32`
- `type Link = Rc<RefCell<crate::clr::Link>>`: With a program that is open.
- `fn ended(at: &Link, said: &Val) -> Result<Value, String>`: What the answer to `begin` says, once it has ended.
- `fn call(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value>`: `dotNET.Something`, with the libraries that the project has chosen in `CLR Bridge`.
- `fn of_java(rt: &Runtime, link: Rc<RefCell<crate::classes::Link>>, root: i32, name: &str, a: &[Value]) -> Res<Value>`: `JavaClasses.some_package`, once its Java is open.
- `fn members(rt: &Runtime, of: &Rc<dyn Object>) -> Option<Res<Vec<(char, String, Vec<String>)>>>`: What a thing of .NET has: whether it is a method, a property or a field, by its letter, how it is called and its parameters.
- `fn control(link: &Rc<RefCell<crate::clr::Link>>, window: isize, id: &[i32], kind: &str) -> Res<Option<Rc<dyn Object>>>`: A control of the program that is tested, as .NET has it: by its window or, in WPF, also by what the accessibility calls it.

## objects.rs

`Objects`: controls that are kept with their properties and compared with those of the program. What cannot be read is never the same.

- `trait Live: Sized`: A control of the program, seen as one that is kept: how it is called, what it says of itself and what it has inside.
- `struct Control<'a>`: A control of a program, with what is asked only once while it is read.

**`Control<'a>`**

- `fn new(rt: &'a Runtime, object: Rc<dyn Object>) -> Control<'a>`
- `fn own(&self, name: &str) -> Res<Option<Value>>`: A property as its program of .NET has it. What the accessibility calls in the same way may be something else: there `Text` is the name of the control. Nothing when it is not of .NET, or when it does not have it.

**In the file**

- `fn called(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String>`: How TestComplete calls a control from the one that contains it.
- `struct Difference`: Something that is not as it was.
- `fn differences<L: Live>(kept: &Kept, live: &L) -> Res<Vec<Difference>>`: What is not the same, of what is compared. An error is that of the run, and not of reading something.
- `fn values_now<L: Live>(kept: &Kept, live: &L) -> Res<Vec<Fresh>>`: The values that everything that is kept has now, to keep them instead. Something that is compared and cannot be read is an error.
- `fn one(rt: &Runtime, name: &str) -> Res<Value>`: One of the project, by its name.
- `fn listed(o: &dyn Object) -> Option<&'static str>`: Which one of these objects something is, to list what it has. Nothing when it is none of them.
- `fn called_by_script(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value>`: `Objects` in the scripts.

## ocr.rs

`OCR`: the text of what is only drawn, as in a chart or a picture. TestComplete sends the picture to a service of its own; here it is read by Windows, in this
computer, so the words may not be the same. Its members are those of the documentation of TestComplete 15.86, and its constants have been asked for there.

- `const CONSTANTS: &[(&str, i64)]`
- `fn call(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `OCR.Recognize`: a control, or a picture.
- `fn put(object: &str, texts: Option<&[(&str, [f64; 4])]>, size: (usize, usize))`: From now on, these texts, each one with its left, its top, its width and its height, in the object that is called so, of this size. Without them, Windows cannot read.
- `fn read(what: &Value) -> Option<Read>`
- `const ACTIONS: [&str; 12]`: What can be done with a text that is read, in lower case.
- `fn step(rt: &Runtime, object: Rc<dyn Object>, [wanted, how]: [Value; 2], action: &str, more: &[Value]) -> Res<Value>`: The step `OCR Action`: a text, by its pattern and which one of several it is, and what is done with it. Whether it was there, or what was asked of it.
- `fn check(rt: &Runtime, area: &Value, wanted: &str) -> Res<()>`: The step `OCR Checkpoint`: all that is read, as `CheckText` does.

## overlay.rs

Small window, always on top, that tells what is being run. It never takes the focus and lets
clicks through, so it disturbs neither the program nor whoever is using the computer. Only its two buttons
take them, to pause the run and to end it, and with Ctrl held over it, it can be dragged; it is remembered for the next time.

- `fn open(place: Place, buttons: bool)`: `buttons`: whether it has those that pause and end the run.
- `fn blink(at: RECT, times: u32, color: u32)`: A frame that blinks around a place of the screen, as many times as it is told. It lets clicks through, and it does not take the focus.

## packer.rs

`slPacker`: puts files in a `.zip`.

- `fn call(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`

## page.rs

`report.html`: the results of a run in a page as that of TestComplete, with its summary, the tree of what ran and the log of each test.

It works without any script, because Jenkins and others do not run those of the files that they keep: a test is seen when its address is that of the page
(`:target`), the tabs are choices of a form, and what is folded, `details`. The style goes inside, to be seen anywhere, and also in `report.css`: Jenkins only
follows what is in a file apart, and for the same reason nothing has a style of its own.

- `fn style(tests: usize) -> String`: The style of a page with so many tests: the one that is seen is marked in the tree.
- `fn without_summary(page: String) -> String`: Only the tree and the logs, as with `/NoSummary`.
- `fn html(results: &[TestResult], skipped: &[(String, String)], title: &str, about: &str) -> String`: The page of a run. `about` is how it was run.

## parts.rs

The files that go with the runner: what it loads in the programs and what loads the libraries of the scripts. They are in `libs`, or next to it as Cargo leaves them.

- `fn find(name: &str) -> Result<PathBuf, String>`: One of them, that is said when it is missing.

## pdf.rs

What the scripts ask for of a PDF: `PDF.ConvertToText`, and the classes of PDFBox that reach through `JavaClasses` when there is no Java (`classes.rs`). It is read in `openguitest_formats::pdf`.

- `fn java(name: &str) -> Res<Value>`: `JavaClasses.<package>`, of PDFBox, when Java cannot be reached.
- `fn content(rt: &Runtime, file: &str) -> Res<openguitest_formats::pdf::Content>`: The texts of a PDF, for `PDF.ConvertToText` and the steps. One that cannot be read ends the test.

## pictures.rs

Pictures in the scripts and in the steps: those that are taken, those of a file, and how two of them are compared. What each thing gives was seen in
TestComplete 15.86 (28/12/2026).

- `struct Taken(pub RefCell<Rc<Picture>>)`: A picture that a script has, `Utils.Picture` or taken from the screen.

**`Taken`**

- `fn new(p: Picture) -> Value`

**In the file**

- `fn utils(name: &str) -> Option<Res<Value>>`: `Utils`: each time, a new one.
- `fn given(rt: &Runtime, v: &Value) -> Res<Option<Rc<Picture>>>`: The picture that something is: one that has been taken, a control as it is seen now, the name of one of `Regions` or a file. Nothing when it is not there.
- `fn rect(sides: [i64; 4]) -> Value`
- `fn regions(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`: `Regions.…`, besides `Compare` and `CreateRegionInfo`.
- `fn compare(rt: &Runtime, args: &[Value]) -> Res<Value>`: `Compare Pictures`, and `Regions.Compare`: the two pictures, whether the first colour is transparent, whether the mouse is in them, whether the difference is shown, how many pixels may be different, and how it is said: not at all, or as a message, a warning or an error.
- `fn configuration(a: &[Value], sure: bool) -> Res<Value>`: How a picture is kept, `CreatePictureConfiguration`: `SaveToFile` uses it. Those of the log are always of PNG, that loses nothing.
- `fn for_the_log(rt: &Runtime, a: &[Value]) -> Res<Value>`: `Log.SetDefaultPictureConfiguration`. How TestComplete leaves the other formats in its log is not known.
- `fn configured(of: &dyn Object) -> Option<Vec<&'static str>>`: The names of what one of them has.

## pixels.rs

Pictures in the other formats that TestComplete reads and writes: BMP, JPEG, TIFF, GIF and ICO. Windows does it. Those of PNG are in `screen.rs`.

- `enum Format`
- `fn of_file(file: &Path) -> Option<Format>`: That of a file, by its ending.
- `fn encoded(p: &Picture, format: Format) -> Result<Vec<u8>, String>`
- `fn decoded(data: Vec<u8>) -> Result<Picture, String>`: A picture of any of them, without its transparency.

## plan.rs

What a script can ask of the plan that is running: `Project.TestItems` and `ProjectSuite.TestItems`.

- `struct Now`: Where the test in progress is: its place in the plan, and which of its times it is, from 1, for each level of that place.
- `fn place(items: &[TestItem], of: &TestItem) -> Option<Vec<usize>>`: The place of a test in the plan.
- `fn turn(items: &[TestItem], path: &[usize], times: &[i64]) -> String`: The names of what is in a path of the plan, as the log of TestComplete says them: what is repeated has which of its times it is. Nothing when it all runs once.
- `struct Items`
- `struct Logs`: `Project.Logs`: in a run that nobody watches it has none, also in TestComplete.
- `struct Projects`

## process.rs

The programs that are open in this session of Windows.

- `fn name_of(file: &str) -> &str`: Name of a program, as the tests call it: without its extension.
- `fn all() -> Vec<(u32, String)>`: Number and name of each one.
- `fn find(name: &str) -> Option<u32>`
- `fn alike(name: &str) -> Vec<u32>`: Those with a name, the first one that was opened before.
- `struct One`: A process, and not another one that has its number later.
- `fn one(pid: u32) -> One`

**`One`**

- `fn open(self) -> Option<u32>`: Its number, while it is open.

**In the file**

- `fn nth(name: &str, index: usize) -> Option<u32>`: One of those with a name, from 1.
- `fn position(pid: u32) -> usize`: Which one it is among those with its name, from 1.
- `fn with_java(name: &str) -> Option<u32>`: The first one of that name that has windows of Java that can be seen from the inside.
- `fn ends(pid: u32, time: Duration) -> bool`: Whether it ends in that time. One that cannot be opened is no longer there, unless the list says so.
- `const KNOWN: [&str; 14]`: What can be asked to a program that is open, in lower case.
- `enum Said`
- `fn said(pid: u32, what: &str) -> Result<Said, String>`: One of `KNOWN`, of a program that is open.
- `fn has_loaded(pid: u32, names: &[&str]) -> bool`: Whether a program has loaded one of those libraries.
- `fn create(command: &str, folder: &Path, flags: u32) -> Result<(HANDLE, u32), String>`: Opens a program, and gives it and its number. It receives nothing of this one, not even where this one writes: whoever waits for the end of what this one says would wait for that program too.
- `struct One`
- `static LATER: std::cell::Cell<u64>`: How much later than the others those that are open have begun.
- `fn open(all: &[One])`
- `fn all() -> Option<Vec<(u32, String)>>`
- `fn said(pid: u32, what: &str) -> Result<Said, String>`
- `fn terminate(pid: u32) -> Result<(), String>`
- `fn write_down()`: From now on nothing is opened.
- `fn written() -> Vec<(String, String)>`: The orders and the folders of what would have been opened.
- `fn opens(command: &str, folder: &std::path::Path) -> bool`
- `struct Opened(HANDLE)`: A program opened here, to know how it ends.

**`Opened`**

- `fn new(command: &str, folder: &Path, flags: u32) -> Result<Opened, String>`
- `fn code(&self, time: Duration) -> Option<u32>`: The code that it ends with, or nothing if it is still open after that time.

**In the file**

- `fn terminate(pid: u32) -> Result<(), String>`
- `fn dump(pid: u32, file: &std::path::Path, full: bool) -> Result<(), String>`: The memory of a process in a file, for a debugger: the least, or all of it.

## project.rs

What a run needs from a project, from what `openguitest_formats` reads: values and expressions ready to be
used, and only what is not turned off.

- `type P<T> = Result<T, String>`
- `struct SuiteItem`
- `fn load_suite(path: &Path) -> P<Vec<SuiteItem>>`: Projects of a suite, in execution order.
- `enum Arg`: A parameter of a keyword-test operation or of a test item.
- `struct Named`
- `enum Cond`
- `enum Kind`
- `struct Op`
- `struct KeywordTest`
- `struct TestItem`
- `struct Playback`: How a project wants to be run, by its settings of «Playback».

**`Playback`**

- `fn chosen(self) -> Self`: What to do after an error was chosen for the run: that is what says how far a window in the way stops it.

**In the file**

- `struct TestedApp`
- `struct Table`
- `struct Column`
- `struct Cell`

**`Cell`**

- `fn matches(&self, shown: &str) -> bool`

**In the file**

- `struct Loose`: A test or a routine that can be run without being in the plan.
- `struct Project`
- `struct Suite`: The variables of a suite, that its projects share while it runs.

**`Suite`**

- `fn load(path: &Path) -> P<Suite>`

**In the file**

- `fn given_variable(text: &str) -> P<(String, String)>`: `name=value`, as the command line gives a variable.
- `fn put_variable(all: &mut HashMap<String, Value>, name: &str, text: &str) -> P<()>`: A value of the command line for a variable: in the type that it has, or a text if it does not exist.
- `type Notes = HashMap<String, (String, String)>`: What is noted of each variable: its description and its category, by its name in lower case.
- `fn load_keyword(name: &str, path: &Path) -> P<KeywordTest>`
- `fn load_table(path: &Path) -> P<Table>`

**`Project`**

- `fn empty() -> Project`: Without anything, for what does not need a project.
- `fn load(path: &Path) -> P<Project>`
- `fn runnable(&self) -> Vec<(String, &TestItem)>`: Runnable items in order, with the names of their groups.
- `fn turns(&self) -> Vec<Turn<'_>>`: What runs, in order: as TestComplete, an entry that is repeated repeats also what it has inside, be it a group or a test.
- `fn source_of(&self, item: &TestItem) -> crate::report::Source`: What a test is, as TestComplete says it in its logs.
- `fn source(&self, moniker: &str) -> crate::report::Source`
- `fn target(&self, moniker: &str) -> Option<Target>`

**In the file**

- `struct Turn<'a>`: One of the times that a test of the plan runs.
- `enum Target`

## python.rs

The scripts of Python, with the one that is installed in the computer, in a process of its own: `python.py` is what runs there. Each side asks the other through
its standard input and output.

- `struct Python`
- `fn registry(root: HKEY, path: &str, name: &str) -> Option<String>`: A text of the registry.
- `fn registry_number(root: HKEY, path: &str, name: &str) -> Option<u32>`: A whole number of the registry.
- `fn stack() -> Vec<(String, u32, String)>`: From the last one: their unit, their line and their name, or nothing when they have none.
- `fn call(rt: &Runtime, routine: &Routine, args: &[Value]) -> Res<Value>`: Runs a routine of a unit.
- `fn answers(rt: &Runtime, unit: &str) -> Res<Value>`: The functions of a unit that answer steps: their kinds and their texts, after those of the units before it.
- `fn answer(rt: &Runtime, number: usize, args: &[Value]) -> Res<Value>`
- `fn eval(rt: &Runtime, text: &str, whole: bool) -> Res<Value>`: What some code of a keyword test gives. It sees all the units of the project by their names.
- `fn variable(rt: &Runtime, unit: &str, name: &str, value: Option<&Value>) -> Res<Value>`: A variable of a unit, or another value for it.
- `fn found(file: Option<&str>) -> Result<String, String>`: Which one runs the scripts: that of a file or, without it, that of the settings or one that is installed.
- `static UNREAD: std::cell::Cell<bool>`
- `fn syntax(text: &str) -> Option<(u32, String)>`: What a script has that Python does not understand, with its line. Without Python, that it is missing.

## record.rs

Writes down what somebody does with the program, as steps of a test. Only of that program: what is clicked or typed in any other one goes by
without being looked at. In a box, what counts is the text that is left in it, not the keys; and that of a password is not taken.

A click is held for a moment, until it is known on what it is: the click itself may close it.

- `enum Raw`: Something that has been done, still to be understood.
- `struct Target`: A control, and how it is known.
- `trait Eyes`: What has to be asked to a program about what somebody does with it, whatever it is made with.
- `struct Recorder`

**`Recorder`**

- `fn begin(&mut self, pid: u32, out: impl FnOnce() -> Sender<Raw>)`: Begins, or goes on.
- `fn ask_check(&mut self, on: bool)`: The next click says what has to be checked, or it does not any more.
- `fn end(&mut self, eyes: &mut dyn Eyes)`: Stops taking note, for a while or for good.
- `fn take(&mut self, eyes: &mut dyn Eyes) -> Json`: What there is since the last time.
- `fn note(&mut self, eyes: &mut dyn Eyes, raw: Raw)`

**In the file**

- `struct Delphi<'a>`: A program of Delphi, that is asked from inside. The dialogs of Windows that it opens are not of Delphi: they are seen as those of any other program, and their controls have the numbers below `OUTSIDE`, where no object can be.

**`Delphi<'a>`**

- `fn new(rt: &'a Runtime) -> Delphi<'a>`
- `fn runtime(&self) -> &'a Runtime`

**In the file**

- `fn menu_path(clicked: HWND, at: POINT) -> Option<Option<String>>`: `Main|Sub|Item`: what has been clicked in a menu, with what was open before it; nothing inside, when that does nothing by itself. `None`: the menu does not answer.

## regexpr.rs

`HISUtils.RegExpr`: the regular expressions of TestComplete, that are those of a library of Delphi, over the ones of here. Those that point back to a part of what
they have found, `\1`, are looked for in `backtrack`.

- `struct RegExpr`

**`RegExpr`**

- `fn new() -> RegExpr`

## report.rs

Test log, printed while running and saved as HTML (for people) and JUnit XML (for CI).

- `enum Level`
- `struct Entry`
- `struct Called`: A routine or a keyword test in progress.
- `struct Look`: `LogAttributes` and the priority of a message: how it is seen, as a script says.
- `enum Link`: What an entry points to.
- `struct Mark`: A control and the place where it is clicked.
- `struct Action`: Something that is going to be done in the program.
- `struct Source`: What a test is in its project, as TestComplete names it.
- `const PICTURES: &str`: Folder with the pictures.
- `const FILES: &str`: The same, with the files that the tests leave with `Log.File`.
- `enum Due`: What has gone over its time.
- `struct TestResult`
- `struct Case`: A test inside of an entry of the plan.
- `struct Counted<'a>`: A test as the summary counts it.
- `fn counted(results: &[TestResult]) -> Vec<Counted<'_>>`: The tests of a run, as TestComplete counts them. One that has others inside does not have their errors: it says that they failed.

**`TestResult`**

- `fn count(&self, level: Level) -> usize`

**In the file**

- `struct Log`

**`Log`**

- `fn new(quiet: bool) -> Log`
- `fn point_out(&self, change: impl FnOnce(&mut Vec<String>)) -> crate::value::Value`: Changes the texts of the indicator, that the status window shows.
- `fn keep_pictures(&self, when: Pictures, folder: &Path)`: When there are pictures, and the folder of the results.
- `fn drop_pictures(&self, folder: &Path)`: Removes the pictures of this run, and nothing else that there may be in their folder.
- `fn as_testcomplete(&self, said: impl FnOnce() -> Option<String>)`: How TestComplete says what comes next, when its log is written.
- `fn hold(&self) -> Option<String>`: Takes what `as_testcomplete` left, for what comes later.
- `fn quiet_action(&self)`: Something is going to be done in the program and nothing is written: the last picture is not of now any more.
- `fn action(&self, said: impl FnOnce() -> Action)`: Something that is going to be done in the program. It has its picture only when each step has it.
- `fn start(&self, project: &str, name: &str)`
- `fn start_from(&self, project: &str, name: &str, source: Source)`
- `fn count_cases(&self)`: From now on, the tests that end are counted, and nothing else.
- `fn end_case(&self, name: &str, from: usize, begun: f64, seconds: f64)`
- `fn finish(&self) -> usize`: Closes the test in progress and returns its number of errors.
- `fn add(&self, level: Level, text: impl Into<String>, detail: impl Into<String>)`
- `fn also(&self, id: usize, all: &[(&str, String)])`: What TestComplete writes besides a message: as errors, and only in its log.
- `fn stopped_by_error(&self)`: The test ends because of an error, and its project says so: TestComplete writes it when the test has ended, after what it does to leave everything as it was.
- `fn was_not(&self, id: usize, text: &str, said: String)`: What was written as done, in the message of that number, has not been done.
- `fn found(&self, ending: &str, data: Vec<u8>)`: What the next error has found in the place of something stored, to be able to keep it. One that is too big is not.
- `fn add_table(&self, text: String, table: Option<String>)`: An error of a table, with what the control had when it is known.
- `fn add_picture(&self, text: String, detail: String, picture: &crate::screen::Picture) -> String`: A message with a picture that the test gives. It is kept whatever pictures there are of the run. Says where its file is, or nothing when this run keeps none.
- `fn add_picture_as(&self, level: Level, text: String, detail: String, picture: &crate::screen::Picture) -> String`
- `fn place_of(&self, source: &Path) -> Option<(String, PathBuf)>`: Where the next file of the test would be kept, from the folder of the results and whole; nothing when this run keeps none.
- `fn add_link(&self, text: String, detail: String, link: Option<Link>)`: A message that points to something.
- `fn late(&self) -> bool`: Whether the test in progress, or the whole run, has gone over its longest time, or somebody wants it to end.
- `fn expired(&self) -> bool`: Whether the whole run has gone over its longest time.
- `fn due(&self) -> Option<Due>`: What has gone over its time. Only once each: what the test does to clean up afterwards still runs.
- `fn stopping(&self) -> bool`: Whether an error has to end the test. Once.
- `fn enter(&self)`: Into a list of steps, one level deeper.
- `fn step(&self, i: usize)`
- `fn leave(&self, by_error: bool)`
- `fn as_case(&self)`: The next folder is that of a test case.
- `fn push_folder(&self, name: &str)`
- `fn new_folder(&self, name: &str, detail: &str) -> Option<usize>`: Its number. What is written does not go in it yet.
- `fn enter_folder(&self, id: Option<usize>)`: One that is not there does not take anything, but it has to be left too.
- `fn highest(&self)`: What comes next has the highest priority, as TestComplete gives to some of its checkpoints.
- `fn lock_events(&self, keep: Option<usize>)`: `LockEvents`, with how many of them are kept; or nothing, `UnlockEvents`.
- `fn how_many(&self, folder: Option<i64>, wanted: impl Fn(&Entry) -> bool) -> usize`: How many messages of a kind there are in the test, or in one of its folders.
- `fn push_own(&self, test: &str)`: A folder that is only of this program, for a called test or a group of steps: TestComplete puts what is said there next to the rest.
- `fn pop_folder(&self)`
- `fn save(&self, folder: &Path, title: &str) -> std::io::Result<()>`

**In the file**

- `fn save_as(log: &Log, title: &str, to: &Path, format: i64, only_this: bool) -> std::io::Result<()>`: `Log.SaveResultsAs`: what there is until now, in the format of that number.
- `fn why_not_run(results: &[TestResult]) -> &'static str`: Why the others did not run: the last one that did says it.
- `fn plain(results: &[TestResult], skipped: &[(String, String)], total: usize) -> String`: The same as on the console. `total`: how many were going to run, when it is known; one that is cut has fewer.
- `fn page(results: &[TestResult], skipped: &[(String, String)], title: &str, folder: &Path, summed: bool) -> Vec<(String, Vec<u8>)>`: The page and its pictures, to keep them together in another file. `folder` is where the pictures are.
- `fn web_archive(files: &[(String, Vec<u8>)]) -> String`: A page and what it needs in a single file, as mail does it. The first one is the page. It has no address, or its own links would leave the file to go there; and the others are called by their number, because without an address only that finds them.
- `fn esc(s: &str) -> String`: Escaped for HTML and XML. Control characters are not valid XML.
- `fn steps(list: &[(String, Vec<usize>)], first: usize, level: &str, then: &str) -> String`: `Outer 2/0 > Inner 4`: for programs, from 0 and with "/"; for people, from 1 and with ".".
- `fn short(results: &[TestResult], title: &str) -> String`: The summary that TestComplete makes with `/ExportSummary`: JUnit, with each project apart and only the errors. The tests that did not run are not in it.
- `fn junit(results: &[TestResult], skipped: &[(String, String)], title: &str, folder: &Path) -> String`: JUnit as Jenkins and GitLab read it: every error of the test, its log, and the pictures as attachments (Jenkins, with the "JUnit Attachments" plugin).
- `fn address(to: &str) -> Option<String>`: What a page can open: an address, or a file by its whole path. Anything else is only said.

## runtime.rs

Interpreter state and execution of DelphiScript.

- `struct Config`

**`Config`**

- `fn patient(&self, time: Duration) -> Duration`: A waiting time in this computer, which may be slower than usual.

**In the file**

- `struct Runtime`
- `struct KeywordFrame`

**`Runtime`**

- `fn project_values(&self) -> Vec<debug::Shown>`: Variables of the project and of its suite, for a pause.
- `fn set_shown(&self, scope: &str, name: &str, text: &str) -> Result<(), String>`: Another value for what `project_values` and those of the test in progress show.
- `fn new(project: Project, config: Config, log: Log) -> Runtime`
- `fn eval(&self, e: &Expr) -> Res<Value>`: Evaluates an expression outside any routine (keyword tests).
- `fn within<T>(&self, asking: bool, run: impl FnOnce() -> T) -> T`: Runs something as the code of a script or, `asking`, as what a step needs to know.
- `fn run_snippet(&self, code: &[Stmt]) -> Res<Value>`: Runs the code of a keyword test. Its value is that of a single expression.
- `fn find_routine(&self, unit: Option<&str>, name: &str) -> Option<Rc<Routine>>`
- `fn call(&self, routine: &Routine, args: Vec<Value>) -> Res<Value>`
- `fn call_ref(&self, routine: &Routine, args: Vec<Value>) -> Res<(Value, Vec<Value>)>`: Returns the result and the final value of the parameters, for the `var` ones.

**In the file**

- `fn binary(op: &str, a: &Value, b: &Value) -> Res<Value>`
- `fn whole(x: i64, y: i64, n: i64) -> Value`: What is done with whole numbers goes round in 32 bits, as in TestComplete, unless one of them already had more: those come from an object.

## said.rs

How TestComplete says in its log what is done. Only sentences that have been seen in its logs, or that differ from one of those in a word:
for the rest, the log keeps the ones of this program.

- `fn action(sort: &str, method: &str, a: &[Value], shown: &str) -> Option<String>`: What a method does on a control. `sort` is what it is: `button`, `check`, `radio`, `combo`, `edit`, `list`... `shown` is what is typed, or what is seen instead of a password.
- `fn already(sort: &str, checked: bool) -> Option<String>`: A box that is already as it is asked for: it is not clicked.
- `fn moved(title: &str) -> String`: A window that has been put in another place.
- `fn shown(title: &str, how: &str) -> String`: A window that has been made as big as the screen, or an icon, or as it was.
- `fn not_closed(title: &str) -> String`: One that is still there when its time is over.
- `fn process_not_closed(name: &str) -> String`
- `fn lost(object: &str) -> String`
- `fn unexpected(title: &str) -> String`
- `const NOT_CLOSED: &str`
- `const PREVENTED: &str`
- `const STOPPED: &str`
- `fn closed(title: &str) -> String`
- `fn activated(title: &str) -> String`
- `fn process_closed(name: &str) -> String`
- `fn request(method: &str, url: &str, code: Option<i64>) -> String`: A request to a server, before it goes and when it has been answered.
- `fn menu(path: &str) -> String`
- `fn tab_is_there(name: &str) -> String`
- `fn started(program: &str, parameters: &str) -> String`
- `fn already_open(program: &str, open: usize, missing: i64) -> String`
- `fn ended(program: &str, terminated: bool) -> String`
- `fn not_open(program: &str) -> String`
- `fn disabled(caption: &str) -> String`
- `const INCOMPLETE_KEYS: &str`
- `fn stored(what: &str, name: &str, ok: bool) -> String`: A stored table, picture or file: `what` is `table`, `region` or `file`.
- `fn property(name: &str, code: i64, expected: &Value, case: bool, ok: bool) -> Option<String>`: A property that has been checked. `code` is the one of the comparison.
- `fn compared(code: i64, actual: &Value, expected: &Value, ok: bool, small: bool) -> Option<String>`: Two values that `CompareProperty` has compared. True and false are written as each language does: in small letters, `small`, but for VBScript and Python.

## scenarios.rs

Scenarios of Gherkin: runs their steps with the functions of the scripts that answer them, and `Features`, that has them for a script.

- `struct Definition`: A function that answers some steps, or something that happens.
- `fn run(rt: &Runtime, name: &str, of: Option<&str>) -> Res<()>`: What an entry of the plan has: `Feature|*` or `Feature|Name of the scenario`.
- `fn tagged(rt: &Runtime, wanted: &Wanted) -> Res<()>`: Runs all those of the project that have some tags.
- `fn features(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value>`: `Features`, that is a global object.

## screen.rs

Pictures of the program's windows, even when other programs cover them.

- `struct Window`
- `fn windows(pid: u32) -> Vec<Window>`: Visible top-level windows of a process, front to back.
- `struct Picture`: Pixels, three bytes each, and where they were on the screen.

**`Picture`**

- `fn png(&self) -> Option<Vec<u8>>`
- `fn part(&self, left: i32, top: i32, width: usize, height: usize) -> Option<Picture>`: A part of it, in coordinates of the screen. Nothing if it is not whole.
- `fn different(&self, other: &Picture, tolerance: u8) -> Option<usize>`: Pixels that are not the same, or nothing if the sizes are not.

**In the file**

- `fn load(path: &std::path::Path) -> Result<Picture, String>`: A stored picture, without its transparency.
- `fn picture(pid: u32) -> Option<Vec<u8>>`
- `struct Seen`: How a program is seen, with its own pixels. One that adapts itself to the scale of the screen has more than those that Windows tells to who does not, as the runner.

**`Seen`**

- `fn plain(picture: Picture) -> Seen`: One of the tests, with the measures of here.
- `fn inside(&self, x: i32, y: i32) -> (i32, i32)`: Where a point of the screen, in the measures of here, is in the picture.
- `fn long(&self, n: i32) -> i32`: Some measure of the program, in the pixels of the picture.
- `fn part(&self, [x, y, width, height]: [i32; 4]) -> Option<Picture>`: What there is in an area of the screen, `x`, `y`, `width` and `height`, without what goes out of the windows.

**In the file**

- `fn capture(pid: u32) -> Option<Seen>`: All the windows of a process.
- `fn real<T>(f: impl FnOnce() -> T) -> T`: With the real pixels of each screen, and not those that Windows says to who does not know their scale.
- `fn desktop() -> Option<Picture>`: All that is on the screens, of any program. Nothing when Windows does not let it be seen, as with the session locked.

## secret.rs

The variables of the `Password` type. As in TestComplete, only `SetText`, `Keys` and `DecryptedValue` get what they have; anything else,
the log too, gets just the name of the variable.

- `struct Password`

**`Password`**

- `fn declared(name: &str, written: String) -> Value`: One of the project or of a test, as it is written there.
- `fn given(name: &str, text: String) -> Value`

**In the file**

- `fn is(v: &Value) -> bool`
- `fn typed(v: &Value) -> Res<String>`: What has to be typed for a value.
- `fn put(all: &mut HashMap<String, Value>, key: String, value: Value)`: Another value for a variable: what is given to a password is one too.

## settings.rs

What is said in the order goes first; then, `conf\runner.ini`, from the folder of the program and with its name; and then, what is
usual. The file is not needed.

- `struct Away`: What a run may keep away from the computer of whoever launches it. Nothing, unless it is asked for.
- `struct Settings`
- `enum Place`: Where the status window goes.
- `struct Formats`: What a run leaves in its folder.
- `enum Pictures`: When a picture of the program is taken.
- `enum Follow`: Whose settings are followed: errors, pauses and windows in the way.
- `enum OnError`: What to do when a test fails.
- `fn parse_list(text: &str) -> Vec<String>`
- `fn parse_folder(text: &str) -> Result<Option<PathBuf>, String>`
- `fn parse_yes(text: &str) -> Result<bool, String>`
- `fn parse_input(text: &str) -> Result<bool, String>`
- `fn parse_patience(text: &str) -> Result<f64, String>`: Never less than usual: it would only bring failures.
- `fn parse_pace(text: &str) -> Result<Duration, String>`: Milliseconds, up to a minute.
- `fn parse_wait(text: &str) -> Result<Duration, String>`: Seconds, with decimals.
- `fn path() -> PathBuf`
- `fn keep(section: &str, key: &str, value: Option<String>)`: Leaves a value in the file, or takes it away. It is only a convenience: when it cannot be written, nothing happens.

**`Settings`**

- `fn load() -> Result<Settings, String>`

**In the file**

- `fn expanded(text: &str) -> PathBuf`: A path with its environment variables.
- `fn undefined(text: &str, what: &str) -> Option<String>`: Why something that names a variable that Windows does not have cannot be done, said so that it is known what to do. `what`: what cannot be done.

## shots.rs

Pictures of a run. They are written as they are taken, by another thread: with one for each step there may be thousands,
and compressing one takes longer than taking it.

- `struct Shots`

**`Shots`**

- `fn new(folder: &Path) -> Shots`
- `fn take(&mut self, name: String, now: bool, capture: impl FnOnce() -> Option<Seen>) -> Option<String>`: The file with how the program is seen now: `name`, or that of the one before when nothing has changed.
- `fn inside(&self, x: i32, y: i32) -> Option<(i32, i32)>`: Where a point of the screen is in the last one.
- `fn keep(&self, name: &str, picture: Picture) -> Option<PathBuf>`: One that somebody asks for, in its own file. Gives where it is.
- `fn stale(&mut self)`: The program is going to change.
- `fn wait(&self)`

## snapshot.rs

A program, a window or a control as it is now, with what is inside of it if it is asked for: for `aqObject.SaveObjectSnapshotToFile`, for `Objects.Save` and for the inspector.

- `fn valued(v: &Value) -> (&'static str, String)`: The type of a value, as TestComplete numbers it, and how it writes it.
- `fn stored(rt: &Runtime, live: &Control, name: String, inside: bool, chosen: &dyn Fn(&str) -> bool, more: &[String]) -> Res<Kept>`: A control for `Objects`, with all that is known of it, and with the category and the kind of what is known to have them. Without what is an object, as TestComplete. `chosen` says what of all that is wanted, and `more` are others that are asked for by their names.
- `fn offered(rt: &Runtime, o: &Rc<dyn Object>, inside: bool) -> Res<String>`: The same for the inspector, as the text of a file: what TestComplete chooses by itself is chosen, and the rest is there to choose from.
- `fn save(rt: &Runtime, a: &[Value]) -> Res<bool>`: `(AObject, FileName, SaveRecursive, SaveAllProperties, AdditionalProperties, SaveFields, SaveMethods, Depth)`

## spreadsheet.rs

The cells of the Excel files, that `openguitest_formats` reads, with the values of the tests.

- `struct Sheet`

**`Sheet`**

- `fn value(&self, row: usize, column: usize) -> Value`
- `fn used(&self) -> (usize, usize, usize, usize)`: First and last row, first and last column; as `UsedRange`.

**In the file**

- `fn read(path: &Path) -> Result<Vec<Sheet>, String>`

## stack.rs

Who called whom when a message is written: the routines, with what they were given, and the keyword tests, as TestComplete says them. The scripts of JavaScript and of Python
say theirs without what they were given, also as there. Those of VBScript, only the names too, and it is measured (`engine::here`); those of JScript say nothing in TestComplete either.

- `fn of(rt: &Runtime, event: &str) -> (Vec<Called>, bool)`: Where a message that is told with an event comes from, the last one first, and whether it says it: `Log.CallStackSettings`.

## status.rs

What the run is doing at each moment. The status window and the local API read it.

- `struct Finished`
- `struct Note`: A message of the log, as it was when it was written.
- `struct Status`
- `fn with<T>(f: impl FnOnce(&mut Status) -> T) -> Option<T>`: Runs with the status, if there is a run in progress.
- `fn begin(total: usize)`
- `fn test(suite: &str, test: &str)`
- `fn result(errors: usize)`
- `fn action(text: impl FnOnce() -> String)`: The text is only made when somebody is going to see it.
- `fn log(e: &Entry)`
- `fn results(folder: &Path)`: Where the results of the run are left.
- `fn error()`
- `fn app(pid: u32, name: &str)`

## steps.rs

Steps that only need their values: files, HTTP requests, counters of time and Excel. What each one does when something goes wrong is what TestComplete
15.86 did (27/12/2026): those that give something end the test, unless a `Try` catches it, and the others leave an error and `False`.

- `fn run(rt: &Runtime, what: &Kind, args: Vec<(&str, Value)>) -> Res<Value>`: What the step leaves for the next one.
- `fn base64(bytes: &[u8]) -> String`

## storage.rs

`Storages`: values that are kept in an INI file, in one of XML, in a binary one or in the registry of Windows, in sections one inside of another. The files are those of
TestComplete, byte by byte: what one writes the other reads.

- `const ROOTS: [(&str, i64); 5]`: The roots, with the numbers that Windows gives them.
- `fn storages(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `Storages.…`

## stores.rs

What a script adds to `Files`, to `Regions`, to `Objects` and to `XML`, and takes away. As TestComplete, it is there at once, and also in the project, in its list; when it has none, only until the run ends.

- `struct Stores`: What has changed since the project was read.

**`Runtime`**

- `fn kept(&self, name: &str) -> Option<PathBuf>`: A picture or a file that is kept, by its name.
- `fn kept_xml(&self, name: &str) -> Option<PathBuf>`
- `fn kept_object(&self, name: &str) -> Option<(String, PathBuf)>`: The file of one of `Objects`.

**In the file**

- `fn files(rt: &Runtime, what: Stored, low: &str, a: &[Value]) -> Option<Res<Value>>`: The methods of `Files`, of `Regions` or of `Objects`, that change its list or go through it.
- `fn keep_object(rt: &Runtime, name: &str, folder: &str, text: &str) -> Res<()>`: Writes one of `Objects` and puts it in the list. One that was there with that name has the new contents and, as in TestComplete, another key. `folder` is where a new one goes, instead of with the others.
- `fn renew_object(file: &Path, rt: &Runtime, name: &str, text: &str) -> Res<()>`: Other contents for one of `Objects`: its place in the list, with its key, stays.
- `fn xml(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`

## tclog.rs

```text
The log as TestComplete keeps it, in the `Log` folder of the suite (`Keeper`), so that it is seen there and here in the
same way; and those that the TestComplete/TestExecute plugin of Jenkins reads (versions 14.10 and later):
  .tclogx  a ZIP with `Description.tcLog`, the totals, and `Summary.dat`, the projects and tests
  .htmlx   a ZIP with the page it shows, `index.htm`, and its pictures
  .mht     the same page and its pictures, in a single file that a browser opens
```

- `fn description(results: &[TestResult], title: &str) -> Vec<u8>`
- `fn export(log: &Log, title: &str, file: &Path, folder: &Path, summed: bool) -> Result<(), String>`: `folder` is that of the results, with the pictures.
- `fn new_id() -> String`
- `fn stamp(date: f64) -> String`: Folder of a run, as TestComplete calls it: `25_12_2026_15_38_36_751`.
- `struct Keeper`: Writes a run in the `Log` folder of a suite while it goes on, and in the list that TestComplete shows.

**`Keeper`**

- `fn new(suite: &Path, results: &Path) -> Keeper`: `results` is where the rest of the run is left: when it is already in the `Log` folder, everything stays together.
- `fn files(&self) -> Vec<(String, Vec<u8>)>`: All that it has written, to take it to another place.
- `fn folder(&self) -> &Path`
- `fn write(&mut self, all: &[TestResult], skipped: &[(String, String)], results: &Path) -> std::io::Result<()>`: Everything that is known now. The files of the tests that have ended are already there.

**In the file**

- `fn relist(suite: &Path) -> Result<usize, String>`: Puts again in the list of a suite, or a project, the runs of this program that are in its `Log` folder and that the list has lost: TestComplete writes it as it had it in memory when it runs something, or when it closes a suite that was open meanwhile. Those of TestComplete are not touched: whoever took them out did it there. Returns how many.
- `fn open_in_testcomplete(suite: &Path) -> bool`: Whether TestComplete has a suite open, by the title of its window: it will lose from its list what is put there meanwhile.
- `fn zip(entries: &[(String, Vec<u8>)]) -> Vec<u8>`: ZIP without compression.
- `fn packed(entries: &[(String, Vec<u8>)], smaller: bool) -> Vec<u8>`: The same, with its files made smaller when it is asked for.

## tested.rs

`TestedApps`: the programs of the project, that a script opens and closes, and also adds, changes and takes away. That lasts until the end of the run: the files of the
project stay as they are.

- `fn call(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>>`

## timers.rs

`Utils.Timers`, `Utils.Enumerator` and `Utils.CreateStubObject`. A timer calls a routine every so often: here there is only one thing at a time, so it is done between two lines or
two steps, and while something is waited for, as in TestComplete.

- `struct Timer`
- `struct Timers`: Those of a test.

**`Timers`**

- `fn forget(&self)`
- `fn next(&self) -> Option<Duration>`: Until the next one, when there is some.

**In the file**

- `fn answer(rt: &Runtime) -> Res<()>`: Calls those whose time has come.
- `fn utils(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`: `Utils.…`, but for what has to do with pictures.

## turn.rs

Only one run at a time in a computer: the tests use the windows, the mouse and the files of all.

- `const BUSY: &str`: The error when another run has the turn and this one does not want to wait.
- `struct Turn(HANDLE)`

**`Turn`**

- `fn take(wait: bool, calm: Duration) -> Result<Turn, String>`: Without waiting, it has to be free for a while, `calm`: between two suites of a queue there are a few seconds without anybody.

**In the file**

- `struct Awake`: While it lasts, Windows neither sleeps nor turns the screen off, and so does not lock the session for being idle. No setting changes, and it ends with the program even if it is cut. Somebody can still lock it.

**`Awake`**

- `fn keep() -> Awake`: It belongs to this thread: it has to be the one of the whole run.

## uia.rs

`inspect` for programs that are not of Delphi: what Windows knows of their controls through UI Automation, that is what readers of the
screen use. It says what each one is, its text, its place and what can be done with it, but nothing of the inside of the program.
The questions and the answers are those of `inspect.rs`.

- `const TYPES: [&str; 41]`
- `struct Seen`
- `fn text(v: &VARIANT) -> String`
- `fn type_name(id: i32) -> String`
- `fn clr_of_window(window: HWND) -> Result<Option<String>, ()>`: The type of a control of WinForms, by the message with which its own tools ask for it: it writes the answer in its memory. Nothing when it is not one of them, and an error when it has not answered in time.
- `fn last_part(whole: &str) -> &str`: A type without its spaces, nor the type that it is in.
- `fn window_of(e: &IUIAutomationElement) -> Option<HWND>`: The window that a control has for itself.
- `fn said(e: &windows::core::Error) -> String`: What an error of UI Automation means. For its own ones, Windows has no text or gives that of something else with the same number.

**`Seen`**

- `fn new(pid: u32) -> Win<Seen>`
- `fn refuse(&self, e: &windows::core::Error)`: Keeps why nothing could be asked, unless it is that the control is no longer there: that is an answer.
- `fn of_window(&self, h: HWND) -> Option<IUIAutomationElement>`: A window, when it is still open and UI Automation gives it.
- `fn windows(&self) -> Win<Vec<IUIAutomationElement>>`: The windows of the program that nobody owns: the others are inside of their owner. Windows knows them at once. The accessibility asks every program with a window which one it is, and that takes more than a second: only when there is none, as with those that are not usual windows.
- `fn identity(&self, e: &IUIAutomationElement) -> Vec<i32>`: What the accessibility tells it apart by.
- `fn number(&mut self, e: &IUIAutomationElement) -> u64`
- `fn numbered(&self, n: u32) -> Option<IUIAutomationElement>`: One that has already been given a number.
- `fn clr(e: &IUIAutomationElement) -> Result<Option<String>, ()>`: The type of a control of .NET, `System.Windows.Forms.RadioButton`. One of WinForms says it to who asks its window; WPF only says the last part of its name. An error when its window has not answered in time.
- `fn knows(name: &str) -> bool`: Whether it is one of those that `property` answers.
- `fn property(e: &IUIAutomationElement, name: &str) -> Option<String>`
- `fn answer(&mut self, q: &Json) -> Result<Json, String>`: As it is asked in `inspect.rs`.

**In the file**

- `fn is_top(e: &IUIAutomationElement) -> bool`: Whether it is a window by itself, and not a part of another one.
- `fn suits(pid: u32) -> bool`: Whether a process has to be looked at in this way: all but those of Delphi, of 32 bits.
- `fn serve(pid: u32) -> Result<bool, String>`

## value.rs

Values handled by scripts and keyword tests. DelphiScript variables are all variants.

- `enum Value`
- `enum Flow`: Why the execution of a statement was interrupted.
- `type Res<T> = Result<T, Flow>`
- `fn fail<T>(message: impl Into<String>) -> Res<T>`
- `trait Object`: Anything a script can reach with a dot. DelphiScript does not tell a property from a call without parentheses, so reading and calling are the same operation.

**`Value`**

- `fn str(s: impl AsRef<str>) -> Value`
- `fn obj(o: impl Object + 'static) -> Value`
- `fn is_empty(&self) -> bool`
- `fn is_text(&self) -> bool`
- `fn text(&self) -> String`
- `fn number(&self) -> Option<f64>`
- `fn to_float(&self) -> Res<f64>`
- `fn to_int(&self) -> Res<i64>`
- `fn truthy(&self) -> Res<bool>`
- `fn same(&self, other: &Value) -> bool`: Variant equality: a number and its text are the same value.
- `fn compare(&self, other: &Value) -> Res<Ordering>`

**In the file**

- `fn ranked(a: &Value, b: &Value) -> Option<Ordering>`: How two values that are not objects, dates nor nulls go, in the scripts of DelphiScript and in the conditions of the steps: two texts by their letters; a text with a number, or with a true or a false, as what it says; and true is greater than false, but with a number it is -1. Nothing when the text does not say a number.
- `fn plain(a: &Value, b: &Value) -> bool`: Whether both are of those that `ranked` knows.
- `fn asked_number(v: &Value) -> Option<f64>`: As a number, with the texts read as Windows does.
- `fn yes_or_no(v: &Value) -> Option<bool>`: As a true or a false: a number, unless it is zero, also when it is written in a text.
- `const SPANISH: u32`: Spanish of Spain.
- `const AS_IT_COMES: u32`: Without what the user has changed of it: the same in every computer.
- `fn read_number(text: &str) -> Option<f64>`: A text that a script asks to turn into a number, as Windows does it for TestComplete: `12.5` is 125 where the point is of the thousands, and 12.5 where it is of the decimals. A comma is always of the decimals, as in the numbers that are written here. `€ 1.234,50` and `1e3` are numbers too.
- `fn parse_float(s: &str) -> Option<f64>`

## wmi.rs

`WMI`: what Windows says of the computer. Only of this one: with another, nothing is asked.

- `fn call(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>>`
- `fn assign(name: &str, value: &Value) -> Res<()>`

## workbook.rs

Writes cells in `.xlsx` files, without Excel: the four Excel steps. Only what changes is touched; the rest of the file is copied as it is.

- `fn place(cell: &str) -> P<(String, usize, usize)>`: `Sheet1!B2` or `'My sheet'!B2`: its sheet, that has to be said, its row and its column, from 1.
- `fn column(letters: &str) -> Option<usize>`: Number of a column by its letters.
- `fn find<'a>(all: &'a [Sheet], name: Option<&str>) -> P<&'a Sheet>`: The sheet that is said or, without a name, the first one. The case of its name counts, as in TestComplete.
- `fn next_row(sheet: Option<&Sheet>) -> usize`: Row after the last one with something, and first one of a sheet that has nothing.
- `fn write(from: &Path, to: &Path, sheet: Option<&str>, cells: &[(usize, usize, Value)], make: bool) -> P<()>`: Writes some cells of a sheet, by their row and column. `from` is the file as it is, and `to`, where it is left: a new one when it is not there. With `make`, the sheet too.
- `fn differences(stored: &[Sheet], actual: &[Sheet]) -> Vec<String>`: What is not the same in two workbooks, cell by cell. The formats do not count.

## xmlcheck.rs

`XML Checkpoint`: compares an XML document with a stored one, node by node.

- `fn differences(stored: &str, actual: &str, o: Options) -> Result<Vec<String>, String>`: What is not the same, each one with its place. As in TestComplete 15.86 (measured on 27/12/2026), only the spaces between the nodes do not count: comments, instructions, the declaration of the document, the order of the attributes and whether a text is in a `CDATA` do.
