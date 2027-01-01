# The runner, from the inside

## From a suite to a run

1. **`main.rs`** reads the command line, or that of TestExecute (`compat.rs`), and joins it with `runner.ini` (`settings.rs`). The command line goes first, then the file, then what is usual.
2. **`turn.rs`** waits for its turn: only one run at a time in each computer.
3. **`project.rs`** loads each project: `suite::Project` of `formats` becomes a `Project` with everything ready. Values become `Value`, expressions are parsed, and what is turned off is left out. A step becomes an `Op`, with its `Kind` and its steps inside.
4. **`pass()`**, in `main.rs`, goes through the projects and their entries. For each one it starts a result in the log, sets the longest times, calls `begin_test`, runs it, calls `end_test`, and decides what the errors stop. For `--retry`, `again.rs` notes what each test that fails needs to be repeated: which test opened the program, by when its process began, and which one closed it.
5. The log is saved after each entry: a run that is cut keeps what it did.

`OpenGUITestRunner check` does the first three steps and then `check.rs` goes through everything that was read, to say what is not implemented, what is missing and what is not in the name mapping.

## State: `Runtime`

One for each project (`runtime.rs`). It has the project, the log, the agent, the variables, the keyword tests in progress and what the helpers need to remember. It is not shared between threads, so nearly everything is a `Cell` or a `RefCell`, borrowed for as little as
possible: a handler of an event, or a script called from a step, can come back to any of them.

**Values** (`value.rs`): `Value` is what a variable of a script can have. `Value::Obj` is anything that implements `Object`: `invoke` reads a property or calls a method, that in DelphiScript are the same thing, and `assign` writes one.

**Interrupting:** what runs returns `Res<T>`, whose error is a `Flow`:

| `Flow` | What it is | Who takes it |
|---|---|---|
| `Error` | An exception of a script, or something that a step cannot do | `try` of a script, `Catch` of a test; if not, the entry of the plan ends with an error |
| `Break`, `Continue`, `Exit` | Those of DelphiScript | Its loop or its routine. `Return` of a keyword test is an `Exit` |
| `Jump` | `Go to Label`, on its way to the steps that have it | `steps()` of `keyword.rs`, that begins again from there |
| `Stop` | `Runner.Stop`, a longest time, or the first error when that is what is wanted | `pass()` |

## Scripts

`formats/src/syntax.rs` parses a unit into routines and statements, and `runtime.rs` goes through them. The language is the DelphiScript that suites have, with its oddities: everything is a variant, `and` between a number and a boolean goes bit by bit, a point separates thousands
in a text that is read as a number. Names without an object are looked for in the routine, its unit, the units of its `uses`, the functions of `host.rs` and its global objects.

**Other languages:** a unit of another language has its routines without a body, and its code in `Unit::foreign`, with the names of its variables. `engine::call` takes each one to its engine the first time that one of its routines is called:

- **JScript and VBScript**, in `engine.rs`: the engine that Windows has for its language (`IActiveScript`), one for each unit.
- **JavaScript**, in `chakra.rs`: `chakra.dll` and its interface for programs (JsRT), because by `IActiveScript` that engine ends the process. The library is loaded when it is needed, so that a Windows without it runs the rest. There is one engine for all the units of a project: each one is a function that receives `module` and `exports`, inside of a `with`
  that has what it sees of the others, and gives back how to reach its names. What a promise leaves runs before the routine ends, and that of an `async` routine is its result; when it fails it is only a warning, because TestComplete says nothing. Each code needs its own number: without it, the errors do not say their unit.
- **Python**, in `python.rs` and `python.py`: a process of its own, one for each project, that speaks with the runner by its standard input and output, with a message of JSON in each line. While one side waits for its answer, the other can ask it something. An object of ours is a number there. A name of an object
  can be a property or a method and the runner does not tell them apart, so the code is changed before it runs: what is only read, `a.b`, is asked for; what is called or has brackets waits for them.

