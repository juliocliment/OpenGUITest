# Changes

What is new for who uses OpenGUITest.

## 0.3.0

- **A new version can be extracted over the old one** without losing the settings. The zip only has an example of each file, `runner.example.ini` and `OpenGUITestStudio.example.ini`, with every setting explained; the real one is made with the first change.
- What is new in each version is in its page, in the zip and in Studio, in **Help** → **What is new**.
- **Logs can be deleted from Studio**, one of them or all but the last ones, with their menu in the tree or `Del`. They go to the Recycle Bin, and out of the list that TestComplete shows.
- **The name mapping and `TestedApps` can be taken out of a project**, with their menu in the tree or `Del`. Studio says before who uses them. Their file stays on the disk, or goes to the Recycle Bin if no other project has it.
- The folder of a new name mapping is chosen.
- **The steps PDF Checkpoint and PDF to Text**, without the add-on that TestComplete needs or any server. Studio takes the text of a PDF, keeps it in `Files`, and there it is chosen what is not compared. `PDF.ConvertToText` gives each text in its own line, as TestComplete.
- **The step Compare Pictures**, and `Regions.Compare` and `Utils.Picture` in the scripts. The difference is seen in the log.
- **The files, pictures and XML documents of a project are seen one by one in the tree**, inside of `Stores`.
- **Browse…** in the steps that work with a file.
- **The longest times of the plan are changed in Studio**: those of an entry, a group or a project. The runner also follows that of a group.
- **The log can be exported as `.mht`**, a single file with its pictures.
- **More of TestComplete in the runner:** `/ExportSummary` and `/NoSummary`, the steps **Push Indicator Text** and **Pop Indicator Text**, that Studio also creates, and the script objects `Indicator`, whose text is seen in the status window, `aqHttpStatusCode`, and what `Sys` says of the computer.
- Changing a value to code works in the projects of VBScript, JavaScript, JScript and Python: Studio read it as DelphiScript.
- **The controls of WinForms and WPF go to the name mapping with the names of TestComplete** (`WinFormsControlName`, `WPFControlName`), and it finds them there. Maps made before still work here.
- **The menus of WinForms and WPF are used as in TestComplete**, `StripMainMenu.Click('File|New')` in the form and `WPFMenu` in the menu, and they are recorded so. The box of WinForms is checked by its `wState`: there `ClickButton` takes no state.
- What is chosen in a menu is recorded in the language of the project.
- **The log in the format of TestComplete is closer to its own**: the groups of the plan are in its tree, a called test and a group of steps do not open a folder, closing a program is said, and `CompareProperty` and the errors of a code snippet are said with its sentences.
- **Studio says when there is a later version**, in a window with what is new in it, that can be told not to come again, and at the bottom on the right, with a link to its page. It asks GitHub when it is opened, once a day at most, and `updates=no` turns it off. **Help** → **Check for updates** asks at any time, and shows what is new. One of `develop` only looks for those of `develop`. The runner never asks.
- When a run made from Studio ends, its log opens by itself.
- **Studio is several times faster without a graphics card**, as in some virtual machines.
- The logs and the reports say the version of the runner that made them.
- The logs of a suite whose folder has another name are seen.
- The versions of `develop` are numbered on their way to the next one: `0.2.1-dev.3.1a2b3c4` goes before `0.2.1`. An editor of a version `-dev` from before this change does not see the new ones of `develop`, only the releases.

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
