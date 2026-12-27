# The runner, from the inside

## From a suite to a run

1. **`main.rs`** reads the command line, or that of TestExecute (`compat.rs`), and joins it with `runner.ini` (`settings.rs`). The command line goes first, then the file, then what is usual.
2. **`turn.rs`** waits for its turn: only one run at a time in each computer.
3. **`project.rs`** loads each project: `suite::Project` of `formats` becomes a `Project` with everything ready. Values become `Value`, expressions are parsed, and what is turned off is left out. A step becomes an `Op`, with its `Kind` and its steps inside.
4. **`pass()`**, in `main.rs`, goes through the projects and their entries. For each one it starts a result in the log, sets the longest times, calls `begin_test`, runs it, calls `end_test`, and decides what the errors stop.
5. The log is saved after each entry: a run that is cut keeps what it did.

`runner check` does the first three steps and then `check.rs` goes through everything that was read, to say what is not implemented, what is missing and what is not in the name mapping.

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

| File | Objects |
|---|---|
| `host.rs` | `Log`, `aqString`, `aqConvert`, `aqDateTime`, `aqHttp`, `Project`, `Runner`, `Options`… |
| `aq.rs` | `aqFile`, `aqFileSystem`, `aqObject`, `aqPerformance`, `aqTestCase`… |
| `app.rs` | `Aliases`, `Sys`, `NameMapping`, `TestedApps`, `Regions`, and the controls |
| `data.rs` | `DDT`, and the variables that are a table: `DataVariable` reads its rows from a CSV, from a sheet or, with `com::rows`, from a database, when they are first needed and each time the loop begins |
| `com.rs`, `pdf.rs` | COM objects, and what is read of a PDF |

`formats/src/members.rs` lists what each object has. `check` says with it what is not implemented, and the editor offers it. A function that is added to one of these files has to be added there too.

## Keyword tests

`keyword.rs` runs the operations. `block()` goes into a list of steps, and `in_order()` through them, because some depend on the one before: `Else` on its `If`, `Catch` and `Finally` on their `Try`. The rest are in `step()`, and those that only need their values, in
`steps.rs`. Each test in progress has a `KeywordFrame`: its parameters, its variables and the last result.

- **Positions:** `rt.log.steps` has where each test in progress is, as indexes from the outside in. That is how an error says its step, and what the editor uses to go to it.
- **`Part`** is a piece of a test, from one step to another. It is what `--from` and `--to` give, and also how a jump begins again: the steps that contain the first one are entered whatever their condition says.
- **What goes wrong:** an action on the screen that cannot be done is an error in the log and the test goes on, as in TestComplete. What a script does wrong is a `Flow::Error`.

## Controls

A test names a control by its alias. `namemap.rs` says how that one is recognised, and `app.rs` looks for it each time that it is used, until it appears or the longest wait is over. What is found is a `Place`:

| `Place` | What it is | Who knows it |
|---|---|---|
| `Delphi` | An object of a program made with Delphi | The agent; what is only of Delphi is in `app/vcl.rs` |
| `Window` | A window of Windows, such as a dialog | `app/win.rs` |
| `Seen` | A control of any other program | UI Automation: `app/seen.rs` and `uia.rs` |

Before each action, `app.rs` waits for the program to be idle, for the control to be visible and enabled, and looks at whether another window is in the way. After it, it is noted that nobody has waited for the result yet (`unsettled`): the next one that needs it, waits. There
are no fixed pauses. With `--input physical` the actions go through `app/hand.rs`, with the real mouse and keyboard.

**The agent** is loaded with `CreateRemoteThread` when the program has its first window. It makes a hidden window in the main thread and runs there each request, with the same calls that the program would make. It reads the type information that Delphi keeps to find members by
their name, and catches the exceptions of the program, that come back as an error of the request.

## The log

`report.rs` has the results in memory and writes them as text, HTML and JUnit. `tclog.rs` writes the log of TestComplete, in the `Log` folder of the suite, and the files that its Jenkins plugin reads.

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

## Other pieces

| File | What it is |
|---|---|
| `api.rs`, `status.rs`, `overlay.rs` | What the run is doing now, through HTTP and in the small window over the others |
| `debug.rs` | Stopping between two steps or two lines |
| `inspect.rs`, `record.rs` | The object inspector and the recording, for the editor |
| `filling.rs` | Controls that are used and are not in the map: they are added at the end |
| `spreadsheet.rs`, `workbook.rs` | Reading `.xls` and `.xlsx`, that is in `formats` because the editor needs it too, and writing `.xlsx`, without Excel. Writing replaces only the cells that change; the order of calculation is removed when a formula goes, and Excel is told to calculate again |
| `xmlcheck.rs` | Comparing two XML documents |
| `guard.rs`, `secret.rs` | Keeping the tests in this computer, when it is asked for, and the passwords out of the log |

## Adding something

- **A step:** `Kind` and its identifier in `formats/src/keyword.rs`; how it is said in `describe.rs`; its shape in `templates.xml`, taken from a file that TestComplete has saved, and its place in `steps.rs`; its operation in `runner/src/project.rs`; and what it does, in
  `runner/src/steps.rs` when it only needs its values, or in `keyword.rs`.
- **A function:** in the file of its object, and in `members.rs`.
- **Another kind of program:** another `Place`, a file like `app/vcl.rs` or `app/seen.rs`, and the questions of `inspect.rs` answered for it.