Our objects are given as `IDispatch` (`Bridge`), and come back as they were. The engines carry nothing of ours, so the project that is running is in a variable of the thread. The lists of Windows go to JavaScript as lists of its own. In VBScript a parameter goes by reference unless it says `ByVal`, and what a routine leaves in it goes back to whoever called it.

**What stops a run** is kept apart: a script that catches its errors must not go on. The engines ask nobody while they run, so `limit.rs` has a thread that looks at the clock and cuts them, that is the only thing that can be asked of them from another one. After it, the engines of JScript and VBScript are of no use, and Python has no process: others take their place, with
their variables as at the beginning.

**Pauses.** Those engines do not say where they are either. With `--debug`, `stops.rs` of `formats` puts a call before each statement, in the same line so that the errors say theirs. In JavaScript and JScript the call carries a function that calculates something there. VBScript cannot give that: while the call says so, the script itself executes what the
runner leaves in `$code` and asks again (`basic_at`). If the changed code cannot be read, the script runs as it is, without pauses. Python has its own way, `sys.settrace`. `debug::Pause` is what they share with DelphiScript. A breakpoint with a condition begins a pause that nobody sees, calculates it in the same way and goes on when it is false: in VBScript that is one more turn of `basic_at` (`Still::wonder`).

**Stopping from Studio.** The order `stop` does the same as the button of the window of the run: it ends at the next step, or cuts what a script is doing in a second, and the results are written. Studio only closes the runner when it had not begun, when it is asked twice or after 40 seconds.

**Where a script of VBScript is.** Its engine does not say it either, and the messages of the log need it, with who called whom. Without `--debug`, `stops::traced` puts `[$l]=12:` before the statements that may call something: only a variable of the script gets a value, that costs some 30 ns in each line. `$in` and `$out` ask the runner for something when a
procedure begins and ends, some 5 µs each time. The runner reads `$l` when somebody has to know it, when a message is written or another routine is called (`engine::here`); a procedure that ended with an error that the script caught did not say that it was over, and it goes away when the line is of another one.

**What nobody waits for.** `Runner.CallObjectMethodAsync` goes through the object as any other call, with a mark (`apart.rs`). When it gets to where the program itself is asked, `begin` goes in the place of `get` or `set`: the agent of Delphi, that of Java or `Door.cs` begin it in the thread of the window, give a number and go on attending. `ended`, with that number, says whether it is
over and what came out of it. What does not get there, as a click or an object of the runner, has already ended. What goes wrong is an error where the script asks for the result, and at the end of the test when it does not ask.

**Objects that do not exist.** In a script, using one is not an exception, in any language: it is an error in the log, and the script goes on (`absent.rs`).

- Whoever looks for an object says that it is not there with `lost`, that is an error like the others with a mark (`Runtime::lost`). It goes up to where the script asked for something, `asked` or `assigned`, in the interpreter of DelphiScript, in the `Bridge` of the engines and in the answers to Python. There it is written, *The object "…" does not exist.*, with what was
  asked for and why, and the script gets an `Absent`.
- An `Absent` is nothing as a value: false, zero and an empty text. Its `Exists` is `False`; what gives another object, as `Window`, is another `Absent` without saying anything; and any other use of it, or giving it a value, is another error. Its `Name` is the text `Non-existent object`, and `aqObject.CheckProperty` has an error of its own and gives `False`.
- `Sys.Process` looks for its process at once, for as long as the longest wait, and says it by itself: *The process "…" was not found.* So do `Window`, `VCLObject`, `WinFormsObject`, `WPFObject` and `UIAObject` in a program that is open, also when only their `Exists` is asked for. `WaitProcess`, `WaitWindow`… and `FindChild` say nothing.
- What a control or a process does not have, *Unable to find the object …*, is the same: the error of whoever reads it (`has no '…'`) is recognised by the name that was asked for. It is not so in the objects of TestComplete, as `aqString`: there it is an exception, because it may be something that is missing here.
- With `Stop on error`, the run stops at the next line, as with any other error of the log.
- What a step of a keyword test needs to know, as its condition or its parameters, is not a script (`Runtime::asking`): there it is still an error that comes back, because the step waits for the object, or knows what to do without it. The routine that such a step calls is a script again. Neither is what is looked at in a pause.

