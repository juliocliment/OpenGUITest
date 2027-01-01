# Comparison with TestComplete

This document lists the features of **TestComplete 15.86** and whether **OpenGUITest** supports them, in the version that this document comes with. Last updated: 1 January 2027.

- ✅ **Yes.** · 🟡 **Partly:** the note says what is missing. · ❌ **No.**
- "Yes" means that, well configured, it does what TestComplete does, whatever it is made with; not that it is identical in every case. Details and limits are in the guides of the [runner](runner.md) and of [Studio](studio.md).
- A ❌ does not mean that the feature is planned. Web and mobile testing are out of scope.
- The features are taken from the official documentation listed in [Sources](#sources). Entries that do not come from one of its lists are marked with ◦.

## Summary

| Section | ✅ | 🟡 | ❌ | Total | Full | Full or partly | |
|---|--:|--:|--:|--:|--:|--:|---|
| Technologies | 5 | 5 | 6 | 16 | **31 %** | 63 % | ███▒▒▒░░░░ |
| Project items | 5 | 4 | 9 | 18 | **28 %** | 50 % | ███▒▒░░░░░ |
| Steps: running them | 59 | 0 | 23 | 82 | **72 %** | 72 % | ███████░░░ |
| Steps: creating them in the editor | 59 | 0 | 23 | 82 | **72 %** | 72 % | ███████░░░ |
| Languages | 7 | 0 | 0 | 7 | **100 %** | 100 % | ██████████ |
| Script objects | 30 | 8 | 7 | 45 | **67 %** | 84 % | ███████▒░░ |
| Everyday work ◦ | 16 | 6 | 2 | 24 | **67 %** | 92 % | ███████▒▒░ |
| Exporting results | 6 | 0 | 0 | 6 | **100 %** | 100 % | ██████████ |
| Command line | 24 | 6 | 8 | 38 | **63 %** | 79 % | ██████▒▒░░ |
| Integrations | 0 | 5 | 11 | 16 | **0 %** | 31 % | ▒▒▒░░░░░░░ |
| Intelligent Quality | 2 | 1 | 4 | 7 | **29 %** | 43 % | ███▒░░░░░░ |

In the bars, █ is full support, ▒ is partial and ░ is missing.

The numbers and percentages count rows, not importance: of the 82 operations, 18 are in the Web and Mobile categories, which are out of scope. **Without those 18, the runner fully supports 92 % of the operations, and the editor creates 92 %.**

OpenGUITest is intended for TestComplete suites of **Windows desktop applications**, made with keyword tests, Gherkin scenarios and scripts.
It sees Java (JavaFX, Swing, AWT and SWT) and 32-bit Delphi (VCL) applications from the inside, with their own properties and methods. Those of .NET are tested through UI Automation and, for what only the program knows, from the inside too. The others, such as those of Win32, only through UI Automation: their controls, texts and values.
It does not support web or mobile testing.

To find out whether a suite uses unsupported features, `OpenGUITestRunner check <suite>` reports them without running anything. In a keyword test with an unknown kind of step the others run, and that one is an error in the log. Studio shows that step and keeps it unchanged when saving.

## Applications that can be tested

<!-- table: Technologies -->
| Technology | | Notes |
|---|---|---|
| JavaFX | ✅ | From the inside, with an agent of its own: running tests, inspecting and recording, with the properties of TestComplete, its menus and the methods of Java. Tested with the JavaFX of Java 8, 11, 17 and 25, of 32 and 64 bits |
| Java: AWT, SWT and Swing | ✅ | From the inside: running tests, inspecting and recording, with the names, the properties and the menus of TestComplete and the methods of Java. Tested with Java 8, 11, 17 and 25, of 32 and 64 bits; SWT, with 3.115 and 3.136, of 64. |
| .NET: WinForms and WPF | ✅ | Through UI Automation and, what only the program knows, from inside: any property or method of a control, with .NET Framework 4 and the modern .NET, of 32 and 64 bits |
| Win32 and Visual C++ | 🟡 | Through UI Automation: controls, texts and values. Tested with programs of Windows |
| Dialogs of Windows | ✅ | Open, save, messages and classic menus |
| Delphi (VCL), 32-bit | ✅ | From the inside: properties, fields and methods of the application, with an agent of its own |
| Delphi and C++Builder, 64-bit | 🟡 | Only through UI Automation: controls, texts and values, without what is internal. Not tested |
| C++Builder (VCL) | 🟡 | Not tested. In 32 bits it may be recognised as those of Delphi; otherwise, through UI Automation |
| Qt | 🟡 | What its accessibility says. Not tested |
| Visual Basic 6, PowerBuilder, FoxPro, Access, InfoPath, Oracle Forms | 🟡 | What their accessibility says. Not tested |
| Enterprise Apps: SAP GUI, Salesforce, Dynamics 365 | ❌ | |
| Web: Edge, Chrome, Firefox and Internet Explorer | ❌ | Out of scope |
| Browsers inside an application (CEF, Electron, WebBrowser) | ❌ | |
| Adobe AIR and Silverlight | ❌ | |
| Mobile: Flutter, Android and iOS | ❌ | Out of scope |
| Web services (SOAP and WSDL) | ❌ | A script can make HTTP requests with `aqHttp` |

## Project items

<!-- table: Project items -->
| Item | | Notes |
|---|---|---|
| Execution Plan | ✅ | Groups, order, enabling, parameters, repetitions, description and the "On error" of each test, seen and changed in the editor and followed when running |
| Keyword Testing | ✅ | Created, recorded, edited, run and debugged. Its steps are below |
| Name Mapping | ✅ | The name of each object and the properties that recognise it are changed, it is filled in when recording or running, and cleaned of what is not used. Only maps of desktop objects. Required children and templates are kept, and not shown |
| Script | ✅ | A project has units of one language, chosen when it is created. The languages and the objects are below |
| Stores | 🟡 | `Tables`, `Regions`, `Files`, `XML`, `DBTables` and `Objects`. Without `WebTesting`, that is for web pages. Tables of version 14 are run, but not edited |
| Tested Applications | 🟡 | Opens programs and `.bat` files, with parameters and working folder. One that has to be launched as another user is an error, and with the debugger or AQtime, a warning |
| Events | 🟡 | Each one is answered with a routine or a keyword test, chosen in the editor and called when running. The 18 of TestComplete. Without those of COM objects, nor those of web tests |
| Image Repository | 🟡 | Used by the steps and the scripts, and made in Studio: pictures are captured from the application or added from a file, several for a control if it is not always seen in the same way. TestComplete has not opened one made here yet. Without what is only for mobile applications |
| Scenarios (BDD, Gherkin) | ✅ | In JavaScript, JScript, VBScript and Python, as there. The words of 12 languages. They are not taken from CucumberStudio |
| User Forms | ❌ | |
| Low-Level Procedures Collection | ❌ | |
| Network Suite | ❌ | TestComplete says that it will be removed |
| Web Services | ❌ | |
| Selenium or Unit Testing | ❌ | |
| ReadyAPI or SoapUI | ❌ | |
| Android Gesture Collection | ❌ | |
| Manual Tests | ❌ | Deprecated in TestComplete |
| ODT | ❌ | Deprecated in TestComplete |

## Steps of the keyword tests

These are all the operations in its documentation. "Run" is the runner; "Create", whether the editor can add new ones. Those that run and are not created are seen in the editor. **"From a script"** means that there is no step,
but it can be done with code.

<!-- steps -->
| Operation | Run | Create | Notes |
|---|---|---|---|
| **Test Actions** | | | |
| On-Screen Action | ✅ | ✅ | The actions that there are, in the next section |
| Call Object Method | ✅ | ✅ | Of an object that is not known, only what all the controls have is offered |
| Menu Action | ✅ | ✅ | Popup menus and main menu. That of Delphi, not tested |
| If Object | ✅ | ✅ | Its six conditions: exists or not, visible or not, enabled or disabled |
| Process Action | ✅ | ✅ | Closing, terminating, waiting, searching in it, saving its memory, and all that it says of itself. Without `AppDomain`, `JavaRuntime` and `MSAAObject`, nor the objects of the technologies that are not here |
| Run Keyword Test | ✅ | ✅ | |
| Run Script Routine | ✅ | ✅ | |
| Run Code Snippet | ✅ | ✅ | In the language of the project |
| Run TestedApp | ✅ | ✅ | |
| Run Test | ✅ | ✅ | A test, a routine, a tag or an expression with tags. The first two are created with their own steps |
| Find Object | ✅ | ✅ | With as many properties as are needed |
| Image Based Action | ✅ | ✅ | Without the ones of phones: `Touch`, `LongTouch`, `CheckImage` |
| **Statements** | | | |
| If... Then | ✅ | ✅ | |
| Else | ✅ | ✅ | |
| While Loop | ✅ | ✅ | |
| For Loop | ✅ | ✅ | |
| Group | ✅ | ✅ | |
| Set Variable Value | ✅ | ✅ | |
| Return | ✅ | ✅ | |
| Stop Execution | ✅ | ✅ | |
| Try | ✅ | ✅ | |
| Finally | ✅ | ✅ | |
| Catch | ✅ | ✅ | With its three last results. The code is always that of an error in a script |
| Label | ✅ | ✅ | |
| Go to Label | ✅ | ✅ | |
| **Checkpoints** | | | |
| Property Checkpoint | ✅ | ✅ | Also created when recording and from the inspector |
| Table Checkpoint | ✅ | ✅ | With key columns, and cells that are not compared |
| Region Checkpoint | ✅ | ✅ | |
| Compare Properties | ✅ | ✅ | |
| File Checkpoint | ✅ | ✅ | |
| Compare Files | ✅ | ✅ | |
| Compare Pictures | ✅ | ✅ | Files `.png`, controls and those of `Regions` |
| Database Table Checkpoint | ✅ | ✅ | With key columns. The provider has to be of 64 bits |
| XML Checkpoint | ✅ | ✅ | |
| Web Service Checkpoint | ❌ | ❌ | |
| Web Accessibility Checkpoint | ❌ | ❌ | |
| Web Comparison Checkpoint | ❌ | ❌ | |
| Mobile Checkpoint | ❌ | ❌ | |
| **Logging** | | | |
| Log Message | ✅ | ✅ | Message, event, warning and error |
| Append Log Folder | ✅ | ✅ | |
| Pop Log Folder | ✅ | ✅ | |
| Log Attributes | ✅ | ✅ | The steps of the log take it in `Attrib` |
| Post Screenshot | ✅ | ✅ | The runner also takes pictures by itself, as `--pictures` says |
| **Miscellaneous** | | | |
| Comment | ✅ | ✅ | |
| Delay | ✅ | ✅ | |
| Push Indicator Text | ✅ | ✅ | It is seen in the status window |
| Pop Indicator Text | ✅ | ✅ | |
| **Data Access** | | | |
| Data-Driven Loop | ✅ | ✅ | CSV, Excel without needing it, tables and queries of a database, and `Table` variables. For a database, its provider has to be of 64 bits |
| Load from File | ✅ | ✅ | |
| Save to File | ✅ | ✅ | |
| Send Request | ✅ | ✅ | |
| **Excel** | | | |
| Excel - Add Row | ✅ | ✅ | Only `.xlsx`. Excel is not needed |
| Excel - Read Value | ✅ | ✅ | |
| Excel - Write Value | ✅ | ✅ | Only `.xlsx`. Excel is not needed |
| Excel Checkpoint | ✅ | ✅ | The values of the cells, not their format |
| **Performance** | | | |
| Start | ✅ | ✅ | |
| Check | ✅ | ✅ | |
| Get Value | ✅ | ✅ | |
| Group Check | ✅ | ✅ | |
| **AI** | | | |
| OCR Action | ✅ | ✅ | Windows reads the text, in this computer: the words may not be the same. Without `DblClickM`, `DragM` and `DragR`, nor those of phones: `Touch`, `LongTouch`, `TouchNextTo` |
| OCR Checkpoint | ✅ | ✅ | The same. Capitals do not count, as in TestComplete with its settings by default |
| PDF Checkpoint | ✅ | ✅ | Without any add-on or server. As there, texts inside pictures are not read, and nor is an encrypted PDF |
| PDF to Text | ✅ | ✅ | The same. From a script, with `PDF.ConvertToText` or `PDF.GetTextContent` |
| Web Audits Checkpoint | ❌ | ❌ | |
| **Web** | | | |
| Browser Loop | ❌ | ❌ | |
| If Browser | ❌ | ❌ | |
| Navigate | ❌ | ❌ | |
| Remote Browser Loop | ❌ | ❌ | |
| Run Browser | ❌ | ❌ | |
| Run Remote Browser | ❌ | ❌ | |
| Run Virtual Browser | ❌ | ❌ | |
| Set Virtual Browser Orientation | ❌ | ❌ | |
| Virtual Browser Loop | ❌ | ❌ | |
| **Mobile** | | | |
| Device Keys | ❌ | ❌ | |
| Device Loop | ❌ | ❌ | |
| Device Touch | ❌ | ❌ | |
| Image Touch | ❌ | ❌ | |
| Install Package | ❌ | ❌ | |
| Play Gesture | ❌ | ❌ | |
| Run Remote Device | ❌ | ❌ | |
| Select Device | ❌ | ❌ | |
| Set Device Orientation | ❌ | ❌ | |

### Actions on a control

What the runner understands in an On-Screen Action or in a script. TestComplete has more, depending on the kind of control. They are not compared here.

| For | Actions |
|---|---|
| Clicking | `Click`, `ClickR`, `DblClick`, `HoverMouse`, `Drag`, `MouseWheel` |
| Typing | `Keys`, `SetText`, `Clear`, and `wText` |
| Counters and dates | `wValue`, `wDate`, `wTime` |
| Buttons and check boxes | `ClickButton`, `SetChecked`, `wState` |
| Lists and trees | `ClickItem`, `ClickItemXY`, `SelectItem`, `wItem`, `wItemCount`, `wItemList`, `wSelectedItem` |
| Grids | `ClickCell`, `DblClickCell`, `ClickColumnHeader`, `wValue`, `wRowCount`, `wColumnCount` |
| Tabs and menus | `ClickTab`, `PopupMenu.Click`, `MainMenu.Click` |
| Windows and focus | `Activate`, `BringToFront`, `Close`, `SetFocus`, `RemoveFocus` |
| Waiting and searching | `WaitProperty`, `Exists`, `Find`, `FindChild` |

In 32-bit Delphi applications, the properties and methods of the application itself can be used too. In the others there are fewer: they are in [the guide of the runner](runner.md#applications-that-are-not-made-with-delphi).

## Scripts

<!-- table: Languages -->
| Language | | Notes |
|---|---|---|
| DelphiScript | ✅ | TestComplete calls it legacy |
| JavaScript | ✅ | Recommended by TestComplete. It is that of 2017 too, with `require`, `async`, `$get`, `$set`, `equal`… |
| Python | ✅ | Recommended by TestComplete. With a Python that is installed, 3.8 or later, chosen in Studio: with 3.13, the same version as TestComplete |
| VBScript | ✅ | |
| JScript | ✅ | Legacy |
| C#Script | ✅ | Legacy. It is JScript with another name |
| C++Script | ✅ | Legacy. The same |

<!-- table: Script objects -->
| Object | | Notes |
|---|---|---|
| aqConvert | ✅ | |
| aqDateTime | ✅ | |
| aqString | ✅ | |
| aqFile | ✅ | Text and binary files |
| aqFileSystem | ✅ | With the version and the certificate of a file, and network drives |
| aqObject | ✅ | With the lists of properties, methods and fields of the controls and of these objects, and `SaveObjectSnapshotToFile`. No object has events |
| aqEnvironment | 🟡 | All that is only asked, and the keyboard of a program. Without `SetLocaleInfo` or `RebootAndContinue`, that change the computer |
| aqUtils | ✅ | |
| aqHttp | ✅ | |
| aqHttpStatusCode | ✅ | |
| aqPerformance ◦ | ✅ | |
| aqTestCase ◦ | ✅ | |
| Sys | ✅ | Processes and windows of any program, looking for them, keys, highlighting, OLE objects, the clipboard, and all that it says of the computer, of its Windows and of the desktop. Its mouse and its keys are always the real ones. `Browser` finds none, and `Restart` and `Shutdown` are errors, on purpose |
| Log | 🟡 | Messages, events, warnings, errors, checkpoints, folders, pictures, files and links, with their colours, letters and priority, how many there are, who called whom, `CustomMessage` and `SaveResultsAs`. The pictures are always PNG, whatever `SetDefaultPictureConfiguration` says. Without sending it to a bug tracker |
| Aliases | ✅ | |
| NameMapping | ✅ | |
| Project | ✅ | `Logs` is always empty, as in TestComplete when it is launched from the command line |
| ProjectSuite | ✅ | |
| Runner | 🟡 | `Stop`, `Halt`, `CallMethod`, `Start` and `Pause`, that does nothing. `CallObjectMethodAsync` and `SetObjectPropertyAsync` go on while the program does it. With Delphi and JavaFX, this last has not been tested |
| Options | ✅ | `Run`: `Timeout` and `Delay` can be changed during the test. The others are only remembered |
| ADO | ✅ | Connection, command, query, set of data, table and stored procedure, also to change their rows, and the objects of Windows |
| DDT | ✅ | Excel, CSV and ADO |
| Files | ✅ | What a script adds goes to the list of the project, if it has one |
| Regions | ✅ | With its list, that a script changes, looking for a picture inside of another one, and masks |
| BuiltIn | 🟡 | What is used most. TestComplete calls it obsolete |
| HISUtils | ✅ | `StopWatch` and `RegExpr`, with all their members |
| JavaClasses | 🟡 | The classes and the .jar files of Java Bridge, with Java 8 or later installed. Without Java, only the text of a PDF with PDFBox. The numbers of the methods that have the same name have not been compared with TestComplete |
| WshShell | ✅ | The one of Windows |
| XML | ✅ | The same |
| OCR | 🟡 | `Recognize`, with its blocks and its tables: reading, checking, clicking, dragging and typing. Windows reads the text, in this computer, instead of a service of SmartBear: the words may not be the same. Without the old `CreateObject` |
| Objects | ✅ | Controls that are kept with their properties and with what they have inside, and compared, from any language: `Check`, `Compare`, `Save`, `Update` and the rest. Without `Load`. The private members of .NET are not kept |
| Indicator | ✅ | Its text is seen in the status window |
| UserForms | ❌ | |
| Utils | ✅ | Timers call their routine between two lines and while something is waited for |
| Win32API | 🟡 | Its constants, functions and structures, almost all of them. Those that end the program or the session are refused. A routine of the script can be given to EnumWindows and the like, that TestComplete does not do |
| DLL | ✅ | Libraries of 32 and of 64 bits, with their own structures, texts of OLE, variants and routines that they call. Without objects of OLE (vt_dispatch), vt_clsid, or vt_bstr and vt_variant inside of a structure |
| dotNET | ✅ | The basic types of .NET Framework and the libraries of `CLR Bridge`. In 64 bits: one that is only of 32 cannot be read. Without events |
| WMI | 🟡 | Only of this computer. `RestartComputer` is an error, on purpose |
| BDE | ❌ | |
| DbgServices | ❌ | |
| DebugAgent | ❌ | |
| Jira | ❌ | |
| slPacker | ✅ | |
| AQtimeIntegration | ❌ | |
| ManualTestBuilder | ❌ | |

The exact list of what there is of the `aq…` objects is in `formats/src/members.rs`, and `OpenGUITestRunner check` says what a script uses and is missing.

## Creating, running and seeing results

These features are grouped by subject, as the documentation of TestComplete does not have a single list of them.

<!-- table: Everyday work ◦ -->
| Feature | | Notes |
|---|---|---|
| Recording a test | 🟡 | Clicking, typing, choosing, dragging, menus, dialogs of Windows and checkpoints. Partly tested |
| Recording scripts | ✅ | With a script open, what is done is a new routine at its end, in its language. The same that is recorded in a keyword test |
| Object Browser and Object Spy | ✅ | The inspector: all the programs that are open, their tree, properties, fields, methods and picture, pointing, highlighting, and mapping a control or what it has inside |
| Debugging | ✅ | Breakpoints, with a condition or without it, step by step, call stack, changing values, evaluating and watching, in tests and in scripts |
| Running from a step | ✅ | To the end, or only some steps. Not inside a loop |
| Script editor | ✅ | Colours, errors, routines, who uses them, folding and code completion, in every language, also of what a call gives. Of a control it offers what the open program says of it, and otherwise what is usual in its class |
| Converting a test to a script | 🟡 | From its menu in the tree, in the language of the project. What has no line of code that does the same, such as the steps of files, OCR, Excel or labels, is written as an error and told |
| Find and replace in the whole suite | ✅ | Shows each change before making it |
| Variables and parameters of a test | ✅ | Each entry of the plan gives its values to the parameters, or a variable of the project or of the suite |
| Project variables | ✅ | Also `Password`, and the persistent ones, that keep their value from a run to the next one in the same files as TestComplete. What TestComplete kept of a password is not read |
| Suite variables | 🟡 | The same. Edited in Studio, and shared by the projects of a run. Chosen as the value of a step, or as where it stores something |
| Data from Excel, CSV and databases | ✅ | With a variable and a "Data-Driven Loop", whose columns are the value of any step, or from a script |
| Generating test data | 🟡 | In a CSV file, that feeds a Data-Driven Loop. Not in a Table variable |
| Playback settings of the project | 🟡 | The seven that change most. "On object recognition error" is not told apart, nor is the test run again with "Stop and rerun current item" |
| Real mouse and keyboard | ✅ | `--input physical`. By default they are sent to the application, and the computer is free |
| Running again the tests that fail | ✅ | `--retry`, with what opens and closes the application, and it says which ones are unstable |
| Time limit of a test | ✅ | That of each entry and each group of the plan, and of each project of the suite, also edited; one for all, with `--max-test`, and another one for the whole run, with `--max-run` |
| Tags | ✅ | Of keyword tests and of routines, to choose what runs, also as an entry of the plan |
| Running tests in parallel | ❌ | One run at a time in each computer |
| Distributing tests among computers | ❌ | |
| Self-healing | ✅ | With `--heal`, a control that has changed is found by its class, by texts like those it had and by its picture in the name mapping, with a warning, and Studio takes the change to the map from the log. Tested with WinForms, WPF and Swing. A control that is not in the map is looked for by its Delphi name |
| Log with details and pictures | ✅ | Kept in the `Log` folder in the format of TestComplete, and those of TestComplete are read |
| Converting the suites of older versions | 🟡 | A copy, from TestComplete 7 to 14, also when some of its files are missing. Not the stored objects nor the low-level procedures |
| Accepting the new value from a failure | ✅ | Properties, tables, pictures, files, XML, PDF and workbooks |

<!-- table: Exporting results -->
| Format | | Notes |
|---|---|---|
| JUnit | ✅ | |
| HTML | ✅ | A report of its own, and the `.htmlx` that the Jenkins plugin reads |
| tcLogX | ✅ | |
| MHT | ✅ | A single file, with its pictures. All of them, also from the menu of a log in Studio |
| XML | ✅ | The folder of files that TestComplete calls so. Every run leaves it, unless `--formats` says otherwise |
| PDF | ✅ | From the menu of a log in Studio, or with `OpenGUITestRunner export`. Microsoft Edge makes it, or Google Chrome |

## Command line

The runner has its own options (`runner --help`) and also accepts those of TestComplete and TestExecute, which are the ones compared here.

<!-- table: Command line -->
| Argument | | Notes |
|---|---|---|
| file_name | ✅ | `.pjs` and `.mds` |
| /run | ✅ | |
| /project | ✅ | |
| /projectitem | 🟡 | Keyword tests, routines and scenarios |
| /test | 🟡 | Those of the plan, loose keyword tests, routines and scenarios, and `@tags`. Not those of other kinds, such as unit tests |
| /unit | ✅ | |
| /routine | ✅ | |
| /tags | ✅ | |
| /SelfHealing | ✅ | `On` and `Off`, also as `/SH` and as `--heal` |
| /PSVar | ✅ | |
| /PrjVar | ✅ | |
| /ExportLog | ✅ | `.tclogx`, `.htmlx` and `.mht` |
| /ExportLogToXMLAlso | ✅ | Those files are always left with the run |
| /SkipVisualizerData | ✅ | Accepted: there are no pictures of the Visualizer. `--pictures` says which ones are taken |
| /ExportSummary | ✅ | The same JUnit as TestComplete. Also with `--export-summary` |
| /ExportDetailedSummary | ✅ | Accepted. TestComplete 15.86 writes nothing with it, and here neither |
| /ErrorLog | ✅ | |
| /NoSummary | ✅ | In the exported `.htmlx`. Also with `--no-summary` |
| /ShareResults | ❌ | |
| /SharedResultsName | ❌ | |
| /SharedResultsExpireIn | ❌ | |
| /exit | ✅ | |
| /SilentMode | ✅ | It never asks anything |
| /ForceConversion | 🟡 | Accepted; it converts nothing |
| /Timeout | ✅ | Seconds for the whole run. Also with `--max-run` |
| /ns | ✅ | It never shows a splash screen |
| /agpatcheroff | ✅ | Accepted: nothing is patched |
| /UsageStatistics | ✅ | Accepted: nothing is collected |
| /install | ❌ | An error that says why: the plug-ins only work inside of TestComplete |
| /uninstall | ❌ | The same |
| /EnableModule | 🟡 | Accepted, with a warning: there are no modules to turn on or off, and those that are not named are not turned off |
| /RestServerPort | ❌ | Accepted, with a warning: that service is not here. The runner has an API of its own, only to read |
| /ForkLimitUnlimited | 🟡 | Accepted, with a warning: it is about web pages, that are not tested |
| /ForkLimitBrowser | 🟡 | The same |
| /ZephyrVersion | ❌ | |
| /ZephyrCycle | ❌ | |
| /DisableExternalReporting | ✅ | Accepted: nothing is sent anywhere |
| /AccessKey | ✅ | Accepted; no licence is needed |

An argument with a ❌ is not ignored, unless its note says so: the run does not begin, and says which one it is.

## Integrations

<!-- table: Integrations -->
| With | | Notes |
|---|---|---|
| Jenkins | 🟡 | Through `junit.xml`, or with the files of the TestExecute plugin. The plugin does not find this program by itself. Not tested in a real Jenkins |
| Other continuous integration systems | 🟡 | GitHub Actions, with [an action of its own](runner.md#continuous-integration), tested there also with windows. The others, with JUnit and exit codes; the guide has an example of GitLab, that has not been tried |
| Bamboo | 🟡 | With JUnit and exit codes: the guide says how. Not tested |
| Azure DevOps and Team Foundation Server | 🟡 | Without an adapter of its own: the guide has an example. Not tested |
| Source control | 🟡 | Nothing inside the editor, but only what is edited changes, so the diffs are small |
| Visual Studio | ❌ | |
| Issue tracking | ❌ | |
| Zephyr Essential and Enterprise | ❌ | |
| QAComplete | ❌ | |
| HP Quality Center | ❌ | |
| Selenium | ❌ | |
| BitBar | ❌ | |
| CucumberStudio | ❌ | |
| ReadyAPI and SoapUI | ❌ | |
| Unit testing | ❌ | |
| AQtime | ❌ | |

## Intelligent Quality add-on

<!-- table: Intelligent Quality -->
| Feature | | Notes |
|---|---|---|
| PDF to Text | ✅ | Its two steps and its two methods, without the add-on |
| Optical Character Recognition | 🟡 | From the scripts, and read by Windows. Without its steps |
| Visual Object Detection | ❌ | |
| Self-Healing Tests | ✅ | By the class, the texts and the picture of the control. Off by default |
| Data Generator AI | ❌ | |
| Headless Web Browser support | ❌ | |
| Web Audits checkpoint | ❌ | |

## Other features of OpenGUITest

These features are not part of the comparison. TestComplete may have similar ones.

- **Checking a suite without running it:** `OpenGUITestRunner check`, and the list of problems of the editor.
- **Leaving the computer alone:** redirecting printers and files, not opening documents and not reaching other computers.
- **Slow computers:** `--patience` multiplies the waits, and `--cpu` imitates a slow computer.
- **For agents of AI**, a bridge of the Model Context Protocol with Studio: they read the suite that is open, run its tests, say what failed, look at the application and write tests.
- **Following a run from outside**, with a local, read-only API: what it is doing, its log, the errors with their steps, and the windows of the application.
- **Small changes:** when saving, what has not been touched stays the same, byte by byte.
- **Nothing to install and no paid licence:** the programs and their settings are in one folder. Open source, GPL 3.

## Sources

Official documentation of TestComplete 15.86, as of 27 December 2026:
[modules](https://support.smartbear.com/testcomplete/docs/general-info/testcomplete-modules.html),
[technologies](https://support.smartbear.com/testcomplete/docs/general-info/supported-technologies/development-tools.html),
[project items](https://support.smartbear.com/testcomplete/docs/working-with/managing-projects/project-items/available-items.html),
[operations](https://support.smartbear.com/testcomplete/docs/keyword-testing/reference/index.html),
[languages](https://support.smartbear.com/testcomplete/docs/scripting/selecting-the-scripting-language.html),
[helper objects](https://support.smartbear.com/testcomplete/docs/scripting/helper-objects.html) and
[those of the extensions](https://support.smartbear.com/testcomplete/docs/working-with/extending/script/objects-reference/index.html),
[command line](https://support.smartbear.com/testcomplete/docs/working-with/automating/command-line-and-exit-codes/command-line.html),
[exporting results](https://support.smartbear.com/testcomplete/docs/testing-with/log/working-with/exporting/index.html) and
[integrations](https://support.smartbear.com/testcomplete/docs/working-with/integration/index.html).

TestComplete and TestExecute are trademarks of SmartBear Software, with no relation to this project.
