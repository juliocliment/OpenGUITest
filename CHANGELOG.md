# Changes

What is new for who uses OpenGUITest.

## 0.5.0

- **The suites of older versions of TestComplete are converted, without TestComplete**: those of 11 and earlier, that could not be opened, and those of 12 and 14, that are brought up to date. Studio offers it when one of the first is opened, **Convert a copy**, and so does `OpenGUITestRunner convert <suite> <folder>`. The original does not change. It converts the projects, the plans, the keyword tests, the name mapping, the programs, the events, the variables and the stores, also when some of the files are missing, and says what it could not convert and what is not there.
- A variable of the type `Table` that says it has more rows than what its file could have, or that has a row out of them, is an error when it is used, and `check` says it: a loop went through fewer rows, and the test was right.
- A suite of TestComplete 12 was read without its projects, and a list with the whole path of a file, as those in another disk, did not find it.
- **Reading the text of the screen, `OCR.Recognize`**, in the scripts: what is only drawn is read, checked, clicked by its text and typed next to it. Windows reads it, in this computer: nothing is sent anywhere, as TestComplete does, and the words may not be the same. Its steps too, **OCR Action** and **OCR Checkpoint**: they run, and Studio and the agents create and change them. Tables too: `AsTable` and `DetectTable` give the texts in rows and columns.
- **Controls that are kept with their properties, to compare them later: `Stores` > `Objects`.** `Objects.X.Check(control)` compares a control, with what it has inside, and says each property that is not as it was; `Save`, `Update`, `Compare` and the rest of `Objects` work in all the languages. In Studio, **Store Object…** keeps the control that is chosen in the inspector, with the
  properties that are ticked; its tree is seen and changed, and brought up to date with the application. The agents create, read and change them too.