The steps of a keyword test say their language too (`LangId`): what is not only the path to an object is an `Expr::Foreign`, and `engine::eval` asks its engine. `engine::syntax` says what is not right in a text without running it, for `check`, and for the editor with `OpenGUITestRunner syntax`.
A script like these can make objects of Windows that nobody watches, so it is not run with `only_local` nor with `files`.

| File | Objects |
|---|---|
| `host.rs` | `Log`, `aqString`, `aqConvert`, `aqDateTime`, `aqHttp`, `Project`, `Runner`, `Options`… |
| `aq.rs` | `aqFile`, `aqFileSystem`, `aqObject`, `aqPerformance`, `aqTestCase`… |
| `app.rs` | `Aliases`, `Sys`, `NameMapping`, `TestedApps`, `Regions`, and the controls |
| `app/given.rs` | `wValue`, `wDate` and `wTime`. Windows does not tell a program about a date that comes in a message, so after putting it one part goes up and comes back, as with the arrows |
| `data.rs` | `DDT`, and the variables that are a table: `DataVariable` reads its rows from a CSV, from a sheet or, with `com::rows`, from a database, when they are first needed and each time the loop begins |
| `objects.rs` | `Objects`: compares a control with one that is kept. What is read is asked through `Live`, so that the tests can do it without a program. Of a control of .NET, its own properties go before those of the accessibility with the same name |
| `snapshot.rs` | A control as a file of `Objects`: for `Save`, for `aqObject.SaveObjectSnapshotToFile` and for the inspector (`store`), that offers all it has with the usual ones chosen |
| `stores.rs` | What a script adds to `Files`, `Regions`, `Objects` and `XML`, and takes away |
| `pictures.rs` | `Utils`, the pictures that a script has, and how two of them are compared: `Regions.Compare` and the step |
| `pixels.rs` | The pictures in BMP, JPEG, TIFF, GIF and ICO, that Windows reads and writes |
| `ocr.rs` | `OCR`: the texts that Windows reads in a picture, in blocks, the steps `OCR Action` and `OCR Checkpoint`, and the tables that are deduced from where each block is |
| `images.rs` | `ImageRepository` and the step `Image Based Action`: where a picture is inside of another one, with its tolerance, and what is done there |
| `native.rs` | `Win32API`, with `win32.txt`, and `DLL`: the types, the structures and what is given to each function. Those of Windows are called from the runner itself |
| `library.rs` | The libraries of `DLL`, each kind in its program. A call may stop half way: a function that calls a routine of the script says `CALLS`, with what the routine takes and how the structures are at that moment; the runner runs it, answers whatever else it asks for in between, and says `RETURN`. What the library is given as a function is a `Hook` (`library/src/host.rs`), a few bytes of code made for it, that knows who has to be told; those of `Win32API` are the same, without another program |
| `classes.rs` | `JavaClasses`: opens a Java with `agent/java/Classes.java`, that is in `agent.jar`, and talks to it by its input and its output. What is asked and what is given back are the same as in `dotNET`, in `net.rs`, and each thing of Java is a number too. One of its methods is called as a class or an interface that anybody can use has it, when its own is closed by its module |
| `clr.rs` | Gets into a program of .NET, for what the accessibility does not tell. The runtime is asked to load `net.dll` from a thread that is started in the program, as its hosts do: `GetCLRRuntimeHost` of `coreclr.dll`, or `CorBindToRuntimeEx` of `mscoree.dll`, and `ExecuteInDefaultAppDomain`. `Door.cs` answers by a pipe, does all in the thread of the window, and gives back the turn when a method has opened a dialog. A control of WPF is told by the number of its automation peer |
| `alike.rs` | The same picture with the screen at another scale: how alike it is, whole and in pieces. Its limits come from the two captures of `scales\`, and its tests use them |
| `machine.rs` | What `Sys` and `Sys.Desktop` say of the computer |
| `com.rs` | COM objects |
| `pdf.rs` | `PDF`, and the classes of PDFBox. The PDF itself is read by `formats/src/pdf.rs`, because Studio needs it too: `text()` gives the pages as PDFBox, and `content()` each text with its place, as TestComplete |

`formats/src/members.rs` lists what each object has. `check` says with it what is not implemented, and the editor offers it. A function that is added to one of these files has to be added there too.

## Keyword tests

`keyword.rs` runs the operations. `block()` goes into a list of steps, and `in_order()` through them, because some depend on the one before: `Else` on its `If`, `Catch` and `Finally` on their `Try`. The rest are in `step()`, and those that only need their values, in
`steps.rs`. Each test in progress has a `KeywordFrame`: its parameters, its variables and the last result.

- **Positions:** `rt.log.steps` has where each test in progress is, as indexes from the outside in. That is how an error says its step, and what the editor uses to go to it.
- **`Part`** is a piece of a test, from one step to another. It is what `--from` and `--to` give, and also how a jump begins again: the steps that contain the first one are entered whatever their condition says.
- **What goes wrong:** an action on the screen that cannot be done is an error in the log and the test goes on, as in TestComplete. What a script does wrong is a `Flow::Error`.
- **A step that is not known** is a `Kind::Unknown`, made in `project.rs` with what it contains, that is only counted and looked at by `check`. When it is reached it writes its error, also with the log turned off, and leaves a `Lost` as the last result: whoever reads it fails, instead of taking that of an earlier step.

## Controls

A test names a control by its alias. `namemap.rs` says how that one is recognised, and `app.rs` looks for it each time that it is used, until it appears or the longest wait is over. What is found is a `Place`:

| `Place` | What it is | Who knows it |
|---|---|---|
| `Delphi` | An object of a program made with Delphi | The agent; what is only of Delphi is in `app/vcl.rs` |
| `Window` | A window of Windows, such as a dialog | `app/win.rs` |
| `Java` | An object of a program with JavaFX, Swing, AWT or SWT | Its own agent: `app/fx.rs`, `jvm.rs` and `agent/java` |
| `Seen` | A control of any other program | UI Automation: `app/seen.rs` and `uia.rs` |

Before each action, `app.rs` waits for the program to be idle, for the control to be visible and enabled, and looks at whether another window is in the way. After it, it is noted that nobody has waited for the result yet (`unsettled`): the next one that needs it, waits. There
are no fixed pauses. With `--input physical` the actions go through `app/hand.rs`, with the real mouse and keyboard.

**A control of .NET by its type** (`Types`, in `app/seen.rs`): the accessibility does not say it. Each window of WinForms is asked with `WM_GETCONTROLTYPE`, after all the rest of what the map says is right, and for a window of twenty controls it is about 4 ms more. The whole types of WPF are asked from inside, all those of the program at once (`types`, in `Door.cs`), and only if one is needed. They are kept with what has been read of the window, and asked again when it is read again. A window that does not answer in a second ends that look, and the log says it.

**What the map has around a control** (`loose`, in `app/seen.rs`): a level that is only told by its type narrows where the next one is looked for, if it is found. The accessibility does not show the panels of WPF, as a `Grid`, and a map may tell a level by something that is not known here, as `WPFControlOrdinalNo`: it is left out, and what it has is looked for in what contains it, with those by name that go before it. If there are then several that are as good, the first one is used, with a warning. A level left out because there is none may have just come, and the window is read again; not when its type is there and has nothing for the accessibility, nor when the windows of the program and, in WPF, all that they have are as they were (`State`). If the control is then found in another place, a warning says it. A window of WPF told by `RootVisual.ClrClassName` and its title has to be one of those that are open (`told_windows`). In what is looked for itself, nothing is left out.

**The menus of WinForms** are used with messages of the mouse, as its buttons: with an order of UI Automation, a window that has to be closed before going on would leave the program without answering any other. Their entries do not say that they are of WinForms, nor whether they are seen, and are there when the menu is folded: it is unfolded with a click, and
what counts is which window there is where the entry is (`unfold` and `unfolded`, in `app/seen.rs`), also with another program over it: messages get there all the same. An order is never given instead. One that opened a dialog with it left every control of the program without being found, 8 seconds each time, until the dialog was closed.

**What UI Automation refuses** is not that there is nothing. While something is looked for, `Seen::refuse` keeps its error, but for the one that says that the control is no longer there. If in the end it is not found, the error of the log says it (`not_seen`, in `app.rs`); when it was only asked whether it exists, a warning does (`doubted`), once. An empty list or grid is an error then, and not an empty one (`all_of_it`).

**With the session locked** no program can come to the front, and UI Automation spends 2 seconds trying it before each order and each change of the focus. A control with a window of its own, as those of WinForms, is given the focus with the keyboard of its thread instead (`focus_behind`), and a text is written without asking for the focus again. A control of WPF has no window, so its 2 seconds are waited for (`HELD_BACK`), and its menus are not unfolded.

**A modal window in the way** is waited for before the action is written in the log (`let_through`, in `app.rs`): if it does not close, there is only the error, as in TestComplete; if it does, the picture of the action is taken afterwards, without that window. Swing does not disable for Windows the one that waits, so it is asked inside (`waits`).

**The windows of a program** are asked to Windows, and each one is taken to UI Automation (`Seen::windows`). Asking it for them goes through all those of the desktop, and each of its programs has to answer.

**The agent** is loaded with `CreateRemoteThread` when the program has its first window. It makes a hidden window in the main thread and runs there each request, with the same calls that the program would make. It reads the type information that Delphi keeps to find members by
their name, and catches the exceptions of the program, that come back as an error of the request.

**The agent for JavaFX** gets in as the tools of Java itself do: `jvm.rs` calls `JVM_EnqueueOperation`, that is in `jvm.dll`, in a thread that is started inside of the program, and asks it to load `agent.jar`. It does so in 32 bits too, with a call as that Windows makes them. The agent connects to a pipe that the runner has made, answers through it with the same encoding as the
other one, and ends when the pipe is closed. It is loaded again by the next run. It names the classes of JavaFX by reflection, so that the same `.jar` does for all the versions, and asks Java to open to it the packages that say which window of Windows each stage has and that receive the mouse.

- Each request runs in the thread of JavaFX. One that has not begun in a second is given up and answered as `busy`: the runner repeats it for as long as it would wait for any program.
- `all` gives the whole tree at once, only with what is in that of TestComplete. Looking for something in it, naming it and counting is in `fx.rs`.
- While a control is waited for, it is looked for again by its name (`Runtime::used`): a program may make its screen again, and then the control that was found is gone, or stays hidden behind the new one.
- `app/fx_look.rs` is what the inspector and the recording ask. The map needs more than a class and a name to tell one of these controls, so its class says all of it: `JavaFX:javafx.scene.control.Button/2/twin/save` (`mapping.rs`).
- The positions are asked to JavaFX in its own units, and the scale is how much bigger the window is than its scene.
- The buttons of the mouse go in by `SceneHelper.processMouseEvent`, where JavaFX receives what the real mouse does. Messages of Windows do not do: JavaFX asks Windows which buttons are down, and Windows says at once that the mouse, that is in another place, has left the window. Each event is left for later (`runLater`), because what a click does may not end until a window is closed.
  The keys do go as messages.

**Swing and AWT** use the same agent and the same requests, that `Swing.java` answers in their own thread. `agent.rs` keeps what a program is made with (`made`), and `fx.rs` asks it where they are not the same: the names, the classes, and what is only drawn. A cell of a table or a row of a tree is not a control there, so `cell` gives where it is and the click goes to that place. The mouse goes in by the queue of events, over the window, that finds the control as with the real one. The keys go in by the inside too: with another program in front, Swing gives those of Windows to nobody. A button or a list of AWT is a window of Windows (`native`), but Java draws the items of its lists: their position is asked to Java and chosen in Windows.

**SWT** too, with `Swt.java`, that answers in the thread of the `Display` (`asyncExec`, that SWT also attends while a message box or a menu is open). SWT is a library of the program, so all of it is named by reflection.

- **Which one a program has** is said by the agent (`made`), and not by the libraries that it has loaded: many programs have several. It looks for a `Display` with a window that is seen and is not inside of one of AWT; it does not ask for the usual one, because SWT would make it. The runner asks each time that it wants the whole tree, because a program that opens slowly has a `Display` before its windows of Swing, and the agent keeps the answer for everything else. A thread of SWT that does not attend is waited for only once.
- **With both** (`SWT+Swing`) there are two trees, each one asked in its thread (`trees`; `awt` is the question for the second one). `Agent::awt` keeps which numbers are of Swing and AWT, and `made` says of each control what it is made with. What is asked of a control goes by itself to its thread.
- **A program that has inside the agent of an earlier version** does not know that question. Java does not load it again, so it is used as before, by the libraries that it has loaded; one of SWT has to be closed and opened again, and the error says so.
- **The tree is that of the windows** (`in_windows`): the agent says which control each window is, and the runner goes through them in the order of Windows and gives them its text and its position, as TestComplete does. A window that is of no control, as the header of a table, is a part of the one that has it, without a number: it is used as any window. So are the other windows of the program, next to the shells. A `Tree` with columns is inside of another window that SWT makes only for it (`outer`), and here both are one.
- **All its controls are windows of Windows,** so `describe` gives that window, and the mouse and the keyboard are the ones of any other program (`press`). SWT gives its measures without the scale of the screen: it is how much bigger the window is than what SWT says (`spot`).
- **The items are not windows:** `cell` gives where they are, inside of the border, and they are clicked there. A box with a list, some tabs, a slider and a counter are changed by their methods, that do not tell the program: `tell` sends the event that SWT would have sent, and before unfolding an item of a tree or a menu too, that many programs fill then.
- **`Button` is several controls**, by its style: `kinds` adds `org.eclipse.swt.widgets.Button#CHECK` to its classes, and `Text#PASSWORD` and `Shell#BAR` in the same way.
- The menus are chosen inside, without unfolding them, with the texts as Windows shows them. In the recording they are of Windows, and the recorder reads them as in any program.

