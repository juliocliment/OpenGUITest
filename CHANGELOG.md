# Changes

What is new for who uses OpenGUITest.

## 0.5.0

Suites of older versions of TestComplete, recognition by picture and by text, and results closer to those of TestComplete.

### Check when you update

Some tests that passed may fail now, as they do in TestComplete:

- **What is not there:** checking that a missing object is not visible or not enabled is an error. Check that `Exists` is `False` instead.
- **Waiting:** asking whether an object exists waits for the *Auto-wait timeout* of the project, so tests that look for what is usually missing take longer. `WaitAliasChild("Form", 0).Exists` does not wait.
- **WinForms names:** `Name` and `FullName` of a control that is not mapped are `WinFormsObject("save")`, and not `UIAObject('Save')`. Searches, `Child` and `ChildCount` include hidden controls.
- **Comparisons:** values of different types, nulls and empty texts are compared as in TestComplete, in steps and in scripts.
- **Numbers and texts:** `StrToFloat` and similar functions follow the decimal separator of Windows, and whole numbers of DelphiScript have 32 bits.
- **Arguments:** a call without a required argument, or with more than the method has, is an error.
- **Data tables:** loops run over the rows kept inside a `Table` variable, and a table with wrong rows is an error.
- **Python:** an object used as a condition is an error. Ask for its `Exists`.
- **Persistent variables** begin with the value that the last run left, and not with the initial one. Delete the `.tcLS` file next to the project or the suite to start again.
- **`RunAs`:** a tested application that has to run as another user is an error, because it is not supported yet.

### Added

- **Convert suites of TestComplete 14 and earlier**, in a copy, from Studio or with `OpenGUITestRunner convert`.
- **Image repository:** find and click controls by their picture, at any scale of the screen, and take the pictures in Studio.
- **OCR:** read, check and click text on the screen. Windows reads it, and nothing leaves the computer.
- **Stored objects:** keep a control with its properties and compare it later.
- **Java applications with SWT**, such as those based on Eclipse: run, inspect and record.
- **All the properties and methods of WinForms and WPF controls**, in scripts and in the inspector.
- **C#Script and C++Script**, and `JavaClasses` to use Java libraries from a script.
- **Self-healing**, off by default: `--heal` uses the most similar control when one has changed, and says so in the log.
- **A GitHub action** to run suites, and guides for GitLab, Azure Pipelines and Bamboo.
- **Studio:** edit the objects of the name mapping and the options of each entry of the plan, record into a script, make up test data, and do more from the context menus.
- More methods and properties of processes, windows, `DLL`, `Win32API`, `ADO` and pictures.
- **Breakpoints with a condition**, and a list of all of them in Studio.
- **Convert a keyword test to a script**, from its menu in Studio, in the language of the project.
- **Any test runs from its menu in Studio**, also one that is disabled or that the plan does not have.
- Studio changes the rows of a `Table` variable, and goes to scenarios, files and pictures with `Ctrl+P`.
- In the tree of Studio: how each test went the last time, the keyboard, searches by tag (`@smoke`) and order by name.

### Changed

- **Faster** with .NET and other applications seen through UI Automation, and with large projects in Studio.
- A keyword test with an unknown step runs the others, and reports that one as an error.
- Objects, windows and menus that appear late are waited for in every kind of application.
- The log is closer to that of TestComplete, also in repeated groups and unexpected windows.
- Studio fits small windows and screens at 150 %.
- **Keys of Studio, as in TestComplete:** `Ctrl+F5` runs the project and `Ctrl+Alt+F5` the suite. From the chosen step is now `Ctrl+Shift+F5`, and only the chosen steps, `Ctrl+F10`.
- The log of Studio has the groups of the plan, and how each scenario went with its time.
- New suites begin with the language of the one that is open, or with JavaScript.
- The run, the problems and the search of Studio share the place below, in tabs, and files of scenarios are also made from **Add**.
- Each file of scenarios has its tab, and the actions of a log are told as the steps that did them.
- In a pause, Studio comes to the front and the window of the run hides. `front=no` leaves it as before.
- With changes that are not saved, Studio asks whether to save and run.
- `--retry` works with projects that open and close their own application.

### Fixed

- Renaming and **Who uses** reach the scripts of every language, and not only DelphiScript.
- Suites of TestComplete 12 were opened without their projects.
- Controls mapped by `ClrClassName` or `ClrFullClassName` were not found.
- Actions that could not be done are no longer in the log as done.
- A process kept by a script could be taken for another one with the same name.
- Lists and menus failed at times with `--input physical`.
- `check` reported functions of DelphiScript that do exist.
- Stopping a run from Studio lost its log: now it has what was done until then.
- Dim texts of Studio had little contrast, and some columns were cut with room to spare.

