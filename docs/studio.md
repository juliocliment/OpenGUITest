# OpenGUITest Studio guide

OpenGUITest Studio (`OpenGUITestStudio.exe`) opens and edits the suites made with TestComplete, without TestComplete. The files are still the same: when saving, only what has been edited changes.

The windows are in English or in Spanish: that of Windows, unless another one is chosen in **Settings** → **Appearance** → **Language**. This guide uses the names in English.

Each language is a text file of the folder `lang`, next to the program. A translation is corrected there, and copying `es.tsv` as, for example, `fr.tsv` and translating it adds another language, that appears in the settings when Studio is opened again. What a file lacks is seen in English.

## Usage

```powershell
.\OpenGUITestStudio.exe                                  # and choose the suite with "Open"
.\OpenGUITestStudio.exe <suite.pjs> <test> <step>        # at a step; also <script.routine> or <table>
```

**There is only one window.** Opening Studio again, also with a suite and a test, brings to the front the one that is open, that goes there. A copy of the program in another folder has its own.

**The bar at the top**, from left to right:

- **New:** a suite, a project or, in the project that is being seen, a test, a script, a table and the rest of what can be added.
- **Open** (`Ctrl+O`): a suite or a project. A project is opened inside its suite; if it is in several, one of them is chosen. One of TestComplete 11 or earlier is in another format: Studio offers to **convert a copy** in a new folder, says what it has converted and what is missing, and opens it. The original does not change. What is converted, in the [guide of the runner](runner.md#suites-of-older-versions).
- **The open suite**, to change to another one of its folder or to a recent one, or to close it.
- **Save**, with the number of changed files, undo and redo.
- **Run** (`F5`): it has the name of the last thing opened, whether a test, a project or the whole suite, and runs it. With a script, a table or an auxiliary test in front it keeps the previous one, because those do not run by
  themselves. The arrow has the rest of the **Run** menu.
- **Run step by step** (`F11`), **Record** in the open test, and the **last report**; when the last run has no report, its log.
- **Go to…** (`Ctrl+P`): any project, test, script, table, routine, object of the map, scenario, file, picture or program, by a part of its name. During a run, its progress is shown there; clicking it opens its panel.
- **Inspector**, which shows the controls of the open application, and next to it the same in a small window.
- **Problems**, with how many there are; the **run** panel, and the **settings** (`Ctrl+,`). The run, the problems and the search in the whole suite share the place below, each one in its tab.

In a small window its buttons are smaller, and running step by step, the last report and the settings are only in the menus. The light and the dark colours are in the **View** menu.

The rest of the window:

- **Left:** the suite and its projects, with the same parts as in TestComplete.
- **Centre:** what is open, in tabs: the steps of a test, a script, a table or the plan of a project.
- **Right:** the values of the chosen step, or those that a test receives when it runs. They are changed there.

`Ctrl+S` saves, `Ctrl+Z` and `Ctrl+Y` undo and redo, and `Esc` leaves the value that there was.

### Tests, groups and projects

The **Add** button, next to the search box, and the right button on the tree:

- **New test**, empty or from another one. The folder of its file is chosen, and whether it goes into the execution plan.
- **The Existing tab:** a list of what is nearby and not yet included, with its path. One or several are marked, also of different kinds, or a double click adds just one. It is searched by name or folder, and a path
  can be pasted, or **Choose from disk…** used for any other file. It is not copied: the same file is used. With a test, the tests, scripts and tables that it uses and the project lacks are added too, and
  Studio says which ones; for a test that is in no project this is not known, and what is missing appears in red. A check box says whether the tests also go into the plan.
- **Groups**, and repeating, renaming, enabling or removing items. They are sorted by dragging them or with **Up** and **Down**.
- **Projects:** adding them to the suite, sorting, disabling or removing them.
- **What an entry of the plan does:** choosing it, at the right are how many times it runs, what is done if it fails, its longest time and its description. In the list, one that runs several times has `×5` after its name, and one with its own **On error** says which.
- **See its folder**, with the right button on anything that has a file, or on its tab, opens it in the Explorer of Windows. On the suite and on a project, **Unfold all** and **Fold all**.

**Add** is always the same window: on the left, all the kinds of item, in grey those that cannot be added there, with the reason when the mouse is over them; on the right, the tabs **New** and **Existing**. **New** also makes the list where the item goes, when the project does not have it: `TestedApps`, `Regions`, `Files`, `XML`, `DBTables`, `Objects`, `Events` or `Scenarios`, empty and in the folder that is chosen, and opens it to fill it. It opens on what fits
the place from which it is asked for:

- With the **+** of a project or its right button, all the kinds: test, script, table, program, picture, file, XML document, rows of a database and object, and the name mapping, `Events` and `Scenarios` if it has none. With **Add**, above the tree, the same, beginning with the kind of what is being seen.
- In `KeywordTests`, `Script`, `Tables` or `TestedApps`, with the right button, only what belongs to each one.
- **Taking something out asks always in the same window**: a test, a script, a table, a file, a picture, a program, an event, an entry of the plan, a whole part or a project. **Remove** looks for who uses it in its project, that is the only one that loses it. **Delete also the file** looks in the rest of the suite and in the suites and projects around too. If nobody uses it, it is done. If somebody does, the window says where and asks again.
- **Any part of a project is taken out of it** with its menu or with `Del`: the name mapping, `TestedApps`, `KeywordTests`, `Script`, `Events`, `Stores` or one of its lists. Its files stay on the disk or, with **Delete also its files**, go to the Recycle Bin when the suite is
  saved: the list and what it names inside of its folder, and never the programs of `TestedApps`. `Ctrl+Z` brings the part back. A project without `KeywordTests` or `Script` gets it again with its first test or script.
- A new name mapping asks for its folder: that of the project, that of the suite, those where other projects have theirs, or any other.
- In the suite, a project: in **Existing**, if there is one nearby that it does not have.
- A program is always a file that already exists, so it has no **New**.
- `Ctrl+O` opens the same window for suites: the recent ones, those nearby and the examples that come with the program, or a new one.

In **New**, **Start from** makes an empty one or one like another that already exists.

- **New project:** empty, with the language of its scripts, or from another one of the suite: it will have its settings, its name mapping, its programs and its scripts, without tests or tables. Its folder is created on the disk at once; that it is in the suite, when saving.
- **New suite:** in the **File** menu and when Studio is opened without any. It asks for a name and a folder, and begins with an empty project, or with the chosen projects of the open suite. It is created at once and opened. The
  tested program is the one added in `TestedApps`: it enters the name mapping with its first control, when recording, with the target or from the inspector.

**Renaming** a test, a script or a table: `F2`, or the right button. It changes its file and also all the projects that have it, whether or not they are in the suite, and the steps and scripts that use it. Everything is saved and undone
together. Studio does not do it, and says why, if any of those that use it is also in another project where that name belongs to another file. The pictures that TestComplete kept of each step (`Visualizer`) keep the old name.

Removing something from a list does not delete its file. The file of a new test is created when saving; if its creation is then undone and saved again, it is deleted.

**Converting a test to a script**, with the right button, writes its steps as a routine at the end of a script of the project, or of a new one. The script is left open, to be saved; the test and the plan stay as they are. What no line of code can do is not
left out in silence: it is an error that the routine writes in the log, with a comment that says what it was, and Studio tells it. Steps that are disabled are comments. Among others: the steps with their own wait, those of files, OCR and Excel, the labels, and a `Try` with actions of the program inside. The variables with rows go to the project, where a routine can use them.

### Steps

- **Adding a step** puts it just below the chosen one; if that is an unfolded group or condition, inside it. It takes the object of the previous step, which can be changed with **Search** (the magnifying glass), that lists the objects of the name
  mapping.
- **Grouping:** with one or several chosen (`Shift` and click), `Ctrl+G`, the button of the bar or the right button puts them in a group, whose name is then typed. Adding a `Group` with several chosen does the same; with one, it puts
  an empty group below. `Ctrl+Shift+G` undoes the group and leaves its steps where they were, disabled if the group was. An `Else` is not separated from its `If`.
- They are moved by dragging them or with `Alt` and the arrows: up, down, `→` to put it inside the one above and `←` to take it out.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Ctrl+D` (duplicate), `Ctrl+E` (disable) and `Del`. Also with the right button. `Shift` chooses several in a row. What is copied can be pasted in another test or in another window of Studio.
- In the tree, `Del` removes from the project the test, script or table that has just been clicked, and from the suite, the project. It asks first, does not delete the file and, when it is used, says where and asks again.
- The button next to each value (`abc`, `123`, `var.`…) says where it comes from: text, variable of the test, of the project or of the suite, parameter, object, expression… In a "Set Variable Value" it says which of those variables it is.
- A red dot warns of something that will fail: an `Else` without its `If`, a `Catch` or a `Finally` without its `Try`, or a test, table, routine, variable or parameter that is missing.

**Put inside of a new one**, with the right button, puts the chosen steps inside of a new `If`, `While`, `For`, `Data-Driven Loop`, `Try` or *Performance - Group Check*.

In the **Variables** and **Parameters** tabs they are added and removed. **Persistent**, in those of a project and of a suite, says whether its last value is kept in this computer: each run begins with what the one before it left, in TestComplete and in the runner. See [Persistent variables](runner.md#persistent-variables). A new parameter is also added to the plan of all the projects that use that test, so saving may write several files.

### Scripts and tables

Each project has in the tree its **Script** and, in `Stores`, its **Tables**. From a step they are reached with **Open the routine** or **Open the table**.

- **Bar of a script:** undo, cut, copy and paste, comment or uncomment lines (`Ctrl+/`), indent (`Tab` with several lines chosen) and unindent (`Shift+Tab`), show spaces, tabs and line breaks (¶; a red circle is a space that is not a real
  one), search with previous and next, and go to a line (`Ctrl+G`).
- **Code completion:** a list of names appears after a point, and from the second letter of a word: controls of the name mapping, routines of the script and of those in its `uses`, variables, tests, tables, programs and variables of the
  project, what the runner has of the objects of TestComplete, and the constants, functions and structures of `Win32API`. The arrows choose, `Enter`, `Tab` or a click put the name, and `Esc` closes it. `Ctrl+Space` opens it anywhere, also with the names that have the word in the middle.
  Of a control it offers what the open program says that it has, when the inspector has looked at it. With `Ctrl+Space` it is asked then, connecting to the program for a moment if it is open. Without the program, what its class
  usually has or, with `Ctrl+Space`, what any control may have. It works in all the languages; after `//USEUNIT`, `'USEUNIT` or `import`, the scripts are offered. A variable is known by the object that it was given, by its name or by a call: after `x := Aliases.App.Form;`, `q := ADO.CreateADOQuery();` or
  `w := Sys.Process("App").Window("TMain");`, and after the call itself, what that object has is offered. What a routine of the scripts gives is not known, nor what `Sys.OleObject` opens. The code of the steps has it too, with the variables and
  the parameters of its test.
- **Folding a script:** when the mouse is near the line numbers, the arrows of the routines, of the `begin`, `try`, `case` and `repeat` blocks and of the long comments appear. In the bar, fold all the routines and unfold everything. Only
  what is seen changes, not the file: searching, going to a line or undoing opens what hides it, and the arrow keys skip it. An error in a folded line is marked on the visible one.
- **Menu of a script**, with the right button: **Run** and **Add to the plan** the routine where the cursor is, when it needs no parameters; **Who uses** it; **Go to where it is declared**, with the cursor on a name; and a breakpoint.
- **Scripts:** colours, search, list of routines and **Who uses** with the name of a routine, which looks at the tests and scripts of the suite. It marks syntax errors and names that are not declared, or that belong to a
  script missing in `uses`: the line is in red, with an icon before its number that says the reason when the mouse is over it. In the other languages only the syntax errors are marked, a moment after typing: the runner asks the engine of the language.
- **Tables:** edited like a spreadsheet, with `Enter` and `Tab` to move between cells. On the right are chosen the control, which columns are the key, which cells are not compared and whether the control may have more rows. As in
  TestComplete, an integer typed by hand is compared as a number, and the rest, as text. Tables of version 14 are not read. A project without tables gets its first one with its **+**, in **Table**: its
  `Stores` and its list are created.
- **Making a table from the window that adds it:** its target is dragged to the grid of the open application. The inspector opens with it chosen, where **Create a table with what it has** makes it.
- **Taking a table from a control:** with the application open, choose the grid or the list in the inspector and press **Create a table with what it has**. It asks for the name and how many rows to keep, and can add
  to the test the step that compares it. Everything is undone together.
- **Updating a table:** **Update from the application**, on the right. The window of the control has to be open. It only changes the rows that the table already looks at (those with the same key, or the first
  ones) and respects the cells in which anything is valid. **Bring all the rows** also adds the others and removes those that the control no longer has.
- **Creating:** with the right button on `Script` or `Tables`, or with **Add**. Also as a copy of another one. **Remove from the project…** takes one out. **Language of the scripts** is chosen when creating a project, a suite, or the first script of an empty project: DelphiScript, JavaScript, Python, VBScript, JScript, C#Script or C++Script. After that all of them are of that one, because TestComplete only admits one in each project.

### Events

`Events`, in the tree, has a table with the events that the project follows (a test begins, an error is going to be written, an unexpected window appears…), when each one happens and what answers it. **Add events…** shows
all those that there are, with their description, to mark one or several. An event can be in the table without an answer: then nothing is called. **Answer it with…** chooses a keyword test, a routine, or a
new routine in one of the scripts, that is written with its parameters and shown. In a project without `Events`, **Answer its events…**, at the right of its plan, adds it. Another name for a test is changed here too. When a test or a script that
answers an event is taken out, the window says it before, and a handler that no longer exists is an error of the project. What each event receives is in the [runner guide](runner.md#events).

### Scenarios

Tests written in Gherkin, with the words of whoever uses the program: `Given`, `When`, `Then`. The language of the project cannot be DelphiScript, as in TestComplete.

- **Write scenarios…**, at the right of a project, gives it its `Scenarios`. There, **Create** makes a file, and **Add one that exists…** copies a `.feature`. Once the project has it, **Scenarios** in the window of adding makes another file.
- Each file opens in its tab. It is seen with its text, that can be changed, and at its right its scenarios, that go to the plan with their `+`, and **the steps that no function of the scripts does**, or that several do. **Write their functions in …** adds one for each step, with `{arg}` where it has a value, that only says that it is not done yet.
- **Run this scenario**, or **Run this file** when the cursor is out of all of them, runs it without the plan, and **Go to its function** opens the script where the step of the cursor is done. To go step by step, a breakpoint goes in that function: as in TestComplete, the lines of Gherkin do not have them.
- In the settings of the project, whether each example counts as a test, and whether one that fails stops the others.
- `Problems` says them too, with the files that are not understood and the entries of the plan whose scenario is no longer there.

### Running

**Run** launches the chosen test, its project or the whole suite with `OpenGUITestRunner.exe`, which is in the same folder. What is on the disk is what runs: with changes that are not saved, Studio asks whether to save them and run. The application has to be open, or be opened by the test itself.

- There can only be one run on each computer. If there is another one in progress, whoever launched it, nothing is touched and Studio says so.
- **Run** opens the panel to follow it: tests, step in progress, picture of the application and log. It also shows a run that was not launched from Studio.
- At the end, clicking an error goes to its step.
- As in TestComplete, `Ctrl+F5` runs the project of what is open, or of the last thing opened, and `Ctrl+Alt+F5` the whole suite.

The log stays in the `Log` folder of the suite or, when only a project or one of its tests runs, in that of the project.

**Running from a step.** With the application already open and at the right point, `Ctrl+Shift+F5` continues the test from the chosen step to the end, and `Ctrl+F10` does only the chosen steps. Also with the right button on the step and in the
**Run** menu.

- The variables begin with their initial value. Studio warns about those that the skipped steps filled.
- If the step is inside an `If`, it goes in without looking at the condition. It is not possible to begin inside a loop, only at the loop itself.
- A test that is disabled in the plan, or that is not in it, is run from its menu in the tree, as in TestComplete: out of the plan, and its parameters have their default values.

**Accepting the new value.** If a test fails because the application has changed and is now like that, going to its step shows what there was in the run and the button **Accept the new value**. It is also in the log,
next to **Go to the step**. It works for "equal to" and "contains" checks, and for tables. It should be reviewed first: if the failure is of the application, the test would no longer find it. It is not offered if what is
expected comes from a variable or from code, or if the step has already changed. **Pictures, files, workbooks, XML documents and the text of a PDF** too: what there was in the run takes the place of the stored one, that goes to the Recycle Bin. That is done at once and is not undone with `Ctrl+Z`. What is ignored of a PDF goes on being so. **The rows of a database** too, and those can be undone.

**A control that has changed.** With self-healing (**Settings**, or `--heal`), the warning *Object … was replaced with a similar object* has in its detail the button **Take it to the name mapping**: from then on the object is recognised by what it had in that run. It can be undone, and it is not done when somebody has changed that object since.

### Log

In the details, the tests are at the left with the groups of the plan, and the first row shows all of them. An entry that runs a file of scenarios has below each one of them, also in the summary, with how it went and its time: the totals count it as one test, while TestComplete counts each scenario.

**Logs of the suite**, below it in the tree, has the runs made with Studio, with `OpenGUITestRunner.exe` or with TestComplete, from the oldest to the latest. Those of a single project are in the logs of that project, and are
kept in its `Log` folder; below are those of the suite, which are in its own. When a run made from Studio ends, its log opens by itself, and what was being seen keeps its tab; **See the log**, in the panel of the run, goes back to it. Those from elsewhere are opened with **Run** → **Open a log…**, choosing
their `Description.tcLog` or `junit.xml`. The menu of one deletes it, also with `Del`, and that of the list or of a project, all of them but the last ones. They go to the Recycle Bin, and out of the list that TestComplete shows. The bin of **Logs of the suite** also deletes them, asking which ones. There are two views, changed at the bottom.
In the menu of one, **Export** writes it in another format, in the file that is chosen: a web page (`.html`) or a web archive (`.mht`), both a single file with its pictures; `.htmlx`, as TestExecute; `.tclogx`, only if the run left the log of TestComplete; JUnit (`.xml`); or text (`.txt`); and a PDF, with all the tests one after another, that Microsoft Edge makes, or Google Chrome. Those of TestComplete are exported too. The two views:

- **Summary**: how many tests went well, with warnings, with errors or did not run, and the table of those that ran, with their errors below. The percentages refer to those. The check boxes above leave only some of them, or show
  the ones that did not run, and the names of the columns sort the table; by duration, the slowest first. Clicking a test, or an error, goes to its details. **General** has the dates and the folder.
- **Details**: on the left, the tests; on the right, what the chosen one has logged, with its time and the seconds since the previous message (in amber from 5). Folders with errors are open and in red; the others, folded. Below,
  the picture of the chosen message or its whole text.
- **Filters:** the check boxes hide and show errors, warnings, checkpoints, messages and events; a double click leaves only that kind. `Ctrl+F` searches in the test or, with the project chosen, in all of them.
- **Pictures:** clicking a picture enlarges it over the window. The wheel, `+` and `-` zoom in and out, and it is moved by dragging; `0` fits it and `1` shows it at its own size, also with a double click. The arrows go to the previous or
  next picture of those seen in the test, without changing the place or the size. `Ctrl+C` copies it and `Esc` closes it. The frame of the control can be removed, and is not copied.
- **Go to the step**, or a double click on an error, opens the test at the step that failed. `F8` and `Shift+F8` go to the next and previous error.

### The window

- **At the start** the last suite is opened, at the last test. It is kept in `conf\OpenGUITestStudio.ini`. Without any, Studio offers the recent ones, those near them and the examples.
- **At the bottom** is the last thing that has happened, whether something is read-only and whether there is another run in progress. Clicking that notice shows it.
- **Form of a step**, on the right: the kind of action and, depending on it, its object, the operation and the values. A comment, a code snippet and the information of a message have several lines (`Enter` goes to the next one) and grow
  as they are typed. Changing the operation keeps the object and what both have in common; changing the kind also keeps the steps inside, whether it was disabled and its wait. The object is typed, chosen in the tree of the name mapping
  (the magnifying glass) or pointed at with the target. A routine or a test is changed for another one with **Choose another…**, and the parameters with the same name are kept.
- **Recording:** the red button of the bar at the top, with a test open. What is done with the open application is added as steps below the chosen one, and the controls that are not in the name mapping enter it. At the beginning Studio is minimised and the
  application comes to the front; when it stops, Studio returns, and the new steps are green for a few seconds. Meanwhile, a small window says which control the mouse is on and the last 10 steps, each one with a button to remove it from
  the test, and lets stop, pause and write a comment. Removing a step does not remove its control from the map. Only the tested application is looked at. In a box, the resulting text is recorded, not the keys, and that of a password is
  not kept.
  **Check**, in the small window, adds a checkpoint: the next click does not reach the program, and what that control has becomes the expected value (the text, the check box, the chosen item, the rows of a grid or, if it says
  nothing, that it is visible). Passwords are not checked. Windows dialogs opened by the application are recorded too, and so is its main menu, as `Window.MainMenu.Click('File|Open')`.
- **Recording in a script:** the same button, with a script open. When the recording stops, a new routine is written at the end of the script, `Test1` or the next one that is free, in its language. It is undone in one go; the controls that have entered the name mapping stay in it.
- **Inspector with other programs:** of those that are not made with Delphi, what Windows knows of each control is seen: its kind, text, place, state and picture. They are put in the map, recorded and used in tests like the others. Their
  internal properties are only seen in Java, WinForms and WPF. How they are recognised and what can be done with them is in [the runner guide](runner.md#applications-that-are-not-made-with-delphi).
- **Debugging:** `F9`, or a click on the number, puts a breakpoint in a step or in a line of a script. The run stops before doing it, and the panel below shows what it is going to do, with the buttons to go on; the values, first the watched ones, those that the step uses and those that the last one has changed, with what they were; and what the last step left in the log. A value is changed by clicking it. When a test or a routine has been called, there is also the call stack. `F10` does the next
  step, `F11` goes into the test or routine that it calls, `Shift+F11` leaves it, `F4` goes on to the chosen step and `F5` goes on. Below, an expression is evaluated (`Ctrl+F12`), or watched to see it at each stop. With nothing running,
  `F11` and `F10` run and stop at the first step. Breakpoints are not kept when closing.
  In each pause Studio comes to the front, and the small window of the run hides. With `front=no`, or in the settings, it stays where it was, and a menu that the program has open does not close.
  **Breakpoints**, in the panel below, has all of them: each one leads to its place, and may have a condition, such as `i = 50`, that is calculated there each time. If it cannot be calculated, the run stops and says why.
- **Operations bar**, next to the steps: the kinds of action, in the groups of TestComplete, that fold and unfold with a click and stay so. The first one, **Frequently Used**, always has ten: the last ones that were added and, until there are ten, those that are more times in the open test and in its suite. One is dragged to its place in the test, or double-clicked to put it below the chosen step; what it does in particular, such as `Click` or `SetText`, is chosen
  later in the form. Searching also finds those operations by their name. The bar is put away with the button at its top, and unfolds from its strip; **Add step** has the same operations. A step that has just been added is green for a moment.
- **Values of a step:** the name is dimmed when the value is the default one. The button on the right (`abc`, `123`, `var.`…) changes where it comes from.
- **Tree:** like that of TestComplete, and the green arrow of a project runs it. The suite, its projects and, in each one, `KeywordTests` (with its folders), the name mapping, `Script`, `Stores`, `TestedApps` and `Events`. A test with a grey icon and the word **auxiliary** does not
  run by itself: others call it. With a green **test**, or the result of its last run, it is in the plan of the project. With its name in grey and **disabled**, it is in the plan but does not run. With its name in amber and **unused**, nobody uses
  it in that project: it is not in its plan, not even disabled, and no other test or script calls it. When the mouse is over it, it says whether other projects have it. Searching `unused` in the tree shows only those; `it failed`, those that failed the last time that they ran; and `@smoke`, those with that tag. In red and with
  **with errors**, it has something that cannot work. With an amber triangle, something that may fail: for example, a step that calls a missing test, but is inside an `If`; inside the test it is in amber, with the reason.
  With the keyboard, the arrows go through the tree and fold it, `Enter` opens and `F6` goes from a part of the window to the next one. `tree=name`, in the settings, orders the tests by their name.
  Scripts and tables have the same marks: **unused**, if no step, script, plan or event of the project names them.
- **Clicking the suite** shows its projects in a table, in the order in which they run: whether each one runs, whether the suite stops when it fails (`Stop on error`), its name, where it is and how many tests it runs. TestComplete and the
  runner follow the stopping, unless something else is chosen in the settings.
- **Clicking a project** shows its execution plan: groups and tests, whether they run, what each one runs and with which parameters. A click changes on the right the values with which it runs; a double click opens the test. They are sorted
  by dragging.
- **Properties of a project:** in its tab at the bottom. The seven settings that change most from one project to another, such as the longest wait or what to do on failure, with their name in TestComplete. Below each one it says
  what the runner does with it.
- **`TestedApps`:** on the left, the programs of the project, with their icon and path; on the right, the name, path, parameters and working folder of the chosen one, whether it is on this computer and which steps and scripts use it. One that
  nobody uses in the project has **unused** in red. They are added, duplicated and removed with the buttons above; **Remove…**, also next to **Run**, asks first and says where it is used. **Run** opens it with the
  runner (`OpenGUITestRunner open`), if there is no run in progress. If it is already open, the list says so, and on the right there is a table with its processes, updated every second: their window or the parameters with which they were opened, since
  when, and the processor, memory, threads and Windows objects that they use; the rest, when the mouse is over them. The chosen one can be brought to the front, closed as with its cross, stopped at once or restarted, which ask first, and
  its folder can be shown. It is searched by the name of the `.exe`, and there is a warning if the open one is from another folder. This cannot be known for a `.bat`.
  A program that is added is written from the variable that the others use, from the project if it is inside or, if not, from the variable of Windows that says the most of its path (`%LocalAppData%`, `%ProgramW6432%`, or one of yours).
  Below a fixed path that could be written so, a link changes it. `%ProgramFiles%` is not offered: it is another folder for the programs of 32 bits.
- **Read-only:** a bar says so when the file of the suite is marked like that in its Windows properties.
- **Menus:** **File**, **Edit**, **View**, **Run** and **Help**, which has all the shortcuts (`F1`) and the licence.
- **Steps:** in columns, as in TestComplete: object, operation, value and, if there is room, description. Their width is changed by dragging. Instructions are in English (`If`, `While`, `SetText`…). A button above the steps turns them into sentences.
- **Variables and parameters:** in the tabs at the bottom of each test, as in TestComplete. The name, type, value, description and whether it is optional are changed in place, and they can be sorted. A new name reaches the steps of the test,
  the plans of the projects and the tests that give it a value. If it is used in the code of another test or of a script, Studio says so and does not change it.
- **Data for a loop:** **Data…**, in the **Variables** tab of a test, adds a variable with rows, that "Data-Driven Loop" goes through: those of an Excel sheet, a CSV file, a table of a database or a query. The pencil next to its value changes where they come from. A variable of the type `Table`, that has its rows inside, says how many there are and shows them, and they are changed there too. **Make them up…**, with a CSV file, creates one next to the test with made-up rows: numbers, dates, names, emails, codes as `AA-####` or one of a list, between the limits of each column. The same seed gives the same rows. For any value of a step, **column of some data**, in
  the button at its right, takes one of its columns; those of a database are typed, as `People.Name`.
- **File > Discard all the changes…** leaves the whole suite as it is on the disk, after showing which files have changed.
- **Help > User guide** has this guide, that of the runner and the comparison with TestComplete, in a window, and **Help > What is new** has the changes of each version.
- **The rows of a `Table` variable** are changed with the button beside its size, in **Variables**: cells, rows and columns. A cell keeps its type when what is typed fits in it. Those of an older version of TestComplete are only seen.
- **Something half typed**, such as a code without its closing parenthesis, does not stop the rest: it stays in its box, and its step has a warning. Saving, running, undoing or moving the steps of that test leads to it, to finish it or to leave with `Esc` the value that there was.
- **Narrow windows:** the bar at the top cuts the long names and leaves some buttons only with their icon, whose name is read with the mouse on it.
- **Values of a call and of the plan:** each one says its kind (`abc`, `123`, `1,5`, yes/no). In the plan, that button also lets take a variable of the project or of the suite, as "Test Parameters" of TestComplete: it is read when the test begins, and keeps its own kind. Those that are the default of their parameter, in the test itself, have an asterisk after their name and are in grey italics, and go away when one goes into the box to type another one. Leaving a text empty gives it empty, and a number goes back to its default; `Esc` leaves it as it was. The cross in the box of the others puts the default again, and says which one it is, also when only a space or a tab at the end is different. They are copies: a new default in the test does not change them, and is seen here at once.
- **Longest time**, in minutes: at the right of an entry or a group of the plan and, with its suite, of a project. 0 is without it.
- **An entry of the plan can choose its tests by their tags**, as `@fast` or `@fast and not @web`: **Tests with some tags…**, in the menu to add to a project. The window says which ones they are now. **Change its tags…**, in the menu of the entry, or a double click on it, gives it others.
- **Browse…**, the folder next to a value, chooses the file of the steps that work with one: PDF, Excel, pictures, or any other.
- **Taking a test out** (`Del`, or its menu) asks first and takes it also out of the execution plan. **Delete also the file** sends it to the Recycle Bin when the suite is saved.
- **Find Object** has a value for each property that is looked for, and more can be added by their name. What is done with what is found is chosen in **Operation**, and so is what **Process Action** asks to a program.
- **Headers and columns:** "Send Request" has as many headers as are added in its form, by their name, and "Excel - Add Row", as many columns.
- **Tags** of a test: at the right of its name. They are typed with or without `@`, and choose what runs with `--tags`.
- **Suite variables:** the same tab, after clicking the suite. All its projects share them, in code: `ProjectSuite.Variables.Name`. A new name reaches the steps and scripts that use it, unless one of them is also in another suite. One that is used is not removed.
- **Project variables:** in the tab at the bottom, after clicking a project. All its tests share them. A new name reaches the steps and scripts that use it, unless one of them is also in another project.
- **Passwords** (variables of type `Password`): they are hidden and can be changed, but not seen. They are read and written in the project as TestComplete 15 does, so they work in both. With a warning next to it, that one is not written
  like that and has to be typed again. They can have up to about 250 characters. That format only keeps them from being seen: whoever has the project can get them.
- **More room:** the columns of the projects, of the operations and of the values have a button at the top that puts them away. A strip with their name is left at the edge: clicking it unfolds the column over the rest, and it folds again when something
  else is clicked or with `Esc`. The pin keeps it fixed. `Ctrl+B` hides and shows the projects, and a double click on a step unfolds its values. In a narrow window the operations are always in their strip, and the values and the projects get narrower and then fold too, so that the steps can be read: when the window is wider they come back as they were left. The description of the steps is hidden with the cross of its column; it is still
  said when the mouse is on the step, and so is what is wrong with it, that also changes its icon. All of them are in the **View** menu and in the settings.
- **Tabs:** each test, script or table that is opened has its own, and returns to the step where it was. In italics, the one that is only being looked at: the next one opened takes its place. It stays when something is changed or with a
  double click. `Ctrl+Tab` goes to the next one and `Ctrl+W` closes it, without losing the changes: they are still to be saved. The ones that stay are recovered at the start.
- **Back and forward:** the arrows, `Ctrl+Alt+←` and `Ctrl+Alt+→`, or the side buttons of the mouse.
- **Adding a step:** the button or `Insert` open a list with a search box. It is chosen with the arrows and `Enter`.
- **Searching in the whole suite:** `Ctrl+Shift+F`. It looks at steps, scripts, tables, scenarios, plans and programs of its projects, including what has not been saved yet. A click goes to the place; `F4` and `Shift+F4` go to the next and previous result.
- **Problems:** the button at the top opens the list of what would not work in the suite, without running it: missing tests, tables, pictures, routines, variables, programs or windows of the map, entries of the plan with nothing to run,
  names not declared in the scripts and files that cannot be read. A click, or `F4`, goes to the place. In red, what fails; in amber, the warnings: windows that are not in the map, which the runner looks for by name but TestComplete would
  not find, and misspelled keys, such as `[TAB]` instead of `[Tab]`, which are not sent. What the suite does not run is listed apart. It is updated by itself with each change. Inside a test, a step that cannot work, such as one that calls
  a test or a script that is not in the project, has its whole line in red and says what is missing.
- **Pictures (`Regions`):** on the left, the list with their size and date; on the right, the chosen one, that can be zoomed, with its file and who uses it. They are added (the `.png` is copied next to the others), removed from the list
  (the file stays) and replaced by another one, which is written at once and cannot be undone. Changing the name changes it in the steps too. The step that compares with one is "Region Checkpoint". Those without their file are in amber
  here and in the problems: in red if a step that runs uses them. **Update** is the check box of TestComplete to take the picture again: the runner does not follow it and always compares. In a project without `Regions`, the
  first one is added with the **+** of the project, in **Region**.
- **Controls found by their picture (`ImageRepository`):** the sets, with the part of each picture that is looked for, how much it may change and who uses it. The step is **Image Based Action**. In a project without it, it is added with the **+** of the project, in
  **Image Repository**. A picture is added in two ways: dragging **Capture a control** to a control or a window of the open application, or with **Add a picture…**, from a `.png`. Then only the part that does not change is chosen, dragging over it, with a name and
  the set where it goes, that is made if it is not there. With a control chosen, it can also be **another picture** of that one, for those that are not always seen in the same way: any of them is it. That part, its name, that changes in the steps too, and its tolerance can be changed later. A picture that is taken out of its set stays on the disk; a whole set is taken out with the right button, in the tree.
- **What is only drawn, by its text:** the step **OCR Action** clicks, types next to or asks about a text that is read in an object, and **OCR Checkpoint** checks all that is read there. What is done is chosen in the operation of the step, and changing it keeps the object, the text and which one of several it is. A control that is seen is better used by its name.
- **Files (`Files`):** those that others are compared with, in the step "File Checkpoint" or with `Files.X.Check`. They are added, by copying them next to the others, named, also in the steps, and removed from the list, after saying who uses them; the
  file stays. The **+** of the project adds them too, in **File**.
- Each one is also in the tree, below `Files`, `Regions`, `XML`, `DBTables` or `Objects`, inside of `Stores`, and leads to its own, with what it has inside. **All of them** goes back to the list.
- **Objects (`Objects`):** controls of the application that are kept with their properties, to compare them later with `Objects.X.Check(…)` in a script or in a step. **Store Object…**, below the control that is chosen in the inspector, asks for its name, whether it goes **with what it has inside**, and
  which properties are compared: at first, whether it is enabled and seen, its caption and its text. In its list, each one shows who uses it, and what it has: its controls and their properties, with a box for what is compared and a value that a click changes. A property or a value can be searched.
  **Update from the application** leads to the inspector: the control is chosen there and **Update X** brings the values of now; what is compared stays. In the problems, those without their file, those that cannot be read, and the names that a script or a step uses and are not there.
- **What is inside:** an XML is seen as a tree, with its elements, attributes, texts and comments, or as a text; the sheets of an Excel and a CSV, as tables; and pictures and texts, as they are. A node of the tree is chosen to change its name or
  its value, to add others inside, before or after it, or to remove it. The texts are written in their box. It can all be undone, and is saved with the rest.
- **Text of a PDF:** the step "PDF Checkpoint" asks for a PDF whose text is right, and leaves it in `Files`, without the PDF; also **Add the text of a PDF…**. There, each part of the text has a box: without its mark it may be another one, as a date or a number. What is compared is each text and its place.
- **XML documents (`XML`):** the same, for the step "XML Checkpoint" or `XML.X.Check`. Each one says how it is compared: in any order, without attributes, without prefixes…
- **Rows of databases (`DBTables`):** for the step "Database Table Checkpoint" or `DBTables.X.Check`. **Add the rows of a database…** asks for a connection string and a table or a query, and the runner reads them; the database is only read. The mark of a column says that it tells one row from another; without any, the
  rows are compared in their order. A column can be left out, and only the first rows kept. **Read its data now** brings the ones that there are today. The connection is stored as it is written, also a password.
- **Changes from outside:** if another program changes a file of the suite, such as TestComplete or Git, it is read again in a few seconds and it is said at the bottom. If it has unsaved changes in Studio, it asks first: read it again, and
  lose them, or go on with the changes. While something is being typed in a box, it waits until the end.
- **Replacing in the whole suite:** `Ctrl+Shift+H`. Before changing anything it shows each place as it is and as it would be, with a check box to leave it out. Everything is undone with one `Ctrl+Z`, and is not saved until it is asked for.
  Changing the name of a routine changes it also in the steps that call it. What would leave something broken is not touched, and the reason is given: the name of a variable or table that does not exist, or a script that could not be read. The names of
  tests, scripts and tables are changed with `F2`. It only looks at the projects of the open suite, and warns about the files that others share.
- **Searching:** `Ctrl+P` goes to anything by its name, and `Ctrl+F` searches in the steps, the script or the log. Accents make no difference, except inside a script.
- **With the settings of each project:** this is the default, and is changed in the settings. The pauses, the windows in the way and what to do on failure are those of each project and its suite. With those of the runner, there are no
  pauses and no window is closed.
- **If a test fails**, what its project says is done. The **Run** menu chooses something else: stop the whole run, leave only its project, leave that test and go on with the others, or go on with everything. If the run goes on, the
  windows that the test leaves open can be closed. The time limit of each test, and whether those that fail run again, are in the settings: the log marks as unstable those that go well the second time.
- **Keeping pictures:** in the **Run** menu or in the settings, in each step, in what is logged or only in the errors (the default). In the details of the log, `↑` and `↓` go through the messages with their pictures. If a long run takes
  too much space or time, fewer pictures help.
- **Running a test, a group or a project:** with the right button, in the tree or in the plan, without having to open it.
- **Running:** `F5` runs what the button of the bar says and `Shift+F5` stops it. Only that is run: a test fails if the application is not open. It has to be opened first, or the project that opens it has to be run. When the run is stopped,
  the application stays as it is.
- **Colours:** those of Windows, unless dark or light ones are chosen in the bar or in the **View** menu, the latter similar to those of TestComplete.
- `Ctrl` and `+` or `-` change the size of everything.

### Object inspector

There are two views of the same objects. The **name mapping** is a file of the project: the list of the controls that the tests know, with the name of each one and how to recognise it. The **inspector** looks at the open application: the
controls that there are now and their values, whether or not they are in the map; those that are not say **not mapped**. The name joins them: a control of the inspector that is in the map has the same name there.

The map may also have objects of other programs, such as a browser, that enter when a test is recorded: they appear as **another program** and have no influence if no test uses them. The tested program is the one that the
project, or another one of the suite, opens from `TestedApps` and is in the map; without any, the one with most controls in it. Another one can be chosen in the settings. The inspector looks at that one and at the other `TestedApps`
programs of the suite that are open and can be read, each one in a branch; it says nothing of those that cannot. Programs of 32-bit Delphi and of Java are seen from the inside, and so are the controls of WinForms and WPF; of the others, what Windows says.

At the top, one view is changed for the other without losing the chosen object. The map is also opened from the tree, and the inspector, with the button at the top. The steps added from them go to the test that was being seen before; its name
is next to the button and leads to it.

**All the programs**, at the top of the inspector, adds those that are open in the computer, as the Object Browser of TestComplete; with **Without windows**, also those that show nothing. Nothing is done to a program until it is unfolded: then its windows and its controls
are read, as those of the tested one. Choosing it says what is known of its process, and there it is brought to the front, added to `TestedApps` (Studio goes there, and the new one stands out for a moment) or ended. **Map what it has inside…**, in a control with others inside, asks which ones go to the name mapping. The other button
of the mouse, on a row, has the same and copies its names.

- **Name mapping**: the objects that the tests know, how each one is recognised and in which steps it is used. It does not need the application. **View**, next to the object of a step, leads directly to its own.
- **Open application**: the controls on the screen with their properties, values and methods. To choose one, drag the target to it and release, or press **Point**, move the mouse over it and press `Ctrl`:
  meanwhile, a red frame says which one it is. The chosen one shows its picture, its **properties** with their value and its **methods**: first what is used in a test and, with **All**, what each of its classes declares. The button
  next to **Inspector** shows it in a small window that is always visible, to use it next to the application with any other tab open. The application has to be open already. It cannot be used during a run. It is reloaded by itself when the
  application opens, closes, shows or hides something; the values of the chosen control, with **Read again**. **Hidden** adds the controls that are not seen: they are read when each one is unfolded, and the search only looks
  at those already read.

**From a step.** The target next to its object, in the panel of values, is dragged in the same way and changes it for the control where it is released; if it is not in the name mapping, it enters it. With the right button on the step, even
if the test is read-only: **Highlight on the screen** brings the application to the front and shows where its control is, **Copy the full name**, **See in the name mapping** and **See in the open application**. Highlighting is also in the inspector and in the map. `Esc` cancels the dragging.

**Changing an object of the name mapping.** In the map, choosing an object shows its name and the properties by which it is recognised, and they are changed there: a value may have `*`, that is any text. **Apply the changes** gives it its new name also in the tests, the scripts and the tables of the projects with that map, in one step to undo. A script that has the object in a variable, as `form.save` after `form := Aliases.App.Form`, is not changed: its line is said, to look at it. **Remove from the map** takes it out with what it has inside, only when nothing names it.

**Keeping the name mapping up to date.** As in TestComplete, it does not have to be written by hand:

- **When a step is created** with a control that is not in the map, the control enters by itself, with those that contain it. If the test is in several projects, in the map of all of them. It is undone together with the step.
- **Update with the open application**, in the view of the map, compares it with everything visible at that moment: it shows the controls that are missing and those whose class has changed, and lets
  choose which ones enter. The windows and tabs of interest have to be open in the application first. Labels, shapes and images are not marked at first. It removes nothing: a window that is not open may still exist.
- **Search what is hidden too**, in that list, adds the other tabs and the panels that are not seen of the open windows. They are not marked at first.
- **When steps are pasted, or a test is taken or copied to another project**, the controls that they use and only the map of origin had enter its map. It is undone together with the change.
- **An object that is not in the map** is said below it, in the panel of values. The runner looks for it by its Delphi name, and **Add it** puts it in the map from that of another project or, otherwise, from the open application.
- **When running**, the log says which controls were found without being in the map. When each project ends, the runner adds them to its map, unless that is turned off in the settings.
- **Only the unused ones** leaves in the view of the map the objects that no test, script, table or plan of the folder of the suites names. **Remove them from the map…** takes them out, after
  asking; it can be undone, and the file does not change until it is saved. A name that a script builds on the fly is not noticed.
- **Other programs** shows those that no project of the suite opens and no test or script names. When it is not marked they do not appear, not even when choosing an object or in `Ctrl+P`.
- Of each control, its class and its Delphi name are stored, as almost all the maps do. Those without a name cannot enter.

From an object, a step is added below the chosen one in the test. The right button on a property adds a checkpoint with the value that it has at that moment.

## What is near the suite

The folder of the suites does not have to be set. Studio looks at the folder of the open one and, at most, at the two above, and keeps the highest one that has something else: other suites or projects, or files that the suite uses. It does not
go on if it reaches the folder of a repository (`.git`), that of the user or another one of Windows, or if there are too many folders. From there come the projects that share a test, those that change when something is renamed, what can be added
and the suites that are offered.

## Settings

They are all in one window, **Settings**, by sections and with a search box. Each change is saved at once. A dot marks those that are not the default, and the arrow next to them restores them;
**Reset everything…** does it with all of them, after asking. The menus keep the ones that are changed often.

- **How the tests are run** (what to do on failure, waits, pictures, isolation…) is kept in `conf\runner.ini`, the file of the runner, so they run in the same way from Studio and from the console. The rest is in
  `conf\OpenGUITestStudio.ini`. They are made with the first change, from the examples that are next to them. Both files explain each setting, and writing in them does not touch anything else. If they are changed with Studio open, they are read again.
- **What an agent of AI can do** is in **Agents**: read, which is the usual, and also run the tests, change the suite in the window and save it; and in which folders. `Ctrl+Z` undoes what it changes. It comes by `OpenGUITestMcp.exe` ([how to set it up](mcp.md)), works with the suite that is open, and what it does is said at the bottom of the window.
- **Those of each project** are not there, but in its **Properties** tab: they are stored in the project, for everybody who uses it.
- **The use of the real mouse and keyboard** is turned off by itself when Studio is closed: if it stayed on, it would take the computer in the next run.
- What is said when opening it (`OpenGUITestStudio.exe --theme=light --pictures=errors`) goes first, only counts that time, and cannot be changed in the window.

The window is drawn with OpenGL and, where there is none, as in some virtual machines, with DirectX 12, which Windows can also do without a graphics card. It can be chosen with `graphics`: `opengl`, `directx` or `software` (DirectX without
a card). Without a card it is the processor that draws, so with a very big window, as in a 4K screen, it goes less smoothly: when there is a card, `auto` is better. With an NVIDIA card, the notice of its overlay (`Alt+Z`) may appear when Studio is opened: it belongs to the NVIDIA application, and is turned off there.

## New versions

When Studio is opened, once a day at most, it asks GitHub whether there is a later version, and says it at the bottom, on the right, with a link that opens its window, and by itself in that window, with what is new in it, that has **Do not show it again** (`update_window=no`). Nothing is said of the computer or of the suites.
**Update** downloads its zip from GitHub, compares it with the hash that GitHub gives of it and leaves it next to the program. Nothing changes until **Open it again now**: then the new files take the place of the old ones, the settings of `conf` stay, and Studio opens with the same suite. If a file cannot be changed, all go back to how they were. It does not do it during a run, nor in a folder where it cannot write. Without it, **Go to the download** opens the page of the version, with its zip and its installer.
When Studio was installed with its installer, **Update** takes the installer of the new version instead of the zip, checked in the same way, and **Open it again now** runs it without its windows: it takes some seconds, and Windows also knows which version there is.
A release only looks for later releases, and a version of `develop` (its number has `-dev`) only for later ones of `develop`, that are published as pre-releases. **Settings** → **Editor** → **Say when there is a later version** turns it off (`updates=no`), and **Help** → **Check for updates** asks at any time: when there is one, a window shows this version, the new one, what is new in it and its page. It is also in **About OpenGUITest Studio**.
The runner never asks.

## Limitations

Projects and suites cannot be renamed.