### Self-healing

`app/heal.rs`, when `locate_ref` is going to say that a control does not exist, and only for an `Alias` that is going to be used: asking whether something exists, or waiting for it, does not replace it. Once it has been replaced, though, it is the other one for everything until the run ends. `instead` goes through what is directly inside of the parent in the map (`below`), leaves out what
is of another class (`KINDS`) or is another node of the map, and gives points to the rest by their texts, `alike`: the same words, without those that only say what a control is, or as many of them that begin alike. The first one needs enough points, and to be ahead of the second. Otherwise `by_picture` compares how each one is
seen with its picture in the map (`NameMap::picture`, `alike::likeness`), and only one can be like it.
The node, with what the control says now, goes to `Runtime::healed`, and `Alias::find` uses it after the map itself: that is how what is inside of a container that has changed is found too.

## The log

`report.rs` has the results in memory and writes them as text, HTML and JUnit. `tclog.rs` writes the log of TestComplete, in the `Log` folder of the suite, and the files that its Jenkins plugin reads.

What is exported apart comes from the same results: `report::short` is the JUnit of `/ExportSummary`, and `report::page` the page and its pictures, that `tclog::export` puts in a ZIP (`.htmlx`) or in a single file (`.mht`, `report::web_archive`). `page::without_summary` is `/NoSummary`.

