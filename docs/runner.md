# OpenGUITest Runner guide

OpenGUITest Runner (`runner.exe`) runs TestComplete suites as they are, without TestComplete or TestExecute.

## Usage

`runner.exe` does everything, with `agent.dll` next to it: the library that it loads in the application to see it from the inside. **The settings** come, in this order, from the command line, from `conf\runner.ini` and
from the defaults. The file is not needed.

```powershell
.\runner.exe run My_Suite      # by its name, or the path of a .pjs or a .mds
.\runner.exe list My_Suite     # the tests that would run
.\runner.exe check My_Suite    # what is missing, without opening the application
.\runner.exe --help
```

`run` runs the tests, and nothing else. It does not reset databases, start services, or open or close the application: the tests do that, if they say so, or whoever launches them.

- **The application** is the one that the name mapping says. The one that is open is used, whether a test opened it or not. If there is none, the step waits for as long as the project says, and fails.
- **If the application is already open** and a test opens it, it is opened again, as in TestComplete, and the first one is still used.
- **`TestedApps` opens what it says:** programs, with their working folder, and `.bat` files, which are waited for at most as long as a control.
- **Scripts do everything they say:** close other programs, copy and delete files, connect to databases and services. With Excel installed, Excel is used; without it, workbooks can still be read, but not saved.
- `--retry`, or `retry=yes` in `runner.ini`, runs the tests with errors again at the end, preceded by the one of the project that opened the application. It says which ones always fail and which ones are unstable; the exit
  code is still 1. What they changed in the database the first time stays changed.
- `--no-wait` ends with code 3, without touching anything, if there is another run in progress.

**To leave alone the computer** of whoever runs the tests there are four options. None is used unless it is asked for:

| Option | In `[Isolation]` | What it does |
|---|---|---|
| `--printers A,B` | `printers` | The application only prints on those: what it sends to another one goes to the last |
| `--hold-documents` | `hold_documents=yes` | The documents and pages that it opens with other programs are noted down, without opening them. A test that waits for the browser will fail |
| `--files <folder>` | `files` | What the tests write out of the folder of the application goes there, and is found there afterwards |
| `--only-local` | `only_local=yes` | The tests do not reach databases or services of other computers. What the application does by itself is up to the firewall |