- `wSelection` says the text that is marked in a text box.
- **A control that the name mapping tells by its type, `ClrFullClassName` or `ClrClassName`, is found**, in WinForms and WPF, with `WndCaption` and `Index`: it was taken as not there. `WPFControlOrdinalNo` and `WPFControlIndex` are its place among those of its type, as in TestComplete. When the map also tells it by something that is not known here, it is still not found, and the log says by what. The types of what contains a control narrow where it is looked for; those that cannot be seen, as the panels of WPF, are passed through, and a warning says when the control is then in several places, or is not where the map has it. The maps of WPF that begin with a window told by its title and `RootVisual.ClrClassName` work. `FindChild` finds by `ClrFullClassName` in WPF too, and the type of a form without a namespace is read.
- **The controls of WinForms are called as in TestComplete**: `Name` and `FullName` of one that is not in the map are `WinFormsObject("save")`, and not `UIAObject('Save')`. One without a name goes by its class and its caption, `WinFormsObject("UpDownEdit", "")`, and is looked for in the same way in the scripts. With several that are alike each one has its number, `WinFormsObject("Button", "Save", 1)`, and those that are not shown count; without a number it is the first one. `Find`, `FindChild`, `FindAll`, `FindAllChildren` and the others that end in `Ex` give those that are not shown too, in their place, as TestComplete does: what they find has to be asked whether it is `Visible`. A script that compared `Name` with the text of before has to be changed; `UIAObject('Save')` still finds it, and so do the maps.
- **A loop on data whose file is not there says which file and of which variable.** The variables with data that the older versions of TestComplete wrote are read: their loops failed with *the loop needs a variable that is a table*.
- **The rows that a variable of the type `Table` has inside are there when the test runs**, also in the files of the older versions: a loop on them did nothing, and the test was right. Studio shows them, and does not change them. What a script changes in one of a test is not there the next time that the test runs. A value of a type that is not known, as a date, is taken as it is written, with a warning.
- **A cell that is not written in a variable of the type `Table` is an empty text**, as in TestComplete, and not a value with nothing. `KeywordTests.X.Variables.GetVariableDefaultValue` gives the table as it is in the file, also that of the variables of the project and of the suite when a script has changed theirs. The log says the values that TestComplete does not read, and `check` warns of `Next` and `Value`, that a `Table` does not have there.
- **A variable with the rows of a file or of a database begins at its first row each time that its test runs**: without `Reset`, the second time it was at the end, and a `while` did nothing.
- **`Child` and `ChildCount` of a control of WinForms count those that are not shown, and not what has no window**, as the title bar, the cells or the items of a list, as in TestComplete: in a form, `Child(0)` was its title bar, and the number of the others changes.
- `Objects.X.Check`: a control that is kept with its number, `WinFormsObject("Panel", "", 1)`, is not taken for the one with another number when it is hidden or has gone. It is said that it is not there. Those that are not shown are kept and compared as the others: a file that was made without them says now that `ChildCount` is another one, and is brought up to date with `Update`.
- **`Maximize`, `Minimize` and `Restore` of the windows of WinForms and WPF**, that were not there; and `Position` is written in the log.
- **A control by its name alone**: `Process.MainForm` and `Form.save`, the form or the control with that name directly inside, as in TestComplete, in WinForms and WPF. What the object has goes first. It is waited for as the other objects: a name that is wrong fails after what the project says that an object is waited for (*Auto-wait timeout*, usually 10 seconds), and not at once. Inside of a loop, in each turn. It is not a property: `CheckProperty` and `WaitProperty` with it fail.
- **Asking whether an object exists waits for it**, as in TestComplete: it was false at once, also when the window came a moment later, and the test went the other way. `Aliases.App.Form.Exists` of something that is not there, in a script, in an `If`, in a `While` or in a checkpoint, takes now what the project says (*Auto-wait timeout*), and an `If Object`, up to twice that, also with *does not exist*. Tests that ask for what is usually not there take longer. To ask without waiting, `WaitAliasChild("Form", 0).Exists`.
- **A step that checks that something is not visible, when it is not there, fails**, as in TestComplete: *Unable to verify a value with the property checkpoint, because the target object does not exist.* Tests that check `VisibleOnScreen` or `Visible` equal to `False` on a window or a control that has already been closed were right, and now they are not. Of what is not there, only `Exists` can be checked: put `Exists` equal to `False`. In the condition of an `If` or of a `While`, any other property of it is an error in the log, and is not equal to `True` nor to `False`.
- **With its program closed, an alias is waited for in any use**, as it may be opened again: `Click` or `Enabled` failed at once.
- With `--input physical`, choosing an item of a combo box of AWT failed most of the times, *the open list is covered*: the mouse got to the list before the program had attended the click that opened it.
- **`WaitProperty` of an object that is not there waits for it, and then its own time**; if it does not come, it is an error, and it was false without saying anything.
- **Every way of asking for an object waits for it**: `Form.WinFormsObject("late")`, `WPFObject`, `UIAObject` and `VCLObject` inside of a window gave up at once. So does a name that an object does not have, in any kind of program.
- **What `Wait…` and `FindChild` have not found does not answer as if it were there**: its `Name` was a text, without an error, and the test was right. And it does not come back by itself: it has to be asked for again.
- **A process that a script keeps is that one**: after closing it, what was done to it went to another one of the same name. An alias does go to the new one. Nor is it another program to which Windows gives later the number of the one that has ended.
- **An action that an object does not have, as `ClickM`, was written in the log as done**, before the error.
- **The panels of WPF**, `WPFObject("StackPanel", "", 1)`, and the window by its name, `WPFObject("HwndSource: MainForm")`; the controls without a name are written with their number, `WPFObject("TabItem", "Lines", 1)`.
- `FindChild("Name", "*save*")` also finds a control by how TestComplete calls it, `WinFormsObject("save")`.
- **A window that is asked to close and stays**, because it asks something, is a message, *is still open*, and not *was closed*: `Close` waits for it for 2 seconds, or what its parameter says. `Close` of a process waits for 60 seconds, as in TestComplete, and it was 5; if it stays, the log says so. `TestedApps.X.Close` asks all its copies at once, and that is the time for all of them.
- A form that another one has opened is of the process in `FullName` and in the log, `Process("X").WinFormsObject("Order")`, and not of the one that opened it.
- **The log of TestComplete says what it does** when an object is not there, by its own name; when a window is in the way; and, the last, when the run stops at the first error because the project says so. In the report and in the console nothing is counted twice, and the names are whole.
- `Sys.CPU` ends with the speed of the processor, as in TestComplete.
- A keyword test with a `For` loop that has no variable was not read, and none of it ran.
- In Python, the objects have `__getprop__`, `__setprop__` and `__callmethod__`, as in TestComplete.
- **Studio opens at once a project with many entries that choose their tests by tags**: with 1,265 of them it was more than a minute with the processor busy, and now it is a second. The plan and the box where the tags are typed are faster too.
- **Studio in a small window, or with the screen at 150 %**: the values and the projects give way to the steps, get narrower and fold by themselves, and come back when there is room. The button of the settings is always in the bar.
- **Long names in Studio** end in "…" before the buttons of the tree, and are whole with the mouse on them; the same for the application that is in use, in the bar, that is only an icon when it does not fit. The columns of the plan of a project, and of the projects of a suite, are as wide as what they have, until they are moved.
- Studio said "1 run" and "1 steps": with one, it is said as it should.
- **A table that was made and never filled is seen with nothing**, and its file is not touched: it was an error. A step that compares with it fails, and says why.
- **`check` said that thirteen functions of DelphiScript did not exist**, as `Round`, `DateToStr`, `IntToHex` or `CreateVariantArray`, though the runner has them, and was very slow with many scenarios, as the list of problems of Studio: 3 seconds instead of 13 in a project with 183 features.
- **Controls that are found by their picture: the image repository**, with the step **Image Based Action** and `ImageRepository.Set.Image.Click()` in the scripts. The windows of the application are looked at even when something is over them. In Studio the pictures are taken too: a target is dragged to a control of the open application, or a `.png` is added, and the part that is looked for is chosen over it; a control may have several. Their name, that changes in the steps too, and their tolerance are changed there.
  - **They are found at any scale of the screen**: a picture taken at 150 % works in a computer at 100 %, and TestComplete does not find it. The log says when it happens, and `--same-scale` turns it off.