What goes to the log has two ways, and it matters which one is used:

| Function | For what | Is it told to the events? |
|---|---|---|
| `rt.note`, `rt.action`, `rt.open_folder`, `rt.note_picture`, `rt.note_file`, `rt.note_link` | What TestComplete would write too | Yes: a handler can change it or keep it out |
| `rt.log.add` | What only this program says | No |

`rt.log.as_testcomplete` leaves the sentence of TestComplete for the next entry. The log of here has the sentence of this program, that says more, and the one of TestComplete has both.

`shots.rs` writes the pictures in another thread: taking one is quicker than compressing it.

## Events

`events.rs` keeps the handlers of the project. `tell()` calls all those of an event; `told()` does it for something that is going to be written, with a `LogParams` that they can change. An error in a handler is an error of the test, that goes on. `Runner.Stop` in a handler
is kept in `events.stop`, and `over()`, that is looked at before each step and each line, ends the test. `over()` also looks at the longest times.

**The longest times** are in `Log`, one for each thing that has it: the run, the project, the groups, the entry and the test. `due()` says which one is over, once. Those of the plan are only an error, and the test goes on; those of the runner's own settings end it. That of a group counts from its first
test: `Project::group_limits` says in which groups each test is.

## Other pieces

| File | What it is |
|---|---|
| `api.rs`, `status.rs`, `overlay.rs` | What the run is doing now, through HTTP and in the small window over the others. The texts of `Indicator` are in `Log`, because they last the whole run; the window has a copy of the last one. What its buttons ask for is in `hold.rs`: a pause is only done between two steps or two lines, in `Runtime::between`, and the end of the run where the limits of time are looked at, in `Runtime::over` |
| `debug.rs` | Stopping between two steps or two lines |
| `inspect.rs`, `record.rs` | The object inspector and the recording, for the editor |
| `filling.rs` | Controls that are used and are not in the map: they are added at the end |
| `spreadsheet.rs`, `workbook.rs` | Reading `.xls` and `.xlsx`, that is in `formats` because the editor needs it too, and writing `.xlsx`, without Excel. Writing replaces only the cells that change; the order of calculation is removed when a formula goes, and Excel is told to calculate again |
| `xmlcheck.rs` | Comparing two XML documents |
| `scenarios.rs` | The scenarios of Gherkin, with the functions of the scripts that answer their steps |
| `dataset.rs`, `databases.rs` | The sets of data of `ADO`, as those of Delphi, and the rows of a database that are compared |
| `tested.rs` | `TestedApps` for the scripts |
| `again.rs` | What has to run with a test to repeat it, for `--retry` |
| `apart.rs` | The calls that the program goes on doing while the script does other things |
| `app/looking.rs` | `FindAll`, `FindAllChildren`, `FindEx` and `WaitChild`, of any object |
| `stack.rs` | Who called whom when a message is written |
| `storage.rs` | `Storages`: values in an INI, an XML, a binary file or the registry |
| `alike.rs`, `pixels.rs`, `ocr.rs` | Pictures: finding one at another scale, the formats that are not PNG, and the text that is only drawn |
| `clr.rs`, `net.rs`, `classes.rs` | What gets into a program of .NET, what scripts reach of .NET, and the classes of Java |
| `page.rs`, `export.rs` | `report.html`, and taking a run to another format |
| `guard.rs`, `secret.rs` | Keeping the tests in this computer, when it is asked for, and the passwords out of the log |

## Adding something

- **A step:** `Kind` and its identifier in `formats/src/keyword.rs`; how it is said in `describe.rs`; its shape in `templates.xml`, taken from a file that TestComplete has saved, and its place in `steps.rs`; its operation in `runner/src/project.rs`; and what it does, in
  `runner/src/steps.rs` when it only needs its values, or in `keyword.rs`.
- **A function:** in the file of its object, and in `members.rs`.
- **Another kind of program:** another `Place`, a file like `app/vcl.rs` or `app/seen.rs`, and the questions of `inspect.rs` answered for it.