**When something fails**, what the project and its suite say is done (see [Whose settings are followed](#whose-settings-are-followed)). `--on-error` chooses it for the whole run: `suite` stops everything at the first error,
`project` skips the rest of its project, `test` leaves only that test, and `continue` goes on with everything. The remaining tests appear as not run in the report and in JUnit. When stopping, the clean-up or closing tests do not run either.

If the run goes on after a failure, the windows that the test left open stay as they are. `--close-windows` closes them before the next test, which may change the result of those that follow.

**Controls that are not in the name mapping.** Inside a program or a control that is in it, they are looked for by their Delphi name, and the log says so once per project. When each project ends they are added to its map
(`.tcNM`), with the name that the tests use, if looking for them by their class and name leads to the same control. With `--keep-map` (`fill_map=no`), or if the file is read-only, the map does not change.

**What a run leaves**, with `--formats`, one, several or `all`: `tclog` (the log, in the format of TestComplete), `html` (`report.html`), `junit` (`junit.xml`), `log` (`log.txt`, the same as the console), `tclogx` and `htmlx`
(those of the TestExecute plugin; both together, `testexecute`). By default, `tclog,html,junit`.

**Where:** in the `Log` folder of the suite, one folder for each run, as TestComplete does; when `--project` chooses a single project, in that of the project. The run is also added to its list (`Suite.pjs.tcLogs` or
`Project.mds.tcLogs`), so the runs of both programs are seen together in TestComplete and in Studio. With `--results <folder>`, the rest goes to that folder and `tclog` stays in `Log`.

The messages of that log are the sentences of TestComplete, so that two runs can be compared line by line. Those of OpenGUITest, which say on which control, are in the details, and are what the console, the report and Studio show.

**If TestComplete has the suite open meanwhile**, the run does not appear there: TestComplete writes its list as it had it in memory, and removes what has been added. The runner warns about it. To see the run, close the suite in
TestComplete, execute `runner logs <suite>`, which adds the missing ones again, and open it again. The log is not lost: it is still in its folder.

**Time limit of a test**, with `--max-test <minutes>` (no limit by default): after it, the test fails and the next one runs. Some loops in tests never end if the application is waiting for something.

**Time limit of the whole run**, with `--max-run <seconds>` (no limit by default), or `max_run` in `runner.ini`: after it, the test in progress fails and nothing else is run or repeated. The time spent waiting for another run
to end does not count. It is what `/Timeout` does in the command line of TestExecute. Both limits are checked between steps, lines and pauses: something that does not return, such as a database query, is not interrupted.

**With the real mouse and keyboard:** `--input physical` moves the mouse and types as a person would, like TestExecute. Nobody can touch the computer meanwhile: moving the mouse, or the Pause key, stops the run. It does not
start with the session locked. By default (`direct`), clicks and keys are sent to the application and the computer is free. It can also be set with `input` in `[Run]`. If a list does not open when it is clicked, it is opened with a
message and a warning is left.

**Sleeping and locking:** during a run the computer does not go to sleep or turn off the screen, so it is not locked for being idle either. No setting of Windows is changed, and everything goes back to normal at the end. It does
not prevent anybody from locking it with `Win+L`, and maybe not a policy of your organisation either.

**Status window**: it appears at the top right. It turns red with the first error of the test in progress, and says how many there are. With Ctrl pressed it can be dragged, and it stays there for the next times; Ctrl and a double
click return it to its place. `--window` chooses a corner (`top-right`, `top-left`, `bottom-right`, `bottom-left`), a point (`x,y`) or `no`.

All of this can be fixed in `conf\runner.ini`, in the folder of the program, which explains each setting and says which option it corresponds to. It can also be changed in the settings window of Studio, which runs the tests with the same ones.

`--project`, `--test` and `--skip` choose projects and tests; `--quiet` removes the status window. The exit code is 0 if everything goes well, 1 if a test fails, 2 if it could not run and 3 if there was another run in progress.

### Whose settings are followed

With `--settings project` (the default), those of each project and its suite, as TestComplete does:

| Setting | What it does |
|---|---|
| Auto-wait timeout | The longest wait for a control. Also with the runner's own settings. `--wait` changes it for all projects |
| Delay between events | Pause after each click, key or order to a window. Setting a text (`SetText`, `wText`) does not count |
| On error | Go on, leave that test or stop the project; stopping also cuts the test. A test of the plan can have its own |
| Stop on error of the suite | If a project fails, the following ones do not run |
| Ignore unexpected window | If a modal window still prevents an action when the wait ends, it is an error. When the run does not have to stop, the window is closed: by pressing the control with the focus, `Esc`, `Enter` and its close button, in that order; then the action is done. If it does not close, everything stops (with `--on-error`, only that test). When checked, the action is lost and nothing is said |
| Stop execution | With an unexpected window, everything stops. Not with `--on-error`: the window is closed, and the run goes on or stops as that option says |
| Ignore overlapping window | When not checked, if another window of the application covers the point to be clicked, it is an error and everything stops; with `--on-error`, only that test and what the option says. When checked, the control is clicked |

"On object recognition error" is not told apart: according to the documentation of TestComplete, it only counts when "On error" is to go on, and not for objects of the name mapping. Nor is "Stop and rerun current item": it leaves the
test, without repeating it.

With `--settings own`: no pauses, no window is closed, and the run stops as `on_error` says. `--on-error`, or `on_error` in `runner.ini`, always goes first.

**Pictures:** `--pictures errors` (the default) keeps one in the first three errors of each test; `log`, in everything that is logged; and `steps`, also before each click, key or text, like the Visualizer of TestComplete. Actions
are always logged, with the point that is clicked, the key, the full name of the object and, with `steps`, its frame in the picture. What is typed is logged, except in boxes that hide it. Pictures go to `pictures\` as they are
taken, and equal ones are kept once. A picture of a 1592×1034 window delays the test by about 40 ms and takes about 400 KB. With several windows open it takes longer: in a complete suite, about 260 ms on average. There are at most
1000 per test. The `.htmlx` has them inside.

There is no need to leave the mouse free: clicks are sent to the application as messages.

### Jenkins

There are two outputs, that can be asked for together:

- **Standard:** `junit.xml`, for the `junit` step. With the JUnit Attachments plugin, the pictures appear too.
- Each error says in which test and step it happened: in `report.html`, counting from 1; in `junit.xml`, as the property `error.N.steps` (`Test 2/0 > Inner 4`), counting from 0 and including disabled steps.
  If a table fails, `error.N.table` says which file of the results has what the control contained (`tables/3-12.json`: `{"columns":[…],"rows":[[…]]}`). It is not there if it had more than 5000 rows or had already changed.
- `junit.xml` also says when the run and each test began (`timestamp`), and which projects ran (`projects`, separated by `|`).
- **That of TestExecute:** `--formats testexecute`, the files that its Jenkins plugin reads (format of version 14.10 and later). Tests that did not run appear with a warning, because that format has no such state.
  `--export-log <file>` chooses the name.

The runner also accepts the command line of TestExecute, with its exit codes (0 right, 1 with warnings, 2 with errors, 3 could not run, 4 cut by `/Timeout`), and its own options can be added:

```powershell
runner.exe Suite.pjs /run /exit /project:P /test:"Group|Test" /ExportLog:r.tclogx --results r
```

**Slow nodes.** Tests do not depend on time: before each action the runner waits until the application is free, for as long as it is working. What does have a limit is giving up when something does not appear. On a node short of
resources, `--patience 3` (or `patience=3` in `runner.ini`) multiplies those limits; tests that go well do not take longer. If there are very long tests, raise `--max-test` too.

Each project has in its `.mds` the longest wait for a control ("Auto-wait timeout"), and that is what is used. In those that do not have it, 10 seconds, which `wait` changes in `runner.ini`. `--wait` goes before all of them. The
patience multiplies both. Besides the pause between actions of each project, the runner always waits until the application finishes the step.

To continue a test half way, with the application already open at the right point:

```powershell
.\runner.exe run <suite> --project <project> --exact "<test>" --attach <process> --from 4/1 --to 6
```

`--attach` is only needed if several are open. `4/1` is step 1 inside step 4, counting from 0, as in `error.N.steps` of `junit.xml`. `--to` is optional. A test cannot begin or end inside a loop, and the variables have their
initial value: what the skipped steps calculated is not there.

To imitate a slow node on a fast computer, `--cpu 25` leaves the application 25 % of a core. It is useful to find steps that only work when the application is fast. It does not imitate a slow disk or database.

**Limitations with Jenkins.** It has not been tested in a real installation. The plugin looks for TestExecute in the Windows registry (`HKLM\SOFTWARE\SmartBear\TestExecute\<version>\Setup`), so by itself it does not find this
program. `/unit`, `/routine`, `/tags`, `/test:KeywordTests|...` and the `.mht` log are not implemented. The Jenkins agent needs an open Windows session.

### Following a run

A read-only API, at `http://localhost:11437`: `/status` (test, action in progress and how long it has taken, results and last messages), `/windows` (open windows of the application) and `/picture` (screenshot).

### Data, PDF and keys

- `DDT.ExcelDriver` and `DDT.CSVDriver` go through the rows of a sheet or of a `.csv`, whose first row has the names of the columns. In a `.csv`, the separator is the most frequent one in that row: comma, semicolon or tab. A
  project variable created with the type `Table` is filled from the script.
- Variables of type `Password` only give their value to `SetText`, to `Keys` and with `DecryptedValue`; in the log and everywhere else their name appears. The value is read from the project, where it is as TestComplete 15 writes it;
  if it cannot be read, the test fails and says so.
- `aqString`, `aqConvert`, `aqDateTime`, `aqFile`, `aqFileSystem`, `aqObject`, `aqUtils`, `aqEnvironment`, `aqPerformance` and `aqTestCase` work as the documentation of TestComplete says. Those that change the computer (time,
  language, network drives, restarting) are left out on purpose; binary files and the lists of members of an object are missing too. `check` lists what a script uses and is not there, under **Not implemented**.
- Copying and moving files does not overwrite, as in TestComplete: if there is one already, the new one is called `Copy of …`, unless the third value is `False`.
- `MainMenu.Click('File|Open')` chooses in the menu of a window, without opening it. It understands those of Windows and those of Delphi; those of Delphi have not been tested.
- `Files.X.Check(file)` compares with a file stored in the project, and `Files.Compare(one, other)`, any two files, byte by byte. A difference is an error of the test.
- `Log.Picture(picture, text, details)` keeps the picture in the log, whatever `--pictures` says, and returns the path of its file. It accepts a control, `Sys.Desktop` (everything on the screens, of any program) or the result of
  their `Picture(x, y, width, height)`. With the session locked there may be no desktop to capture: an error is logged and the script goes on.
- The `Process Action` step does what it says on a process: `Close`, `Terminate`, `WaitProperty`, `Exists`… Anything not implemented is an error of the test and does not touch the program; `check` says so without running.
- `PDF.ConvertToText(file)` returns the text of a PDF.
- In `Keys`, `^` is Ctrl, `~` is Alt and `!` is Shift, with whatever follows: `^a`, `![End]`, `^![F4]`.
- The names of the keys are case-sensitive, as in TestComplete: `[Tab]` is sent; `[TAB]` and `[tab]` are not, and a warning is logged. `check` and the problems of Studio also say so, without running.

### Stopping and going step by step

With `--debug`, the runner reads orders from the standard input, one per line and with tabs between their parts, and waits for the first one before starting. `/status` says in `paused` where it is stopped, the call stack and the
values. This is what Studio uses. The orders are in [debug.rs](../runner/src/debug.rs). If the input is closed, it does not stop again, and a run that was stopped ends.

### Debugging a test

With the application open:

```powershell
.\runner.exe tree <process>                            # visible controls
.\runner.exe inspect <process>                         # the same and their properties, in JSON (runner/src/inspect.rs)
.\runner.exe try  <project.mds> <process> 'Aliases.MyProgram.MainForm.OkButton.Click'
```

## Applications that are not made with Delphi

Nothing has to be chosen: when a program is opened, the runner looks at its `.exe`. If it is 32-bit and has the mark that Delphi leaves (`DVCLAL`), it uses the agent; otherwise, UI Automation. The same test can use programs of both
kinds. It has been tested with programs of Windows, WinForms and WPF; others will work depending on what they say of their controls.

- **In the name mapping**, as TestComplete stores them: classic Windows controls, by their window (`WndClass` and `WndCaption`), and the others, by `FrameworkId`, `ClassName`, `LocalizedControlType` and `ObjectIdentifier`, which is
  their text or, if they have none, the name that the program gives them. `WinFormsControlName`, `WPFControlName` and `WPFControlText` are understood too. `LocalizedControlType` is in the language of Windows, and is only used to choose
  among several.
- **In scripts:** `Sys.Process('x').UIAObject('Save')`, `WinFormsObject`, `WPFObject` and `FindChild`.
- **What can be done:** `Click`, `DblClick`, `ClickR`, `Keys`, `SetText`, `wText`, `ClickButton`, `wState`, `ClickItem`, `wItemCount`, `wItemList`, `wSelectedItem`, `ClickTab`, `ClickCell`, `wValue`, `wRowCount`, `wColumnCount`,
  `Enabled`, `Visible` and the properties that the inspector shows. A grid or a list can also be compared with a stored table. In menus and trees, give the path: `File.ClickItem('Open|Recent')`.
- **Without moving the mouse**, a button is used by asking the control itself. What does not support it is clicked with messages, which some programs do not attend to: those need `--input physical`.
- **Internal properties and methods are not seen**, and `--hold-documents` and `--printers` have no effect on them.

## Limitations

- Of `JavaClasses`, only what reads the text of a PDF with PDFBox is understood (`PDDocument` and `PDFTextStripper`); the paragraphs are in the order of the document, which may not be identical to that of PDFBox.
- Encrypted PDF files are not read.
- `DDT.ADODriver` is not implemented.
- Without Excel installed, workbooks are read with their last results: formulas are not recalculated.