- **Programs of Java with SWT**, as those that come from Eclipse, from the inside: running tests, inspecting and recording, with `SWTObject` and `WaitSWTObject`, the menus and the methods of Java, also when it has windows of Swing too. Until now they were only seen through UI Automation.
- **The numbers of DelphiScript are those of TestComplete**: whole numbers go round in 32 bits also in products, in subtractions and with `shl` and `shr`, a division is a decimal also when it is exact, and what is between numbers that are written in the script is done with decimals.
- **The functions of the scripts answer as TestComplete to odd arguments**, checked with 3,800 calls. What may change in a test:
  - **`StrToFloat('12.5')`, and the others that turn a text into a number, read the point as Windows has it**: in Spanish it is of the thousands, and gives 125; until now, 12.5.
  - A place that is negative or out of the text is an error in `aqString`, as in `SubString` or `GetListItem`, and so is `IntToStr` of what is not a number, `StrToInt` of an empty text, `CurrencyToStr(0)` and `aqString.Format('%s', 5)`.
  - `IncMonth` added the time twice, and the dates before 1899-12-30 had another time.
  - A small number is written as there: `0,0000001`, and `4,65307291666667E-02`.
- **Values of different kinds are compared as in TestComplete**, from 4,000 comparisons and operations: some checks were right and should not have been. What may change in a test:
  - **`CheckProperty`, `CompareProperty` and their steps** turn the value into the kind of the expected one: a true is not equal to 5 nor to the text `True`, and `12.5` in a text is not 12,5 with Windows in Spanish. Nothing contains an empty text, nor begins with it, and with an expected value that is not a text neither "contains" nor "does not contain" is met.
  - **In JavaScript, JScript, VBScript and Python, `null`, `undefined`, `Empty` and `None` are compared as there**: a null is equal to another one and different from the rest, and `CheckProperty(…, cmpEqual, undefined)` is right with 0 and with an empty text. A null given to `aqString` is an error, and so is `aqConvert.StrToFloat` of a true or of nothing.
  - **A call without some of what it needs is an error**, as `aqObject.CompareProperty(0, cmpEqual)`, `aqObject.CheckProperty(control, "Enabled", cmpEqual)` or `aqString.Compare("a", "b")`: what was missing was empty, and a check could be right.
  - **In JavaScript, a date of `aqDateTime` is an object**: `if (date)` is met, and was not, and `date + 1` is a text. JScript stays as it was.
  - **In Python, the dates before 1899-12-30** had another time, and `aqConvert.VarToStr(True)` is `True`, as in VBScript.
  - **An empty field of a database**, a null, is not equal to an empty text when it is checked, and in DelphiScript it is less than anything. An `if`, a `while` or an `until` of DelphiScript with a null is an error, as there: it went on as if it was false, and `if not` went in.
  - **The steps If and While** do not stop the test when a text that is not a number is compared with one: the condition is not met. A true is not equal to 5, nothing is not equal to 0, and `33,06` is not equal to 33.
  - **In the steps If and While, an empty field of a database**, a null, is only different from the rest: it was equal to an empty text.
  - **DelphiScript:** a text that is not a number is an error with a number, as `'abc' = 5` or `'' = 0`, and was false; so is `'Total: ' + 5`, that gave `Total: 5`, and needs `IntToStr` or `VarToStr`; a true is greater than a false, and `'12' and 5` goes bit by bit.
  - A decimal kept in a file with `Storages`, as 1.234, came back as 1234.
  - A regular expression of `HISUtils.RegExpr` that takes too long is an error: it was as if it was not there.
  - **`aqString.StrMatches` has the regular expressions of TestComplete**, `\c` for a letter or `\z` for a number. One that is not right, as `(`, is an error in the log and the script goes on, also with `cmpMatches`. `{2}` and `\s` are not there what they are in the rest.
- **In Python, an object in a condition is an error**, `if Sys.WaitProcess("X"):`, as in TestComplete: it was true, also for a program that was not open. `Exists` is what has to be asked.
- A step that is changed for another one, or for another operation, in a project that is not of DelphiScript says the language of its project: it said DelphiScript.
- `BuiltIn.VarToStr(true)` is `True` in all the languages.
- A step with code in JScript that calls a routine of VBScript, or a routine of DelphiScript that answers an event meanwhile, kept the rules of the step: each routine has those of its language.
- The log says whose menu was clicked in WinForms and WPF, `Aliases.App.Main.StripMainMenu`: it said the text of some label. What was clicked was right.
- A step that needs the picture of a window that is still opening, given by its name and not by an alias, finds it as soon as it is there: it waited until the time was over and failed.
- `Position(x, y, width, height)` moves the windows of .NET too, and not only those of Delphi.
- **Scripts of C#Script and C++Script**, the two languages of TestComplete that were missing. Both are JScript with another name.
- **JScript has what it has in TestComplete**: `JSON`, `"abc"[0]`, `Date.now`, and the kind of an error in its text, `TypeError: …`. Until now a script with `JSON` failed.
- **All that a control of WinForms or WPF has, from inside**: any of its properties and methods, by its own name, as in TestComplete, `Grid.Columns.Count` or `Save.BackColor.Name`, also in the inspector. With .NET Framework 4 and the modern .NET, of 32 and 64 bits.
- **Faster with .NET and any other program that is seen through UI Automation**: a window was read whole for each control that was used in it, and each step waited twice for the program. A real project went from 181 seconds to 66.
- **With the real mouse, `--input physical`:**
  - An item can be chosen in the lists of the programs of 64 bits, as those of WinForms: the step failed, and the list was left open over the next ones.
  - The lists and the menus that unfold are waited for, in WPF and in Swing: the click could arrive before they were there.
  - An entry of a menu or of a list that is unfolded took three seconds more.
