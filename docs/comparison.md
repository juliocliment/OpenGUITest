# Comparison with TestComplete

This document lists the features of **TestComplete 15.86** and whether **OpenGUITest 0.1.0** supports them. Last updated: 27 December 2026.

- ✅ **Yes.** · 🟡 **Partly:** the note says what is missing. · ❌ **No.**
- "Yes" means that the feature is implemented, not that it is identical in every case. Details and limits are in the guides of the [runner](runner.md) and of [Studio](studio.md).
- A ❌ does not mean that the feature is planned. Web and mobile testing are out of scope.
- The features are taken from the official documentation listed in [Sources](#sources). Entries that do not come from one of its lists are marked with ◦.

## Summary

| Section | ✅ | 🟡 | ❌ | Total |
|---|---|---|---|---|
| Technologies | 2 | 6 | 8 | 16 |
| Project items | 3 | 4 | 11 | 18 |
| Steps: running them | 27 | 3 | 52 | 82 |
| Steps: creating them in the editor | 23 | 1 | 58 | 82 |
| Languages | 1 | 0 | 6 | 7 |
| Script objects | 6 | 20 | 19 | 45 |
| Everyday work ◦ | 9 | 6 | 7 | 22 |
| Exporting results | 3 | 0 | 3 | 6 |
| Command line | 6 | 6 | 26 | 38 |
| Integrations | 0 | 5 | 11 | 16 |
| Intelligent Quality | 0 | 1 | 6 | 7 |

The numbers count rows, not importance: of the 82 operations, 18 are in the Web and Mobile categories, which are out of scope.

OpenGUITest is intended for TestComplete suites of **Windows desktop applications**, made with keyword tests and DelphiScript, and has its deepest support for 32-bit Delphi (VCL) applications.
It does not support web or mobile testing, or projects with scripts in other languages.

To find out whether a suite uses unsupported features, `runner check <suite>` reports them without running anything. A keyword test with an unknown kind of step does not run. Studio shows that step and keeps it unchanged when saving.

## Applications that can be tested

<!-- table: Technologies -->
| Technology | | Notes |
|---|---|---|
| Delphi (VCL), 32-bit | ✅ | From the inside: properties, fields and methods of the application, with an agent of its own |
| C++Builder (VCL) | 🟡 | Not tested. In 32 bits it may be recognised as those of Delphi; otherwise, through UI Automation |
| Delphi and C++Builder, 64-bit | 🟡 | Only through UI Automation: controls, texts and values, without what is internal. Not tested |
| .NET: WinForms and WPF | 🟡 | Through UI Automation. Tested with sample applications. Without internal properties or methods |
| Win32 and Visual C++ | 🟡 | The same. Tested with programs of Windows |
| Dialogs of Windows | ✅ | Open, save, messages and classic menus |
| Qt | 🟡 | What its accessibility says. Not tested |
| Java: AWT, SWT and Swing | ❌ | It only finds out which Java the program uses (`runner java`). An experimental agent is in `tools/java`, not connected to the runner |
| JavaFX | ❌ | The same. UI Automation may show part of its controls. Not tested |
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
| Execution Plan | ✅ | Groups, order, enabling, parameters, repetitions and the "On error" of each test. Repetitions are followed when running |
| Keyword Testing | ✅ | Created, recorded, edited, run and debugged. Its steps are below |
| Name Mapping | ✅ | Edited, filled in when recording or running, and cleaned of what is not used. Only maps of desktop objects |
| Script | 🟡 | Only DelphiScript |
| Stores | 🟡 | `Tables`, `Regions` and `Files`. `Files` are compared when running, but not edited. The others, such as those of databases, XML or PDF, are missing. Tables of version 14 are run, but not edited |
| Tested Applications | 🟡 | Opens programs and `.bat` files, with parameters and working folder. The other ways of launching them, such as with another user, are not there |
| Events | 🟡 | They are seen in the tree. They are not handled when running |
| Image Repository | ❌ | |
| Scenarios (BDD, Gherkin) | ❌ | |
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
| Call Object Method | ✅ | 🟡 | Created as an On-Screen Action |
| Menu Action | ✅ | ✅ | Popup menus and main menu. That of Delphi, not tested |
| If Object | 🟡 | ✅ | Exists, visible, not visible and enabled |
| Process Action | 🟡 | ❌ | Close, terminate, wait, see whether it exists and search in it. Any other one is an error and does not touch the program |
| Run Keyword Test | ✅ | ✅ | |
| Run Script Routine | ✅ | ✅ | |
| Run Code Snippet | ✅ | ✅ | DelphiScript |
| Run TestedApp | ✅ | ✅ | |
| Run Test | ❌ | ❌ | |
| Find Object | ❌ | ❌ | From a script, with `Find` and `FindChild` |
| Image Based Action | ❌ | ❌ | |
| **Statements** | | | |
| If... Then | ✅ | ✅ | |
| Else | ✅ | ✅ | |
| While Loop | ✅ | ✅ | |
| For Loop | ✅ | ✅ | |
| Group | ✅ | ✅ | |
| Set Variable Value | ✅ | ✅ | |
| Return | ✅ | ✅ | |
| Stop Execution | ✅ | ✅ | |
| Try | ✅ | ❌ | |
| Finally | ✅ | ❌ | |
| Catch | ❌ | ❌ | From a script, with `try … except` |
| Label | ❌ | ❌ | |
| Go to Label | ❌ | ❌ | |
| **Checkpoints** | | | |
| Property Checkpoint | ✅ | ✅ | Also created when recording and from the inspector |
| Table Checkpoint | ✅ | ✅ | With key columns, and cells that are not compared |
| Region Checkpoint | ✅ | ✅ | |
| Compare Properties | ✅ | ❌ | |
| File Checkpoint | ✅ | ❌ | |
| Compare Files | ❌ | ❌ | From a script, with `Files.Compare` |
| Compare Pictures | ❌ | ❌ | |
| Database Table Checkpoint | ❌ | ❌ | |
| XML Checkpoint | ❌ | ❌ | |
| Web Service Checkpoint | ❌ | ❌ | |
| Web Accessibility Checkpoint | ❌ | ❌ | |
| Web Comparison Checkpoint | ❌ | ❌ | |
| Mobile Checkpoint | ❌ | ❌ | |
| **Logging** | | | |
| Log Message | ✅ | ✅ | Message, event, warning and error |
| Append Log Folder | ✅ | ✅ | |
| Pop Log Folder | ✅ | ✅ | |
| Log Attributes | ❌ | ❌ | |
| Post Screenshot | ❌ | ❌ | From a script, with `Log.Picture`. The runner also takes pictures by itself, as `--pictures` says |
| **Miscellaneous** | | | |
| Comment | ✅ | ✅ | |
| Delay | ✅ | ✅ | |
| Push Indicator Text | 🟡 | ❌ | The step that changes the text of the indicator is recognised, and does nothing |
| Pop Indicator Text | ❌ | ❌ | |
| **Data Access** | | | |
| Data-Driven Loop | ❌ | ❌ | From a script, with `DDT` |
| Load from File | ❌ | ❌ | From a script, with `aqFile` |
| Save to File | ❌ | ❌ | From a script, with `aqFile` |
| Send Request | ❌ | ❌ | From a script, with `aqHttp` |
| **Excel** | | | |
| Excel - Add Row | ❌ | ❌ | |
| Excel - Read Value | ❌ | ❌ | From a script, with `DDT.ExcelDriver` |
| Excel - Write Value | ❌ | ❌ | |
| Excel Checkpoint | ❌ | ❌ | |
| **Performance** | | | |
| Start | ❌ | ❌ | From a script, with `aqPerformance` |
| Check | ❌ | ❌ | From a script, with `aqPerformance` |
| Get Value | ❌ | ❌ | From a script, with `aqPerformance` |
| Group Check | ❌ | ❌ | |
| **AI** | | | |
| OCR Action | ❌ | ❌ | |
| OCR Checkpoint | ❌ | ❌ | |
| PDF Checkpoint | ❌ | ❌ | From a script, with `PDF.ConvertToText` |
| PDF to Text | ❌ | ❌ | From a script, with `PDF.ConvertToText`. An encrypted PDF is not read |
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
| JavaScript | ❌ | Recommended by TestComplete |
| Python | ❌ | Recommended by TestComplete |
| VBScript | ❌ | |
| JScript | ❌ | Legacy |
| C#Script | ❌ | Legacy |
| C++Script | ❌ | Legacy |

<!-- table: Script objects -->
| Object | | Notes |
|---|---|---|
| aqConvert | ✅ | |
| aqDateTime | ✅ | |
| aqString | ✅ | |
| aqFile | 🟡 | Without binary files |
| aqFileSystem | 🟡 | Without network drives |
| aqObject | 🟡 | Without the lists of members of an object |
| aqEnvironment | 🟡 | Environment variables and version of Windows. Without what changes the computer: time, language, restarting |
| aqUtils | 🟡 | `Beep`, `Delay`, `IsValidIdent` and `SysErrorMessage` |
| aqHttp | 🟡 | `CreateRequest`, `CreateGetRequest` and `CreatePostRequest` |
| aqHttpStatusCode | ❌ | |
| aqPerformance ◦ | 🟡 | `Start`, `Value` and `Check` |
| aqTestCase ◦ | ✅ | |
| Sys | 🟡 | Processes, searching for a process, keys and OLE objects. Without data of the computer |
| Log | 🟡 | Messages, events, warnings, errors, checkpoints, folders and pictures. Without files or links |
| Aliases | ✅ | |
| NameMapping | ✅ | |
| Project | 🟡 | Path, name and variables, that can be added and removed |
| ProjectSuite | ❌ | |
| Runner | 🟡 | Only `Stop` |
| Options | 🟡 | Only the timeout, to read it or change it during the test |
| ADO | 🟡 | Connection, command, query and recordset |
| DDT | 🟡 | Excel and CSV. Without `ADODriver` |
| Files | 🟡 | Comparing with a stored one, and any two of them |
| Regions | 🟡 | Only `CreateRegionInfo` |
| BuiltIn | 🟡 | What is used most. TestComplete calls it obsolete |
| HISUtils | 🟡 | `StopWatch` and `RegExpr` |
| JavaClasses | 🟡 | Only reading the text of a PDF with PDFBox |
| WshShell | 🟡 | Only `SpecialFolders` |
| XML | ❌ | |
| OCR | ❌ | |
| Objects | ❌ | |
| Indicator | ❌ | |
| UserForms | ❌ | |
| Utils | ❌ | |
| Win32API | ❌ | |
| DLL | ❌ | |
| dotNET | ❌ | |
| WMI | ❌ | |
| BDE | ❌ | |
| DbgServices | ❌ | |
| DebugAgent | ❌ | |
| Jira | ❌ | |
| slPacker | ❌ | |
| AQtimeIntegration | ❌ | |
| ManualTestBuilder | ❌ | |

The exact list of what there is of the `aq…` objects is in `runner/src/aq.rs`, and `runner check` says what a script uses and is missing.

## Creating, running and seeing results

These features are grouped by subject, as the documentation of TestComplete does not have a single list of them.

<!-- table: Everyday work ◦ -->
| Feature | | Notes |
|---|---|---|
| Recording a test | 🟡 | Clicking, typing, choosing, dragging, menus, dialogs of Windows and checkpoints. Partly tested |
| Recording scripts | ❌ | Keyword tests are recorded |
| Object Browser and Object Spy | ✅ | The inspector: tree, properties, methods, picture, pointing and highlighting |
| Debugging | ✅ | Breakpoints, step by step, call stack, changing values, evaluating and watching, in tests and in scripts |
| Running from a step | ✅ | To the end, or only some steps. Not inside a loop |
| Script editor | 🟡 | Colours, errors, routines, who uses them and folding. Without code completion |
| Find and replace in the whole suite | ✅ | Shows each change before making it |
| Variables and parameters of a test | ✅ | |
| Project variables | ✅ | Also `Password` |
| Suite variables | ❌ | |
| Data from Excel and CSV | 🟡 | Only from a script |
| Generating test data | ❌ | |
| Playback settings of the project | 🟡 | The seven that change most. "On object recognition error" is not told apart, nor is the test run again with "Stop and rerun current item" |
| Real mouse and keyboard | ✅ | `--input physical`. By default they are sent to the application, and the computer is free |
| Running again the tests that fail | ✅ | `--retry`, and it says which ones are unstable |
| Time limit of a test | 🟡 | One for all of them, with `--max-test`, and another one for the whole run, with `--max-run` |
| Tags | ❌ | |
| Running tests in parallel | ❌ | One run at a time in each computer |
| Distributing tests among computers | ❌ | |
| Self-healing | ❌ | A control that is not in the map is looked for by its Delphi name, and nothing else |
| Log with details and pictures | ✅ | Kept in the `Log` folder in the format of TestComplete, and those of TestComplete are read |
| Accepting the new value from a failure | 🟡 | Properties and tables. Not pictures or files |

<!-- table: Exporting results -->
| Format | | Notes |
|---|---|---|
| JUnit | ✅ | |
| HTML | ✅ | A report of its own, and the `.htmlx` that the Jenkins plugin reads |
| tcLogX | ✅ | |
| MHT | ❌ | |
| XML | ❌ | |
| PDF | ❌ | |

## Command line

The runner has its own options (`runner --help`) and also accepts those of TestComplete and TestExecute, which are the ones compared here.

<!-- table: Command line -->
| Argument | | Notes |
|---|---|---|
| file_name | ✅ | `.pjs` and `.mds` |
| /run | ✅ | |
| /project | ✅ | |
| /projectitem | ❌ | |
| /test | 🟡 | Those of the plan. Neither loose tests nor `@tags` |
| /unit | ❌ | |
| /routine | ❌ | |
| /tags | ❌ | |
| /SelfHealing | ❌ | |
| /PSVar | ❌ | |
| /PrjVar | ❌ | |
| /ExportLog | 🟡 | `.tclogx` and `.htmlx`. Without `.mht` |
| /ExportLogToXMLAlso | ❌ | |
| /SkipVisualizerData | ❌ | `--pictures` says which pictures are taken |
| /ExportSummary | ❌ | `junit.xml` is always made, unless something else is asked for |
| /ExportDetailedSummary | ❌ | |
| /ErrorLog | ✅ | |
| /NoSummary | ❌ | |
| /ShareResults | ❌ | |
| /SharedResultsName | ❌ | |
| /SharedResultsExpireIn | ❌ | |
| /exit | ✅ | |
| /SilentMode | 🟡 | Accepted; it is not needed |
| /ForceConversion | 🟡 | Accepted; it converts nothing |
| /Timeout | ✅ | Seconds for the whole run. Also with `--max-run` |
| /ns | 🟡 | Accepted; it is not needed |
| /agpatcheroff | ❌ | |
| /UsageStatistics | ❌ | |
| /install | ❌ | |
| /uninstall | ❌ | |
| /EnableModule | ❌ | |
| /RestServerPort | ❌ | |
| /ForkLimitUnlimited | ❌ | |
| /ForkLimitBrowser | ❌ | |
| /ZephyrVersion | ❌ | |
| /ZephyrCycle | ❌ | |
| /DisableExternalReporting | ❌ | |
| /AccessKey | 🟡 | Accepted; OpenGUITest needs no licence |

An argument with a ❌ is not ignored: the run does not begin, and says which one it is.

## Integrations

<!-- table: Integrations -->
| With | | Notes |
|---|---|---|
| Jenkins | 🟡 | Through `junit.xml`, or with the files of the TestExecute plugin. The plugin does not find this program by itself. Not tested in a real Jenkins |
| Other continuous integration systems | 🟡 | Those that read JUnit and exit codes. Not tested |
| Bamboo | 🟡 | The same. Not tested |
| Azure DevOps and Team Foundation Server | 🟡 | Without an adapter of its own: the same. Not tested |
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
| PDF to Text | 🟡 | Only from a script |
| Optical Character Recognition | ❌ | |
| Visual Object Detection | ❌ | |
| Self-Healing Tests | ❌ | |
| Data Generator AI | ❌ | |
| Headless Web Browser support | ❌ | |
| Web Audits checkpoint | ❌ | |

## Other features of OpenGUITest

These features are not part of the comparison. TestComplete may have similar ones.

- **Checking a suite without running it:** `runner check`, and the list of problems of the editor.
- **Leaving the computer alone:** redirecting printers and files, not opening documents and not reaching other computers.
- **Slow computers:** `--patience` multiplies the waits, and `--cpu` imitates a slow computer.
- **Following a run from outside**, with a local, read-only API.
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