What is supported, and what is not, is in the [comparison](https://juliocliment.github.io/OpenGUITest/docs/comparison/).

## 0.4.1 - 2026-12-31

- **The notice of a later version, at the bottom of Studio, opens the window that updates it**, instead of its page in the browser.

## 0.4.0 - 2026-12-31

An installer, agents of AI in Studio, and an example to begin with.

### Check when you update

- **The runner is now `OpenGUITestRunner.exe`**, and not `runner.exe`. Change its name in your scripts and in Jenkins. Its settings stay in `conf\runner.ini`.
- **Programs that are already open** are not opened again unless the test says so, and `Close` and `Terminate` end all their copies.
- **Repeated groups and tests** repeat what they have inside too.
- **Modal windows:** using a menu, a button bar or `Close` of the window below one is an error.
- **`wItem(row, column)`** gives that column, and not always the first one.
- `Name` and `FullName` are written with double quotes, as in TestComplete.

### Added

- **An installer**, for your user and without an administrator. Studio updates what it installed.
- **Agents of AI can use Studio** through the Model Context Protocol, with `OpenGUITestMcp.exe`. They only read unless you allow more. [How to set it up](https://juliocliment.github.io/OpenGUITest/docs/mcp/).
- **CoffeeShop**, an example suite with its two applications.
- Pause and abort a run from its window.
- The whole log of a run in its local API, in `/log`.
- `ClrClassName` and `ClrFullClassName` of WinForms controls, and the first one in WPF.
- Searches by several properties in JavaScript and JScript.
- **Call Object Method** in Studio, with its objects, methods and parameters in lists.

### Changed

- **Much faster** with .NET and other applications seen through UI Automation.
- Studio has only one window: opening it again brings it to the front.
- Messages say which routine and which step they come from.
- The log is closer to that of TestComplete, and warns when the screen is locked.
- The folder of the program only shows the programs: the rest is in `libs` and `docs`.

### Fixed

- Projects in folders inside their suite were not seen.
- A window opened from a WinForms menu hid the whole application from the test.
- Pictures were cut with the screen above 100 %.
- Menu steps did not work with `MainMenu` and `StripMainMenu`.
- Big whole numbers of a CSV were written with an exponent.

## 0.3.0 - 2026-12-30

Java with Swing and AWT, Gherkin scenarios, and a Studio that updates itself.

### Check when you update

- **Relative paths** begin where they do in TestComplete: the folder of the project, that of the test for its data, and that of its list for `TestedApps`.
- **Comparisons 8 and 9 of a property** are "starts with" and its opposite, and not patterns.
- **`Log.CreateFolder`** only makes the folder. `Log.AppendFolder` also puts in it what comes next.
- **`aqString.Format`** writes decimals after a point, and `stLeading`, `stTrailing` and `stAll` are 1, 2 and 3.
- **`not @tag`** also takes what has no tags.
- **DelphiScript:** `Now` and `Date` are numbers, and the counter of a `for` ends one step after its limit.

### Added

- **Java applications with Swing and AWT:** run, inspect and record.
- **Gherkin scenarios**, and tests chosen by their tags.
- **Steps:** PDF Checkpoint, PDF to Text, Compare Pictures, Database Table Checkpoint, and Push and Pop Indicator Text.
- **Scripts:** `Win32API`, `DLL`, `dotNET`, `Storages`, `WMI`, `Sys.Clipboard`, most of `Log`, and many more functions of DelphiScript.
- **Logs are exported** from Studio or with `runner export`: web page, PDF, `.mht`, `.htmlx`, `.tclogx`, JUnit or text.
- **Studio updates itself** when you ask for it, and says when there is a new version. `updates=no` turns the notice off.
- **The inspector shows all the open programs**, and maps several controls at once.
- **Studio:** see and change stored files, create and remove any part of a project, delete logs, accept new pictures and files as the expected ones, and change the time limits of the plan.
- Code completion in every language, with the real properties of the open application.
- Several copies of a program in the same test, with `Sys.Process('App', 2)`.

### Changed

- A new version can be extracted over the old one without losing the settings.
- WinForms and WPF controls go to the name mapping with the names of TestComplete. Maps made before still work.
- Running step by step shows what comes next and which values have changed.
- Removing something from a project says first who uses it.
- Studio opens sooner, and is much faster without a graphics card.
- The log says when the session is locked and when an environment variable is missing.

### Fixed

- Whole numbers of 64 bits were lost.
- Properties such as `Log.ErrCount` were taken for methods in Python.
- Changing a value to code only worked in projects of DelphiScript.
- A JScript or VBScript script that ran out of time while it was starting could never end.

## 0.2.0 - 2026-12-28

### Applications and scripts

- **JavaFX**, of 32 and 64 bits, from the inside: running tests, inspecting and recording, with the properties and methods of Java.
- **JavaScript, JScript, VBScript and Python**, besides DelphiScript.
- **Data-driven tests** with CSV, Excel, databases and tables, and the steps that read, write and compare Excel files, without Excel.
- **Events**, answered with a routine or a keyword test.
- 19 more kinds of step can be run, and 24 more created, such as `Find Object`, `Compare Files`, `XML Checkpoint`, `Send Request`, `Go to Label` and those of performance.
- Variables of the suite. An entry of the plan can take the value of a parameter from a variable of the project or of the suite.
- Tags, to choose which tests run, and the options of TestExecute that its plugin of Jenkins uses.
- A minimum pace between actions, `--pace`, of 400 ms by default.

### Studio

- **Made for small screens too:** the projects, the operations and the values can be put away and unfold from a strip, the description of the steps can be hidden, and long names are cut instead of going over other texts.
- A new bar at the top, with new, record, run step by step, last report and settings.
- The default values of the parameters are seen in grey inside of their boxes, and a cross puts them again.
- Code completion in DelphiScript.
- A step that has just been added stands out for a moment.
- The guides, inside of the program.

### Runner

- The window that says how a run goes has the icon of the program and is all in English.
- The licenses of the libraries come with the programs, in `THIRD-PARTY.txt`.

## 0.1.0 - 2026-12-27

The first version: it opens, edits, records and runs suites of keyword tests and DelphiScript, for applications of Delphi of 32 bits and, through UI Automation, for others of Windows.