- **The log of TestComplete says which time it is of what is repeated**, `Group < Iteration 2 >`, and a test that has others inside is there once, with its messages in `Script Test Log […]`, as in TestComplete.
- **An action for GitHub**, `uses: juliocliment/OpenGUITest@main`: it downloads OpenGUITest, runs a suite and writes the tests that failed in the summary of the job. The guide also says how to do it in GitLab, Azure Pipelines and Bamboo.
- **Self-healing, `--heal` or `/SelfHealing:On`**: a control that is not as the name mapping says, because the application has changed, is replaced for the rest of the run with the one next to it that is most like it, by its texts or by the picture that the map keeps, and a warning says which one. In doubt, none is used. From that warning, Studio takes the change to the name mapping. It is off by default, also in the settings of Studio.
- A program of `TestedApps` that has to be opened as another user (`RunAs`) is an error: it was opened as the user of the tests, without a word. With `Debug` or `Profile` it is opened, with a warning, and `check` says all three.
- **A keyword test with a kind of step that is not known runs the other ones**: until now none of it ran. The unknown step is an error in the log when the test gets to it, what it contains is not run, and a step that uses its last result fails. `check` still says it before.
- **`--retry` works with a project that opens and closes its own application**: the test that opens it goes before the one that is repeated, and the one that closes it, after. Until now it did not find the application and was said to fail again. A test that could not be repeated is no longer said to be unstable.
- **`OpenGUITestRunner check` says which steps of the scenarios have no function, or several**, with their line, as Studio does.
- **Orders of TestComplete with `/EnableModule`, `/agpatcheroff`, `/ForkLimitUnlimited`, `/ForkLimitBrowser` or `/RestServerPort` run**: they do nothing here, and a warning says why. `/install` and `/uninstall` say why they cannot be done.
- **Recording in a script**: with one open, the red button records a new routine, `Test1`, at its end, in the language of the project. Until now only the steps of a keyword test could be recorded.
- **For the agents of AI**: `read_table` also reads the rows of a database that are kept in the project, and `failures` says after which test the others did not run.
- **Code completion knows what a call gives**: after `Sys.Process("App").Window("TMain").`, `ADO.CreateADOQuery().` or a variable that keeps it, what that object has is offered, in all the languages. Also the constants, functions and structures of `Win32API`.
- **Searching and replacing in the whole suite looks at the scenarios too**, and so do the agents. The name of a scenario that the plan runs is not replaced: its entry would run nothing.
- **Made-up data for a loop**: **Make them up…**, in the data of a variable, creates a CSV file with names, dates, numbers, emails or codes, between the limits of each column. The same seed gives the same rows.
- **`JavaClasses`**: the scripts can use any class of Java that the project has in its page `Java Bridge`, with its `.jar` files. It needs Java 8 or later; which one is said with `java` in `runner.ini`, with `--java` or in the options of Studio. With it, PDFBox is the real one; without it, the text of a PDF is still read.
- **`Win32API` and `DLL` call routines of the script**: `Win32API.EnumWindows('Unit1.EachWindow', 0)` and, for any library, `DLL.Callback`. TestComplete does not have it.
- **`DLL`** takes and gives texts of OLE, variants, currency and values by reference (`vt_bstr`, `vt_variant`, `vt_cy`, `vt_byref`), `DefineType` gives the number of the type, and `DefineEnvironment`, an object with its own libraries. Without a parameter it is now the one of 32 bits, as in TestComplete.
- What a method of `dotNET` or a library gives by reference comes back to the variable also in VBScript.
- **`Runner.CallObjectMethodAsync` and `SetObjectPropertyAsync` do not wait any more**: the script goes on, closes the window that a method has opened, and `WaitForCompletion` and `ReturnValue` give the result.
- **The messages of a script of VBScript say their line and who called whom**, as in the other languages.
- Pictures are compared and looked for with a mask, and are read and saved in BMP, JPEG, TIFF, GIF and ICO too. `SaveToFile` always wrote PNG, whatever the ending of the file.
- `Lookup`, `FindFirst` and `FindNext` in the data of `ADO`, and `CreateVariantArray2` and `CreateVariantArray3`.
- **Some things that TestComplete does not accept went well here**: more parameters than a method has, a text saved as binary, `Log.SaveResultsAs` in a folder that does not exist and, in Python, an object that is not there in a condition. "Excel - Write Value" writes -1 for True, and the sum of two whole numbers of DelphiScript goes round in 32 bits.
- **A menu of WinForms that opens a dialog no longer leaves the test without finding anything**: it happened when the menu took long to unfold, or had another window over it.
- **When UI Automation does not answer, the log says it**, instead of only that the control does not exist.
- **An action that a modal window prevents is not in the log as done**: there is only its error, as in TestComplete. The menus of Java do not go through that window any more.
- `wItem(row, column)` gives that column in the tables of Java too, and in a list without columns any other than the first one is an error: until now the column was ignored.
- **With the session locked, WinForms goes as fast as without it**: each text took 4 seconds and each menu 5. In WPF, a button is waited for until it has been pressed.
- When recording, a program that is slow to answer is waited for, and a menu item that could not be recorded is said.
- **The step Process Action, and the scripts, reach more of a process**: `VMSize`, `SessionId`, `System`, `IsOpen`, `Parent`, `MappedName`, `FindId` and `SaveDumpToLog` are new, and the step also takes `FindAll`, `WaitChild`, `WaitWindow` and the others that only the scripts could use.
- The event `OnValidate`, and the method `Validate` of any object, that makes it happen.
- **The step If Object has its six conditions**: *does not exist* and *is disabled* were missing. Of an object that is not there only whether it exists can be asked: *is visible*, *is not visible*, *is enabled* and *is disabled* end the test with an error, as in TestComplete, and until now they were taken as true or false.
- The roastery of the example opens in a Windows without the libraries of Visual C++: it said that there was no Java, although there was.

## 0.4.1 - 2026-12-31

- **The notice of a later version, at the bottom of Studio, opens the window that updates it**, instead of its page in the browser.

## 0.4.0 - 2026-12-31

- **The runner is now `OpenGUITestRunner.exe`**, instead of `runner.exe`: whoever calls it from a script or from Jenkins has to change its name. Its settings go on in `conf\runner.ini`. The old one is taken away when Studio of the new version is opened.
- **The projects that are in folders of their suite are seen**: until now, neither the runner nor Studio found them, and a suite with all of them in folders had nothing to run.
- **Several differences with TestComplete, found by running the same suites of other people in both:**
  - A program that is open already is not opened again, unless the test says so, and `Close` and `Terminate` end all its copies.
  - A group or a test that is repeated repeats what it has inside too. Until now, a group ran only once.
  - With a modal window open, a bar of buttons of .NET, a menu or `Close` of the window below are an error, instead of being taken for done.
  - The step for a menu works with `MainMenu` and `StripMainMenu`, and not only with a popup menu.
  - A program of .NET that has just been opened is waited for, before saying that something of it does not exist.
  - A list that a click has unfolded is folded when something is chosen in it.
  - `wItem(row, column)` gives that column. It gave always the first one.
  - In the data of a CSV, a whole number of more than 32 bits, as that of a card, is a text: it was written with an exponent.
  - A working folder that does not exist does not prevent a program from being opened.
  - `Name` and `FullName` have the double quotes of TestComplete, and the log has its sentences for the bars of buttons, the lists with columns, the open dialog and the test cases.
- In Studio, a routine in the first line of a script of Python, VBScript or JavaScript is seen.
- **The log warns also when the lock screen is over everything**, although Windows does not say yet that the session is locked. Until now that warning was missing, and the tests of .NET went slowly without saying why.
- **In a list with columns**, `ClickItem` and `DblClickItem` take the column as their second value, and a double click opens the row. In those of WinForms the mouse is taken over the row for an instant, as they look at where it is.
- **`ClrClassName` and `ClrFullClassName`** of the controls of WinForms, also to look for them, `FindAllChildren("ClrClassName", "RadioButton")`, and in the inspector. Those of WPF only have the first one.
- In JavaScript and JScript, something can be looked for by several properties at once, `FindChild(["ClrClassName", "Enabled"], ["Button", true])`: until now nothing was found.
- **An installer**, besides the zip: for your user, without asking for an administrator, with its entry in the Start menu and in the installed apps of Windows. Uninstalling leaves the settings. `HKCU\Software\OpenGUITest` says where it is, its version, and when it was installed first and last. It asks before going back to an older version. Studio updates what was installed with the installer of the new version.
- **A run can be paused and aborted from its window**, with two buttons. It waits between two steps, and that time does not count for the limits of the test. Studio knows it: a run of its own stops as with its **Pause**, with the step and the values, and goes on from any of both; of another one, it says that it is paused. The log says that it was aborted by the user, and the tests that were left, that they did not run for it.
- **An agent of AI can use Studio**, with `OpenGUITestMcp.exe`, a bridge of the Model Context Protocol: it reads the suite that is open, runs its tests, finds out in which step they failed and why, goes through them step by step, looks at the controls of the application, and writes and changes tests, scripts, tables, plans and the rest. What it does is seen in Studio, that is opened if it was closed. It only reads unless it is allowed to run, to change or to save, in **Settings** → **Agents**. [How to set it up](https://juliocliment.github.io/OpenGUITest/docs/mcp/).
- **Studio has only one window.** Opening it again brings the one that is open to the front, with the suite, the test and the step that were going to be opened; what is not saved is asked about, as always. Each copy of the program, in its folder, has its own.
- **The local API of a run gives its whole log**, in `/log`, from any message on and only the errors if wanted, with the steps where they were. `/status` also says the folder of the results, the version, and the errors and warnings so far.
- **A menu of WinForms can open a window that has to be closed before going on**: until now, the test did not see that window, nor any other of the program.
- **Much faster with .NET and any other program that is seen through UI Automation**: finding its window took more than a second in each step, with many windows open. The tests of the example went from four minutes to less than one.
- In VBScript, a step with a call that has several values, `aqObject.SetPropertyValue(a, "b", 1)`, runs as in TestComplete, and gives what it returns.
- The value of a `JSpinner` keeps its kind of number: a program that expected an `Integer` failed with the one that a test had put.
- **The log says the same as TestComplete** of the check boxes, radio buttons and trees of Swing, of a tab that was already chosen, of `Activate`, of the column of a cell, and of the step that compares two values.
- **Two more things that TestComplete does in another way are said in the log**, as warnings: `ClickButton` in a button of Swing of a class of the program, that it does not find, and a routine that goes wrong inside of a Try, that there makes the test fail. In those buttons, the recording writes `Click`.
- **The pictures of an application that adapts itself to the scale of the screen are whole.** With the screen above 100 %, only their upper left part was in the log, the report, the inspector and the local API. The marks of the log are in their place, and the picture checkpoints compare its real pixels.
- The log of the runner says which test it is and how many there are: `(1/7) CoffeeShop · OpenShop`.
- **An example to begin with**, in `examples\CoffeeShop`: two small applications, of WinForms and of Java, and a suite with a bit of everything: scripts in JavaScript, VBScript, DelphiScript and Python, tests with parameters that call others, variables, loops, tables, files, data of a CSV, scenarios and events. Studio offers it at the beginning and in the window to open a suite. Its two applications have their icons, also in `TestedApps`.
- **Only the programs are at first sight in the folder**: what they need is in `libs`, and the licenses, these notes and the version are in `docs`. A new version over an old one takes away what was loose.
- **Messages say who called them**, as in TestComplete: the routines, with what they were given, and the step of the test. Those of the errors, and with `Log.CallStackSettings` the others. The log of TestComplete goes to the line of the script, and to none when it is not known, as in VBScript and JScript, instead of to the second one.
- **`Call Object Method` in Studio**: the object, its methods and their parameters are chosen from lists. `Process Action` also creates `SaveDumpToFile`, and the runner does that step.

## 0.3.0 - 2026-12-30

- **A new version can be extracted over the old one** without losing the settings. The zip only has an example of each file, `runner.example.ini` and `OpenGUITestStudio.example.ini`, with every setting explained; the real one is made with the first change.
- What is new in each version is in its page, in the zip and in Studio, in **Help** → **What is new**.
- **Logs can be deleted from Studio**, one of them or all but the last ones, with their menu in the tree or `Del`. They go to the Recycle Bin, and out of the list that TestComplete shows.
- **Running step by step, the panel says what is going to be done**, which values the step uses, which ones have just changed and what they were, and what the last step left in the log. It no longer blinks between two steps, and is higher.
- The language of a script is beside its name.
- **The panels below are given another height by dragging their edge:** the run, the search, the problems and the detail of a log.
- **In the tree, each project has an arrow that runs it**, and the logs of the suite, a bin to delete them.
- The links of an exported `.mht` go to its own parts: Edge and Chrome opened `localhost`. In a single file, clicking a picture enlarges it there.
- **A log can be exported from Studio**, with its menu in the tree, in **Export**: a web page in a single file, PDF, `.mht`, `.htmlx`, `.tclogx`, JUnit or text. Also those of TestComplete, and without Studio, with `runner export`.
- Adding a program to `TestedApps` from the inspector goes there, and the new one stands out for a moment.
- **The path of a program that is added is written with a variable of Windows**, such as `%LocalAppData%`, when there is one that fits. Below a fixed path that could have it, a link changes it.
- `SaveDumpToFile` tries again for a moment with a program that has just been opened.
- **Taking anything out of a project or of the suite asks in the same window**: tests, scripts, tables, files, pictures, programs, events, scenarios, entries of the plan, whole parts and projects. Before doing it, it looks for who uses it in the project and says where. When its file is deleted too, it also looks in the rest of the suite and in the suites and projects around, and asks again.
- **`TestedApps`, `Regions`, `Files`, `XML`, `DBTables`, `Events` and `Scenarios` are created from the window to add something**, empty and in the folder that is chosen, and opened to fill them.
- **Studio opens a little sooner**: the suite is read while its window is made. After updating from Studio, the new version does not have to wait for the antivirus of Windows the first time.
- **The window to add something opens at once**: what other projects have around is looked for apart, and its list fills by itself. With many projects it took seconds, and more with the name mapping.
- **Any part of a project can be taken out of it**, with its menu in the tree or `Del`: the name mapping, `TestedApps`, `KeywordTests`, `Script`, `Events`, `Stores` or one of its lists. Studio says before what uses it. Its files stay on the disk, or go to the Recycle Bin if no other project has them.
- The folder of a new name mapping is chosen.
- Adding a program to a project whose `TestedApps` had been taken out made a list with a name that TestComplete does not open.
- **The steps PDF Checkpoint and PDF to Text**, without the add-on that TestComplete needs or any server. Studio takes the text of a PDF, keeps it in `Files`, and there it is chosen what is not compared. `PDF.ConvertToText` gives each text in its own line, as TestComplete.
- **The step Compare Pictures**, and `Regions.Compare` and `Utils.Picture` in the scripts. The difference is seen in the log.
- **The files, pictures and XML documents of a project are seen one by one in the tree**, inside of `Stores`.
- **Browse…** in the steps that work with a file.
- **The longest times of the plan are changed in Studio**: those of an entry, a group or a project. The runner also follows that of a group.
- **The log can be exported as `.mht`**, a single file with its pictures.
- **Programs of Java with Swing and AWT**, from the inside, as those with JavaFX: running tests, inspecting and recording, with the names of TestComplete (`SwingObject`, `AWTObject`, `SwingMenu`).
- **`Log` in the scripts has nearly all that it has in TestComplete**: colours, letters and priority of a message (`CreateNewAttributes`), a picture or a folder for it, `CreateFolder`, `PushLogFolder`, how many errors there are (`ErrCount`, `FolderErrCount`…), `LockEvents`, `Path` and `SaveResultsAs`. They are seen in the report and in the log of TestComplete.
- In the log of TestComplete, the checkpoints of tables and of Excel have its priority, and changing a property is not said.
- The window of a variable with data shows the first rows of its file.
- Giving another name to a label changes it also in the steps that jump to it.
- Studio warns of what works here and not in TestComplete: giving values in a code snippet of Python or VBScript, and `ClickButton` with a state in a check box of WinForms.
- **The step Run Test with tags**, one of them or an expression, `@fast and not @web`. **An entry of the plan can choose its tests in the same way.**
- **Scenarios written in Gherkin**, as in TestComplete: the runner does their steps with the functions of the scripts, with their examples, tables, tags and hooks, and Studio writes them, says which steps have no function and adds the ones that are missing. `Features` has them for the scripts.
- **The summary counts the tests as TestComplete does**: each scenario or each example, each test chosen by a tag, and what `aqTestCase` begins and ends. One of `aqTestCase` inside of another one is an error, as there.
- `not @tag` takes also what has no tags, as TestComplete does.
- A text of `Files` could not be changed in Studio: it was taken for an XML.
- **The step Database Table Checkpoint**, and `DBTables` in the scripts: a table or a query of a database is compared with the rows that the project keeps. Studio reads them, says which columns tell one row from another, and accepts those of a run.
- **More objects for the scripts, as in TestComplete**: `Storages`, with files of INI, XML and binary, and the registry; `TestedApps`, that can be changed; the tables, sets of data and stored procedures of `ADO`; all of `Sys.OSInfo`; what `WMI` writes in the log and `CreateProcess`; `Log.CustomMessage`, and `aqObject.SaveObjectSnapshotToFile`.
- **`Win32API` and `DLL`**: the scripts can call the functions of Windows and those of any library, of 32 or of 64 bits, with their structures. A library that fails does not end the run: it is in a program of its own.
- **`dotNET`**: the scripts can use the types of .NET Framework and those of the libraries that the project adds in `CLR Bridge`.
- `RegExpr` understands expressions that point back to what they have found, as `(\w)\1`. `slPacker` makes `.zip` files, `SaveDumpToFile` saves the memory of a process, and pictures and `Log` have `CreatePictureConfiguration`.
- Whole numbers of 64 bits that an object of Windows gives are no longer lost, and big ones of 32 are no longer negative.
- `Regions` can be changed from a script, and says where a picture is inside of another one. `Sys` and any object have `FindAll`, `FindEx` and `WaitChild`, and `Sys.Desktop` knows the windows that there are. Its mouse and its keys are the real ones, also in a run that does not use them.
- `ChildCount` and `Child(i)` work with all the programs, and not only with those of Java.
- **A picture, a file, a workbook, an XML document or a PDF that is not like the stored one can be accepted** from the log or from its step, as the values and the tables.
- **Scripts can ask for the plan and for the computer**: `Project.TestItems`, `ProjectSuite.TestItems` and `WMI`. `Runner.Halt` ends the run with an error.
- **The comparisons 8 and 9 of a property are now "starts with" and its opposite, as in TestComplete**; they were taken for patterns. The other ones are here too: `cmpEndsWith`, `cmpMatches`, that is 12, `cmpIn` and their opposites, and the log says all of them as TestComplete does.
- In the scripts of Python, the properties of the objects of TestComplete, as `Log.ErrCount` or `Sys.CPU`, were taken for methods.
- `aqString.Format` has all the formats of TestComplete, and **writes decimals after a point, as it does**; `DateTimeToFormatStr` has all its letters, and money goes with its sign.
- DelphiScript has some 45 more functions of Delphi, such as `Format`, `FormatDateTime`, `FormatFloat`, `Abs`, `Trunc` or `ExtractFileName`, and numbers such as `1e20`. `UpperCase` and `LowerCase` leave `ñ` and accents as they are, as in TestComplete; `AnsiUpperCase` does not.
- **DelphiScript is closer to that of TestComplete:** an element of an array and a letter of a text can be changed, there are `Insert` and `Delete`, `with` works with objects such as `aqString`, and the counter of a `for` ends one step after its limit and can be changed inside. `Now` and `Date` are numbers.
- `aqFile`, `aqFileSystem` and `aqDateTime` answer as those of TestComplete in what does not go right or is there already: `CreateFolder`, `Delete`, `CopyFolder`, names repeated, ANSI texts…
- The buttons of the dialogs that Windows draws (`TaskDialog`) are found again: since the 28th of December they were not. Their panel, that a test can click, is found too.
- **The log says which environment variable is not defined** when a program of `TestedApps` or the file of some data needs it, and what to do. Studio says it too, below the path of the program.
- **The log says when the session of Windows is locked**, with a warning in each test, and when it no longer is.
- `Sys.HighlightObject`, `Runner.CallObjectMethodAsync`, `Runner.SetObjectPropertyAsync`, `Log.CallStackSettings`, `BuiltIn.ParamCount` and `ParamStr`.
- `Files.CalculateHashValue`, `Files.LastError`, `GetVariableDescription` and `GetVariableCategory`. `Compare Files` accepts the `HashValue` of TestComplete.
- **Two copies of the same program can be used**: `Sys.Process('App', 2)` is the one that was opened later, and what `TestedApps.App.Run` gives is the one that it has just opened.
- The steps of the log follow their priority, their picture, their folder and their `Attrib`, that the step **Log Attributes** makes.
- **`Sys.Clipboard`**, with a text or a picture, all of `WshShell`, `Options.Run.Delay`, and `aqObject.GetProperties`, `GetMethods` and `GetFields`.
- `aqString.stLeading`, `stTrailing` and `stAll` are 1, 2 and 3, as in TestComplete, and not 0, 1 and 2.
- `Log.CreateFolder` makes the folder, and what comes next only goes in it after `Log.PushLogFolder`, as in TestComplete. `Log.AppendFolder` does both.
- An entry of a menu of Windows or of Delphi can be chosen by its position, `[0]|[2]`.
- **More of TestComplete in the runner:** `/ExportSummary` and `/NoSummary`, the steps **Push Indicator Text** and **Pop Indicator Text**, that Studio also creates, and the script objects `Indicator`, whose text is seen in the status window, `aqHttpStatusCode`, and what `Sys` says of the computer.
- Changing a value to code works in the projects of VBScript, JavaScript, JScript and Python: Studio read it as DelphiScript.
- **The controls of WinForms and WPF go to the name mapping with the names of TestComplete** (`WinFormsControlName`, `WPFControlName`), and it finds them there. Maps made before still work here.
- **The menus of WinForms and WPF are used as in TestComplete**, `StripMainMenu.Click('File|New')` in the form and `WPFMenu` in the menu, and they are recorded so. The box of WinForms is checked by its `wState`: there `ClickButton` takes no state.
- What is chosen in a menu is recorded in the language of the project.
- **The log in the format of TestComplete is closer to its own**: the groups of the plan are in its tree, a called test and a group of steps do not open a folder, closing a program is said, and `CompareProperty` and the errors of a code snippet are said with its sentences.
- **Many more things for the scripts**, compared one by one with TestComplete: binary files, the version and the certificate of a file, network drives, `Utils.Timers`, `Utils.Enumerator`, `Utils.CreateStubObject`, `DDT.ADODriver`, all of `HISUtils.RegExpr`, adding and removing in `Files`, and `XML.CreateXML`.
- `HISUtils.StopWatch.ToString` gives `00:00:00.156`, as in TestComplete, and stopping it keeps its time.
- Something can be added to a list of a project that was left empty with its two tags.
- **Code completion knows the open program**: of a control it offers its real properties and methods, once the inspector has seen it or when the list is asked for with `Ctrl+Space`. And it works in JavaScript, JScript, VBScript and Python too.
- Studio and `runner check` warn of what a script uses of TestComplete that is not here, also in the other languages.
- A test, a script or a table can be opened by itself: Studio opens its suite and shows it there.
- The XML documents of a project can be renamed, with the steps that use them, and a file of `Files` or a document can be changed for another one.
- A JScript or VBScript whose time was over while it was beginning gave an error of Windows, or never ended. Now it says that its time is over.
- **Studio updates itself**, when it is asked for: it downloads the new version, checks that it is the published one, changes its files and opens again with the same suite. The settings stay.
- **Studio says when there is a later version**, in a window with what is new in it, that can be told not to come again, and at the bottom on the right, with a link to its page. It asks GitHub when it is opened, once a day at most, and `updates=no` turns it off. **Help** → **Check for updates** asks at any time, and shows what is new. One of `develop` only looks for those of `develop`. The runner never asks.
- **The inspector shows all the programs that are open**, as the Object Browser of TestComplete, with **All the programs**. One is looked into when it is unfolded, and from there it goes to `TestedApps`, comes to the front or is ended. **Map what it has inside…** takes several controls to the name mapping at once, and the other button of the mouse has it all in each row.
- **What a stored file has is seen in Studio**: an XML by its nodes, that can be changed, added and removed, or as a text; Excel and CSV as tables; pictures and texts.
- `Problems` says which variables of the project the code uses and do not exist.
- When a run made from Studio ends, its log opens by itself.
- **Studio is several times faster without a graphics card**, as in some virtual machines.
- The logs and the reports say the version of the runner that made them.
- **Paths without their drive begin where they do in TestComplete**: in the scripts and the steps, in the folder of the project; in a variable with data, in that of its test; and in `TestedApps`, in that of its list or that of the project. Studio writes them so when the file is in the project, so a suite can be taken to another folder.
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
