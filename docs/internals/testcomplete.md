# What TestComplete does, measured

What its documentation does not say, or says in another way, and was seen in TestComplete 15.86 with suites made for it, since 27 December 2026. The runner does the same, unless something else is said.

## Steps

**What each one leaves as the last result**

| Step | Last result |
|---|---|
| Log Message, Delay, Pop Log Folder, Performance - Start and Group Check | Nothing |
| Append Log Folder | The number of the folder |
| Run Code Snippet | What the code gives |
| Comment, Group | What there was |

**When something goes wrong**

| Step | What it does |
|---|---|
| Load from File and Excel - Read Value, without the file, the sheet or the cell | An exception: the test ends, unless a `Try` catches it |
| Save to File, in a folder that does not exist | An error, and `False` |
| Compare Files, when they are different | A warning, and `False`. When one is missing, an error |
| Excel Checkpoint, XML Checkpoint | An error, and `False` |
| `Log.File` of a file that is not there | An exception |

- **Go to Label** goes to any place of the test, also into a condition that is not met or into a loop: what is left of those steps is done, once, and the test goes on after them. Leaving a `Try` in this way does **not** do its `Finally`. A label that does not exist is an exception.
- **Data-Driven Loop:** the rows are counted from 1. A column can also be used before the loop, and is that of the first row; after the loop there is no row, and it is an exception.
- **Catch** leaves the description, unless it says another thing. The error code of anything that goes wrong in a script is -2147418113, and other steps have others. "Full information" is `Exception(-2147418113)`, a new line and the description. `ExceptionMessage` is empty there.
  An object that does not exist is not an exception: it is an error in the log, the test goes on and the `Catch` is not done, also inside of a script. *Here the code is always -2147418113.*
- **Find Object** looks at all the levels below the object, and not only at the first one. The values have wildcards and their case does not count, but the `&` of a caption does. All the properties have to be met. When nothing is found, after the longest wait, it is an
  exception that ends the test, unless a `Try` catches it: *No child objects of "…" were found using the specified criteria.*, with each property and its value in the remarks.
- **Process Action** on a process that is not there is an error, and the test goes on. A property that a process does not have ends the test. `Priority` is the number of Windows (32, normal), `MemUsage` is in kB, `ProcessType` is `x86` or `x64`, and `FileVersionInfo` is an object whose text is the version.
- **Post Screenshot** leaves the path of the picture. When what it takes does not exist, it is an error and the test goes on.
- **Log Attributes** changes nothing by itself: it gives an object, as `Log.CreateNewAttributes`, that the steps of the log take in `Attrib`, as their last result or from a variable.
- **Compare Files:** when they are the same, it is a message and not a checkpoint. `HashValue` is not a number of bytes, but `h = h × 31 + byte`, in 32 bits with sign, over the bytes of the first file and then of the second one, also when they are the same. When it is the one of the step, or of `Files.Compare`, the files are taken as the same and nothing is written. That of `Files.X.Check` and of the File Checkpoint is a number of bytes: up to that many can be different, and those that one has more also count. *`Files.Compare` of two different files with the hash 0 is a difference, whatever its documentation says.*
- **Load from File** believes the encoding of the step: a file in UTF-8 that is read as ANSI comes out broken.
- **Save to File** puts its mark at the beginning in UTF-8 and in Unicode. As binary it only accepts what was read as binary.
- **Send Request:** in the status code, 0 is any from 200 to 206, -1 does not check it, and another number is only that one. Without a server, the test ends there with an exception.
- **Excel - Write Value** makes the file and the sheet when they are not there. A text that looks like a number is written as a text, and `True` as `-1`. The name of the sheet has to be there, and its case counts.
- **Performance - Group Check** is in the log as a counter of its own, `GroupCounter1`.

**`Run Test`** is of the type `16DC8186`, with what it runs in `TestName`, `FullName` and `Path`: `Main`, `Script\Helpers - Main` and `Script|Helpers` for a routine; `X`, `KeywordTests - X` and `KeywordTests|X` for a test; `@fast`, `Tags - @fast` and nothing for a tag; and `[Tag Expression]`, `Tags - [Tag Expression]` and nothing for an expression, that is in its parameter `Expression`. Those of a tag run in the order of the project: first the scripts or first the keyword tests, as they are in the `.mds`, and then as they are in their files, each one in a folder of the log with its name. A routine with a parameter without a default value does not run, and nothing says so. An empty expression runs everything, also what has no tags. When there is nothing with it, *There are no tests that match the "@x" tag expression.*, and with a wrong one, *The "@x and" expression is invalid: The stack is empty.*; both end the test. *Here, a test that is already running is not begun again by its own tags.*

## XML Checkpoint

Without any of its options, these are differences: a comment, an instruction, the declaration `<?xml …?>`, the order of the attributes, a `CDATA` instead of a text, and a space inside of a text. Only the spaces between the nodes are not, nor `<c/>` instead of `<c></c>`.

When the documents are not the same it does not fail at once: it looks at the file again until the longest wait is over.

## Variables with a CSV

The kind of a value depends on its column. When all its numbers are whole they are integers, and if not, all of them are decimals; what is not a number is a text. With Windows in Spanish, `0900` is 900, `5,5` is a decimal, `5.5` is 55, `1e3` is 1000 and `+3` is 3; `true` and
the dates are texts. Without a mark at its beginning, the file is read as ANSI. A whole number that does not fit in 32 bits is a text, and the others of its column go on being numbers; with `DDT.CSVDriver` the whole column is of decimals. *Here the numbers are always read as with Windows in Spanish.*

## Persistent variables

They are kept apart from the project: `Shop.mds.tcLS` for those of the project and `Shop.pjs.tcLS` for those of the suite, in `variables/datav4`, as `intvalue`, `boolvalue` (-1 and 0), `floatvalue` and `strvalue`, in hexadecimal UTF-16; an empty text is a space. All of them are written
when one changes, and nothing when none has changed. TestComplete writes them when it saves, when it begins another run and when it closes, also after an error or a stop, but not when its process is killed. Without the file, without the variable or with a file that is not XML, they begin
with their initial value, and nothing is said. *Here they are written when each project ends.*

## A test as a script

*Convert to Script* puts the routine at the end of a script, and leaves the test. Its variables and parameters are of the routine, its tables go to the project, and a step leaves its result in `LastResult` only when the next one uses it. It writes `Try`, `Catch`, `Finally` and the labels as
*Unable to convert the Try operation*, with what they have inside below, without protection; a loop that goes down never runs, because it always compares with `<=`; and a disabled `If` leaves a brace that closes nothing. *Here those loops and `Try` are written as they work, and what
cannot be written is an error when the routine runs.*

## Variables with Excel or a database

Measured with files of Jet. The numbers of Excel are always decimals (type 5), also the whole ones; dates are dates (7), booleans are booleans (11) and an empty cell is Null (1), that is seen as an empty text. Those of a database have the kind of their column, and money is
`Currency` (6). *Here, a decimal.* In a sheet, a column with numbers and texts is all of texts. Without names in the first row the columns are `F1`, `F2`…, and the first row is one more.

A file or a table that is not there is an exception when the loop begins: *Unable to connect to the data source.* TestComplete of 64 bits needs the provider of Office of 64 bits also for Excel; that of 32 bits reads `.xls` and `.mdb` with what Windows has. *Here Excel files are
read without any provider, and those of databases have to be of 64 bits.*

## Paths without their drive

Measured on 29 December 2026.

- **In the scripts and the steps**, from the folder of the project: it is the current folder of the process.
- **In a variable with the rows of a file**, from the folder of the file that has the variable: `..\Data\people.csv` for a keyword test. From the project it is not found.
- **In `TestedApps`**, from the folder of the list or, if the program is not there, from that of the project.

## Scripts

- `VarToStr(True)` and `aqConvert.VarToStr(True)` give `true`, but `True` in VBScript and Python; `BuiltIn.VarToStr(True)` is `True` in all of them, as a boolean in the log.
- A decimal is written with fifteen figures at most: `0,333333333333333`.
- `VarType`: 3 a whole number, 5 a decimal, 7 a date, 8 a text, 9 an object, 11 a boolean.

## Scripts of other languages

Measured on 28 December 2026 with a suite that has the same questions in JavaScript, JScript, VBScript, Python and DelphiScript. The runner does the same, unless something else is said.

**In all of them**

- A project has scripts of only one language, that of `config language` in its `.mds`: all its units are read as if they were of it, whatever the ending of their file. One of another language is a syntax error.
- Before running anything, TestComplete reads all the units of the suite. One with a syntax error, although nobody uses it, and nothing runs (code 3). *Here it is a warning, and the rest runs.*
- The code out of the routines runs once in the whole run of the project, before its first test, and the variables keep their value from one test to the next one.
- The routines and the variables of a unit of `USEUNIT` are used with its name or without it, and another value can be given to them. The names of a unit that is not in `USEUNIT` are not there; its own name is. In Python, only with `import`, that can be in any place.
- `Runner.CallMethod("Unit.Routine", …)` reaches any unit.
- An object that does not exist is not an exception: `Sys.Process("none")` writes an error, `Exists` is `False`, and each method or property of it writes another error, gives an empty object and goes on; a `try` does not catch it. In a condition it is false, and as a number, zero. The same in DelphiScript. More, in the next table.
- `Trim`, `UpperCase`, `CompareText`, `IntToHex`, `Chr`, `FileExists`, `DateToStr`… go without an object. `MkSet` gives a number with a bit for each value. `IntToStr(3.7)` is `4`. `VarToFloat("1.5")` is 15 with Windows in Spanish. How the texts are read, and the odd arguments, in **Odd arguments**, below.
- With more or fewer parameters than a method has, it is an error: *Wrong number of parameters or invalid property assignment*. *Here, in the objects of the scripts, as `aqString` or `Log`. With fewer, in those of `aqString`, `aqConvert`, `aqDateTime`, `aqFile`, `aqFileSystem` and `aqObject`, and in some of `aqUtils` and `aqEnvironment`: the table `NEEDED` of `formats/src/steps.rs` says how many, and which are measured; in the rest, what is not known to be needed is empty when it is missing.*
- `Aliases`, `NameMapping`, `KeywordTests`, `Files`, `Regions` and `XML` are only there when the project has that item. *Here, always.*
- The error of a script says its kind, unless it is of an object of TestComplete: `TypeError: Cannot read property 'y' of null`. *Here the words are those of the engine of Windows.*
- **C#Script (`.scs`, `{90813F19-086D-4670-83BC-DB51386DC224}`) and C++Script (`.scpp`, `{16EA48F7-F0F6-48A6-B1FA-743F420D4630}`) are JScript**: 25 tests with the same code left the same 298 messages in the three, also with `Log.Message` instead of `Log["Message"]`, that is how TestComplete writes it when it records.
- **JScript** is the engine of Windows in its version 5.8 (`SCRIPTPROP_INVOKEVERSIONING`): there are `JSON`, `"abc"[0]` and `Date.now`, but not `[].indexOf`, `Object.keys` nor `"".trim`. TestComplete reads the code first by itself, and does not take a comma at the end of a list, `[1, 2,]`.
- The constants of `OCR`, that are there also without its plug-in: `spNone` -10, `spNearestToCenter` -11, `spLeftMost` -12, `spRightMost` -13, `spTopMost` -14, `spBottomMost` -15, `spLargest` -16, `spSmallest` -17, `toLeft` -18, `toTop` -19, `toRight` -20 and `toBottom` -21. *Its results have not been measured: it sends the pictures to a server.*
- **Two copies of the same program:** `Sys.Process("x")` is the one that was opened before, with the index 1, and `Sys.Process("x", 2)` the other one. When the first one ends, the second one gets the index 1.
- **`WaitProperty` on what does not exist:** on an object that a `Wait…` gave, it is `False` at once; called directly, the object is waited for as always, and then it is `False`.

- **`Project.TestItems`:** `Current` is the test of the plan that runs, with its `Iteration` from 1; the groups that contain it have 1, and the others 0. `ElementToBeRun.Caption` is `Script\Unit - Routine` or `KeywordTests - Test`, `ParamType` of a number is 0, although its documentation says that it is always 3, and an index that does not exist is an exception. Without a parent, `VarType` of `Parent` is 9, an object that is nothing. *Here, 1.*
- **What is repeated, repeats what it has inside**, be it a group or a test: with 2 times, *Parent, KidA, KidB, Parent, KidA, KidB*. In the log each time is an element, `Parent < Iteration 1 >`, and a test with others inside has its own messages in `Script Test Log [Unit\Routine]` or `Keyword Test Log [Name]`. The same here, but for a group without tests, that is only in its log.
- **`TestedApps.App.Run(Count, IgnoreRunning)`** counts the copies of that same path that are open, and opens those that are missing: *There is (are) 1 running instance(s) of "…". New instances will not be launched.*, or *Only 1 new instance(s) will be launched.*, as a warning. It gives the process of the one that was open. Without `Count`, or with -1, it is the one of the list. With `IgnoreRunning` it opens all of them. The step `Run TestedApp` has the same two, and `RunAll` does it with each one. `Close` and `Terminate` end all the copies; without any, *Unable to close "…". The process not found.* is a warning, and they give `False` and `True`. A working folder that does not exist does not matter.
- **A file of a script with two marks of UTF-8** is only read in JavaScript: in DelphiScript its routines are not found, and in Python and VBScript it is a syntax error.
- **A modal window in the way** is an error also for `Close` of the window below, for its menu and for its bar of buttons. The log has only the error, and not the event of the action.
- **`Project.Variables.AddVariable`** leaves the variable in the project when it is closed: the next run says that it already exists. *Here it lasts as long as the run, on purpose: running a project does not change its files.* The description of a variable is in `Descr`, and its category in `Category`.
- **Comparisons**, in `CheckProperty`, `CompareProperty` and the Property Checkpoint: 0 and 1, equal or not; 2 greater, 3 less, 4 greater or equal, 5 less or equal; 6 and 7, contains or not; 8 and 9, starts with; 10 and 11, ends with; 12 and 13, matches a regular expression, that can be of a part of the text; 14 and 15, is in the expected text. When one is not met, the log says the opposite: *The property value "1" is less than or equal to "2".* for a "greater than"; and *The property checkpoint failed, because Name does not equal (case-sensitive) "x". See Details for additional information.* True and false are written in small letters, but for VBScript and Python. Two numbers with 6 or more are an error, and the value is not as expected.
  - **The value takes the kind of the expected one** first: with 33, `33,06` is 33; with a true, 5 and `12` are true; with a text, 5 is `5`, and goes before `12` by its letters; with a decimal, `12.5` is 125 with Windows in Spanish. A true is a number, -1, and less than a false; and as a text, `-1`, so it is not equal to `True` nor contains it. A text that cannot be of that kind is not equal nor less, without an error, and it is greater: `abc` is greater than 5 and than a true. Between two variables, `a := 'abc'; b := 5`, it is not greater there; *here it is.* What is not a number, `Sqrt(-1)`, meets nothing: it is not equal to 0, nor different, nor equal to itself. An expected `Unassigned` is not equal to anything, not even to itself.
  - With 6 or more only a text is looked for: with an expected value of another kind nothing is met, neither "contains" nor "does not contain". An empty text is not in any, nor at its beginning, and there the opposite is met. An empty regular expression is not in any text either, and an empty value is not "in" any.
- **The conditions of the steps If and While do not turn any of the two into the other**, from 1,300 of them. Two texts go by their letters; a text with a number, as the number it says, so `5.0` is 50 with Windows in Spanish; a true is 1 with a true, a false or a text, and -1 with a number: `true = 5` is false, and `true = '5'`, true. A text that is not a number is only different from one, without an error, and `Unassigned` is different from everything, also from 0, an empty text and a false, but not from another `Unassigned`. *What is measured is a value on the left and one written in the step on the right, in a project of DelphiScript; objects and dates go as before.* A null on the left is only different from a number, a text, an empty one, a true and a false: no other condition is met, without an error. *On the right it is supposed the same.*
- **`aqString.Format`** writes as `printf` of C: the flags `-+ #0`, the width, the precision and `*`, with `d i u o x X e E f g G c s`, in 32 bits. Decimals go after a point, whatever the computer has. `%s` with a number that has decimals, a true or a null is an error, and `%d` rounds.
- **`aqConvert.DateTimeToFormatStr`** takes the letters of `strftime` `a A b B c d H I j m M p S U w W x X y Y z Z %`, with the names in the language of the computer, and `#` takes the zeros away or, in `%#c` and `%#x`, writes the long date. With another letter, *Incorrect formatting string.*
- **`aqConvert.CurrencyToStr` and `CurrencyToFormatStr`** put the sign of the money: `1.234,50 €`. The last three values of the second one are -1, yes; 0, no; and -2, as the computer has it.
- **`aqFile` and `aqFileSystem`:** `aqFile.Exists` is also `True` for a folder. A text that is read as ANSI is read so, though it is of UTF-8. `Delete` of what is not there is `True`; `WriteToTextFile` in a folder that is not there, `False`. `CreateFolder` only makes the last one, and gives the number of the error of Windows: 0, 183 when it is there, 3 without the one that has to have it. `CopyFolder` to a folder that exists goes inside of it. What is called as something that is there gets the name `Copy of X`, `Copy (2) of X`. `GetRelativePath` begins with `.\` inside of the same folder.
- **`aqDateTime`:** `AddDays` rounds what it adds, a year before 100 is out of range, and `StrToDate('31/04/2030')` cannot be read.
- **Odd arguments**, from 3,800 calls:
  - **A text that has to be a number** is read by Windows, with the settings of the computer: in Spanish `12.5` is 125, `12,5` is 12.5, and `€ 1.234,50`, `1e3` and ` 7 ` are numbers. So do `StrToInt`, `StrToInt64`, `StrToFloat`, `VarToInt`, `VarToFloat`, `IntToStr` and `aqString.Format`. An empty one is an error. The first two and `VarToInt` take `$FF` and `0x1F` too, and `IntToStr` does not. `StrToIntDef` only takes digits or `$FF`: with `12,5`, `12.5` or ` 7 ` it gives the other value. *Here the point is of the thousands or of the decimals as the computer has it, and a comma is always of the decimals, as the numbers are written here. The data of tables and files are still read with a point as of the decimals, when there are not three digits after it; the errors say which text it was.*
  - **A number that is written** has fifteen figures, and an exponent when it would need more than fifteen decimals: `0,0000001`, and `4,65307291666667E-02`. It is what Windows gives.
  - **A text that has to be a date** is read by Windows too: `12,5` is the 12th of May of this year, `12.5` is a time, and `C:` and `25:00` are errors. `StrToDate` leaves the time out, and `StrToTime` the day. *Here always as in Spanish.*
  - **Before 30/12/1899** the day is negative and the time still goes forward: -1.25 is 29/12/1899 6:00, also to add and to compare.
  - **Places of `aqString`:** a negative one, or a negative count, is *Invalid negative parameters.* in `SubString`, `Remove`, `Insert`, `GetChar`, `Find` and `Contains`; one that is not in the text is *One or more arguments are out of range.*, but in `Find` and `Contains`, that give -1. In the functions of lists a negative one is out of range too. `SubString` of 0 letters is nothing wherever it begins. The very end is out of the text too, also that of an empty one from 0, but for `Insert`.
  - **`aqString.Format`:** a pattern without anything to fill is not touched, and `%%` stays as two. `%s` with a number, whole or not, `%c` with a text of several letters, and a whole number of more than 32 bits are errors. `Quote` does not add quotes to what has them.
  - **DelphiScript:** `Round` and `Trunc` go round in 32 bits. `Sqrt` and `Ln` of a negative number give `-nan(ind)`, and `Ln(0)`, `-inf`, without an error. `Abs` always gives a decimal. `Chr` takes one byte, and `Chr(8364)` is `¬`; `Ord('')` is 0. `EncodeTime` takes 16 bits of each value. `Format` with `%n` or `%m` and a whole number is an error.
  - **`FloatToStrF`:** the precision goes from 2 to 17 and the decimals up to 17, though from the fifteenth digit there are only zeros. What has more digits than the precision before the comma goes with an exponent, `1,2E011`, and those after it are lost: `FloatToStrF(1234567.891, ffFixed, 9, 3)` is `1234567,890`. `FormatFloat` takes `0.00E+00`.
  - **`aqFileSystem`:** `GetFileDrive` of a path without a drive gives that of the current folder, and `GetFileFolder` is *Wrong file path.* with what a name cannot have, or with a `/` and no drive. That of an empty path is the folder above the current one.
  - **`aqConvert.CurrencyToStr`** of 0, and of what is left in 0, is *The parameter is incorrect.*
  - *These are different here on purpose:* `TimeIntervalToStr` of more than some years, that gives `45291:1193046:71582816:32` there, and `SubString('9999999999', 2, 2147483647)`, that is nothing there and the rest of the text here. *And this is not understood:* `Chr(0)` is seen as nothing, and may be cut when it is written.
  - `Sqrt` and `Exp` give a whole number when the result is one, `Sqrt(4)` and `Exp(0)`; `Abs` and `Int` do not. It has only been asked with numbers that are written.
  - **`StrMatches`** has other regular expressions than the rest, those of `CAtlRegExp` of Microsoft, and one that is not right is found nowhere, and is an error in the log: *An error occurred while creating a regular expression.* So are a `(`, a `[` or a `{` that is not closed, `[]` and `[z-a]`; with `cmpMatches` too, and `cmpNotMatches` is then met, with the same error. An empty one, a `\` alone and `a||c|` are found nowhere, and nothing is said. A `)`, `]`, `*`, `+` or `!` with nothing to work on is a letter, and `()` and `a|` are in any text. Measured too: `\c` is a letter, `\s` the letter s, `{2}` does not repeat, `$` is only the end when it is the last one, `\w` and `\d`. *The rest is as its documentation says:* `\a` is a letter or a digit, `\b` a space or a tab, `\h` a hexadecimal digit, `\n` the end of a line, `\q` a text between quotes, `\w` a word, `\z` a whole number, `!x` says what must not go after, and `()` and `{}` group. Those of `cmpMatches` are of another kind, and have not been compared. *Here, one with more than 200 groups one inside of another, or that takes too long, is an error.*
- **DelphiScript has these of Delphi, without an object:** `Abs AnsiCompareText AnsiSameText AnsiUpperCase ArcTan ChangeFileExt CompareStr CompareText Cos CurrToStr DayOfWeek DirectoryExists EncodeDate EncodeTime ExcludeTrailingBackslash Exp ExpandFileName ExtractFileDir ExtractFileDrive ExtractFileExt ExtractFileName ExtractFilePath FloatToStrF Format FormatDateTime FormatFloat Frac IncludeTrailingBackslash IncMonth Int IsLeapYear LastDelimiter Ln Ord Pi Pred Sin Sqr Sqrt StringReplace StrToCurr StrToInt64 StrToIntDef Succ TrimLeft TrimRight Trunc`, and not `AnsiPos BoolToStr High Low Max Odd StringOfChar StrToBool UpCase VarIsArray VarIsEmpty VarToStrDef`. `UpperCase`, `LowerCase`, `CompareText` and `SameText` only know the letters of English. `rfReplaceAll` is 0 and `rfIgnoreCase` 1: they go in `MkSet`, and by themselves or between brackets they do not work. *Here, between brackets they do.*
- **DelphiScript is not Delphi:** the counter of a `for` is one more variable: it can be changed inside, and it ends one step after the limit, or at the beginning when nothing is done. There is no `in`, nor `raise` with a text, nor texts between double quotes. `true` is -1 as a number, so `true = 1` is false. `Now` and `Date` are numbers, and `VarToStr(Date)` writes one. An array that is given to another variable is copied. *Here, `in`, `raise` and double quotes work.*
- **Values that do not go together** are an error in DelphiScript that says *Could not convert variant of type (OleStr) into type (Double)*: `'a' + 1`, `'a' + true`, `'' = 0`, and `nil`, that is a 0, with a text. With a true or a false it says `(Boolean)`. Between constants, the whole project does not even begin. So a number is joined to a text only with `IntToStr`, `FloatToStr` or `VarToStr`, also when it comes from a property, a variable or a column of data. A date of `aqDateTime` is not joined either, and there the error says `(Date)`. *Here `nil` is nothing for a text or an object.* A variable with `nil` is equal to 0, and one with `Unassigned` is not. *Here that is known of a variable to which `nil` was given, or another one that has it, but not through a parameter or a list.*
- **Values of different kinds in DelphiScript**, from 3,000 operations:
  - **`+ - *`:** a text that says a number counts as a decimal, `5 + '12'` is 17, and two texts, or a text and `Unassigned`, are joined. A whole number with a true, -1, a false or `Unassigned`, that are 0, is a whole number; two trues, a decimal. `/`, `div` and `mod` look first at what they divide by: `'abc' / 0` is *Division by zero*.
  - **`and or xor not shl`** go bit by bit, also with a text that says a number, `'12' and 5` is 4, unless one of them is a true or a false and the other one is not a number: then they give true or false. `0 and 'abc'` is 0, and `not Unassigned`, -1. Two `Unassigned` give another one.
  - **Comparisons:** as in the steps, but a text that is not a number is an error, and `Unassigned` is equal to an empty text and to a false. It is not equal to 0, though it is neither less nor greater. A true is greater than a false.
  - `Null` does not exist: *Undeclared identifier: Null*. *Here it does.*
- **A null, that of an empty field of a database**, from 160 questions: to check it, with `CheckProperty`, `CompareProperty` or their steps, nothing is met, neither a condition nor its opposite; only that something else is not equal to an expected null. So an empty field is not equal to an empty text. In DelphiScript it is less than anything, equal to another null and to 0 but not to an empty text, and what is added to it is another null. With `and`, `or` and `xor` it gives another null, but when the other value is enough (`b or true`, `b and false`, `b or 5`, `b and 0`), and `not b` is a null too; an `if`, a `while` or an `until` that gets one is an error, *Could not convert variant of type (Null) into type (Boolean)*. In the steps If and While a null, at any side, is only different. *The other operations are supposed.* In the steps If and While it is only different from anything, also from an empty text.
- **A variable of the type `Table`:** a cell that its file does not have is an empty text (`VarType` 8), also in a row that has fewer than the columns; one of the type 0 is `Unassigned`, one of the type 1 a null and one of the type 2 a whole number of 16 bits (*here, of 32*). *A row that the file does not have is supposed of empty texts.* With a cell of the type 6, 7 or 20 the log says *Some variables cannot be read because their data is damaged.*, and the table has no rows (*here they are taken as they are written, and a warning says it*). What a script changes in the one of a test that is not running is there when it runs, and after; `KeywordTests.X.Variables.GetVariableDefaultValue("V")` gives that of the file. It has `RowCount` and `Item`, but not `Next` nor `Value`, that are of `DB Table` (*here it has them, and `check` warns of them in DelphiScript and in the steps*).
- **Nothing and nulls in the other languages**, from 13,000 questions, are not as in DelphiScript:
  - **A null, in JavaScript, JScript and VBScript**, is one more value: equal to another null, different from anything else, also from what has no value, and neither less, nor greater, nor in any text. For a text, as in `aqString.Concat(null, "x")`, or for `aqConvert.IntToStr`, it is the error of Windows for kinds that do not match; `aqConvert.VarToBool(null)` is *The argument cannot be converted.* *Measured with `GetLength`, `Concat`, `Find` and `Compare`; here it is so in all of `aqString`, but for what `Format` writes.*
  - **`undefined`, `Empty` and the `None` of Python**, when something is compared with them, are a zero for a number and an empty text for a text: `0`, `""` and `false` are equal to them, 5 and `"abc"` are greater, and a true, that is -1, less. Python has no null: its `None` is always this.
  - `aqConvert.StrToFloat` of a true, a false or nothing is *The argument is not a number.* In DelphiScript it has not been asked.
  - In VBScript `aqConvert.StrToCurrency` gives a `Currency`, and `aqObject.GetVarType(5)` is 2, a whole number of 16 bits.
  - In JavaScript a date of `aqDateTime` is an `object` without methods, `[object COMDateTime]`: true in a condition, `{}` for `JSON.stringify`, and different from any other, also of the same moment. Added to something, or as a text, it is the one of JavaScript, `Wed Jan 31 2024 23:59:58 GMT+0100…`; with `-`, `*`, `<` or `>`, its milliseconds. `new Date(d)` makes one of the language, and `aqString.Format("%s", d)` is an error. In JScript it is a `date`, and false in a condition.
- **Numbers in DelphiScript.** Whole numbers go round in 32 bits in sums, subtractions, products and a minus in front, and a number that is written does too: `3000000000` is -1294967296. A division is always a decimal (`VarType` 5), also when it is exact, and so is what is done with a decimal. `shl` and `shr` are of 32 bits, by the remainder of 32 (`1 shl 32` is 1), and without sign to the right. **What is between numbers that are written is another thing:** it is done with decimals, and is a whole number only when it is exact and has room in 32 bits. `65536 * 65536` is 4294967296, and with two variables, 0; `10 / 2` is a 3 for `VarType`, and with variables, a 5. `and`, `or`, `xor` and `not` go bit by bit with any number, and a decimal is rounded first, a half to the even one: `2.5 and 7` is 2, and `limit / 2 and not found`, `limit / 2` or 0. `Inc`, `Dec`, `Succ` and `Pred` go round too, and `Sqr` and `Abs` give a decimal when there is no room. *Here the same, but for a number of more than 32 bits that comes from an object, that keeps them.*
- **`WMI`:** `GetServiceState` and `GetEnvironmentVariable` of what does not exist give an empty text, `WaitForServiceState` writes the error *The "X" service is not registered.*, `ProcessExists` needs the name with its extension, and `MaxEventCount` is 50. A service is asked for by the name that Windows shows, that is in its language.
- **`Runner.Halt`** cannot be caught with `except`. It writes its text as an error, in the folder that is open, and nothing else runs.

**Objects that do not exist**, in the five languages. The looking lasts as long as the longest wait of the project; using what was not found takes half a second more.

| In a script | In the log | What it gives |
|---|---|---|
| `Sys.Process("X")` | *The process "X" was not found.* | An object, that is false, zero and an empty text. In JavaScript and JScript it is an object like any other, so it is true; in Python, using it as a text or in a condition is an exception |
| `….Exists` after it | The same, once | `False` |
| Another property or method, or giving a value to one | Also *The object "Process("X")" does not exist.* | The same as the first one; `Name`, the text `Non-existent object` |
| `….Window("A").Window("C").Caption` | Only the last one: *The object "Window("C")" does not exist.* | The same |
| `Window("A", "b", 1)` of a program that is open, also with `Exists` | *Cannot obtain the window with the window class 'A', window caption 'b' and index 1.* | The same |
| `WaitWindow`, `WaitProcess` | Nothing | The same; `Exists` is `False`, at once. `Name` and the rest, an error |
| `Sys.WaitProcess("X", 1).WinFormsObject("A").Name`, or `Form.late.other.Name` | One for each: *The object "Process("X")" does not exist.* and *The object "Process("X").WinFormsObject("A")" does not exist.* | The same |
| `Aliases.App.Form.Exists`, when the alias is in the name mapping and the program does not have it; also that of a process | Nothing | `False`, after the longest wait; `True` as soon as it comes |
| Any other use of that alias, also `Visible` | *The object "Form" does not exist.*, with its own name and not the whole path | The same as the first one; `Name` and `FullName`, the text |
| `Aliases.App.WaitAliasChild("Form", 100)` | Nothing | The same; `Exists` is `False` |
| A name that a program or a control does not have, as `Aliases.App.Form.NoMember`, or an alias that is not in the mapping | *Unable to find the object NoMember.* | The same |
| `aqObject.CheckProperty` of a property that a control does not have | *Unable to perform a property checkpoint, because the object does not have a property named "NoMember".* | `False` |
| `aqObject.IsSupported` | Nothing | Of an object that does not exist, `True` |
| `aqObject.CheckProperty` of it | *Unable to verify a value with the property checkpoint, because the target object does not exist.* | `False` |

**The step If Object** on one that does not exist: *exists* is false and *does not exist* is true, without an error, also with an alias that is not in the map (*here, that one is an error in the second*). *Is visible*, *is not visible*, *is enabled* and *is disabled* end the test: *The 'Aliases.App.Form' object does not exist*, and neither its `Else` nor what follows is run. One that is hidden exists: it is only not visible. In all six it is waited for, and *does not exist* waits for it to come too, not to go: up to twice the auto-wait timeout. An `If` or a `While` with `Aliases.App.Form.Exists`, and a property checkpoint of `Exists`, wait for it once. *A step with its own time has not been measured: here an `If Object` takes twice that.*

**`WaitProperty`** of another property than `Exists` waits first for the object, as long as the auto-wait timeout, and then its own time: with 1000, and an object that comes after 3 seconds, it is true. Without the object it is the error *The object "late" does not exist.*, and what it gives is not a boolean: an `If` on the last result ends the test. Of an object that is not there, a property checkpoint can only ask for `Exists`: with any other, also `VisibleOnScreen` equal to `False`, it is the error *Unable to verify a value with the property checkpoint, because the target object does not exist.*, and the test goes on. In the condition of an `If`, `Visible` and `Enabled` write *The object "late" does not exist.*, and are not equal to `True` nor to `False`: its `Else` is run in both. *That they are different from both is as a null is, and has not been measured.* With `WaitProperty` of `Exists`, in a script only its own time; in a step, the auto-wait timeout and then its own.

*Here, these are different: `Aliases.X`, when the first name is not in the mapping, is an exception, and in JavaScript of TestComplete it is `undefined`; and with the program closed, there one of each two `Exists` of an alias answers at once, whatever it is of, and here all of them wait.*

**What was not there and comes later.** An object that was looked for without the name mapping, `Form.late`, `WinFormsObject("late")`, `WaitWinFormsObject("late", 500)`, is absent for ever, although the control is already seen: it has to be asked for again. An alias is not looked for when it is named, but in each use, so that one that is kept in a variable is found as soon as it is there. A process is that very one: when it is closed and another one of the same name is opened, `Exists` of what was kept is `False`, and its alias goes to the new one. `Terminate` of the one that was kept is then the error *The process is already terminated.*, and `Close` is not one: *The process "X" was closed.* *Measured on 1 January 2027 with a program of WinForms, from scripts.*

**JavaScript.** It is of 2017: `2 ** 3`, `Object.entries` and `async`, but not `?.`, `??`, `{...a}`, `flat` nor `catch` without its parameter. No `console`, `setTimeout`, `process` nor `Intl`.

- `require` only knows the units of the project, whatever their capitals: neither files nor packages.
- What an `async` routine leaves runs before the next test, but **an error in it after its first `await` is lost**: the test goes well. *Here it is a warning, and the test goes on too.*
- A `Date` is not a date for the objects of TestComplete: it is an error. The other way, `new Date(ours)` works.
- `$get` and `$set` read and write a property with parameters, `getActiveXObject` makes an object of Windows, and `equal` and `strictEqual` compare. `ActiveXObject` is not there. A list of Windows has `length`, `[i]` and `toArray()`.
- A member that does not exist is `undefined`. *Here, an error.*

**JScript** is the engine of Windows, with its messages in the language of Windows. A unit has `ActiveXObject`, `Enumerator` and `VBArray`, and does not have what is only of JavaScript.

**VBScript** is that of Windows too. A parameter goes by reference unless it says `ByVal`, also from one unit to another and with `Runner.CallMethod`, and also the values of a list. `Log` is the object, and not the logarithm. TestComplete reads the code with a parser of its own, that refuses some things that VBScript admits, as
`Log.Message 1.5` without brackets.

**Python** is 3.13, inside of TestComplete. The objects are in every module without importing them. A property with parameters goes with square brackets, `Sys.OleObject["…"]`, `d.Item["a"]`; *here, with round ones too*. A method without brackets is the method. Dates are `datetime`. What goes wrong in an object is a `COMException`, and a member that does not exist,
an `AttributeError`; *here, always the first one*. `print` writes nowhere, `sys.exit` is an error of the test, and the folder of the project is the current one. A routine that the plan runs without giving its parameters receives them empty, although they have a default; *here, their default*.
- **An object of TestComplete is neither true nor false in Python**, whether it is there or not: `if Sys.WaitProcess("X"):`, `not` and `and` are *RuntimeError: Unable to convert the specified object to the bool object.* What has to be asked is `Exists`.
- **A code snippet of a keyword test is an expression** in Python and VBScript. An assignment is a syntax error in Python; in VBScript it only compares, and nothing changes or is said. The calls of VBScript need their parentheses. To change something, `aqObject.SetPropertyValue`. *Here they can be statements too.*
- **What goes wrong in a snippet of VBScript is not said**, `CInt("text")`, and the test goes on with the next step, also inside of a Try. *Here it is an error.*
- **A routine that goes wrong inside of a Try makes the test fail**, in the five languages: its error is written in the log, `Catch` runs, and what it has is *An exception occurred while executing the script routine*. With a snippet, nothing is written and `Catch` has the error, except in VBScript. The documentation of SmartBear says that the test goes on as if there had not been an error, and nothing of this. *Here the test does not
  fail, `Catch` has the error of the routine, and a warning says what would happen there.*
- **A snippet does not see the units of the project**: `Unit1.Routine()` is *Unit1 is not defined*, or *Undeclared identifier*, and nothing in VBScript. *Here it works.*
- **A number written in VBScript has 16 bits**, `25`, and so it arrives to the program: a `JSpinner` that keeps it gives a `Short`, and a program that expects an `Integer` fails. `CLng(25)` has 32. *Here it takes the kind that the control had.*

## Events

- When two controls answer the same event both are called, and their order changes from one run to another. *Here, that of the file.*
- What goes wrong in a handler is an error, what it was answering is written, and the test goes on.
- What a handler writes can call it again. After ten times, one inside of another, TestComplete says that it is a recursive call and ends the run.
- In `OnStopTestCase`, `StatusAsText` is `Ok`, `Warning` or `Error`.

## JavaFX

Measured on 28 December 2026 with `runner/sample/FxSample.java`, Java 25 and JavaFX 25.

- **The tree** is `Process`, the windows (`Stage`), their `Scene` and, inside, only what is a `Control`. A container (`VBox`, `StackPane`, `Group`…), a drawing or a `Text` is not there, and what it has inside goes up to the nearest control or to the scene. The parts of a control that are controls are there: the cells of a list, its scroll bars, the titles of the tabs.
- **`Child(0)` is the last one**, and `JavaFXObject('Button', 'Add')`, when there are several, gives the last one too.
- **`JavaFXObjectName`** is the `id`. **`JavaFXObjectText`** is the text of what is `Labeled` (labels, buttons, check boxes, cells) and the title of a `Stage`; that of a text box is empty, and what is written in it is `wText`. **`JavaFXObjectIndex`** counts, from 0, those of the same class before it in the same place of the tree, whatever their text.
- **The name** of an object is `JavaFXObject("id")`; without an id, `JavaFXObject("Button", "Add")`, and with its index as a third parameter only when another one has the same class and text. The end of a line is written `\n`. The class of an anonymous one is `ListViewSkin$2`.
- **`Visible`** is that of the object itself: a button inside of a hidden container is visible.
- **A map made by Studio is found whole:** the 39 controls of the sample.
- With the screen at 150 %, it mixes the pixels of the window with the units of JavaFX: the positions are wrong and `VisibleOnScreen` is always false. *Here they are right.*
- **Menus:** a `MenuBar` has `JavaFXMenu`, and any control `JavaFXPopupMenu`, that is null when it has none, also in a `MenuButton` (*here, its own*). Both have `Count`, `Items`, `Click`, `Check`, `Select` and `Close`; each item, `Caption`, `Id`, `Position`, `Enabled`, `Checked`, `SubMenu`, `IsRadioCheck` and `IsSeparator`. The caption has its `_`, and without it the item is not found. A separator says that it is not one (*here, that it is*). An item that is disabled, or that is not there, is an error.
- A property as `text` gives the object of the property, not its value. *Here, its value.* `wText` and `wItemCount` are only in the controls that have them; *here a label has `wText` too.*

## The log and other objects of the scripts

Measured on 29 December 2026.

- **The number of a folder** that `CreateFolder` and `AppendFolder` give is its position among all that has been written in the test. One that is not there is as if none was said. `PopLogFolder` too many times does nothing.
- **`CreateFolder` does not open the folder**: what comes next goes in it after `PushLogFolder`, or with its number as the last argument.
- **In the file**, the letters are a sum, `style`: bold 1, italic 2, underlined 4, struck out 8; and `bkcolor` and `color` are only there when they are changed. Without changes, `BackColor` is -16777211 and `FontColor` -16777208.
- **`LockEvents(2)`**: the last two events come out before the next error or warning, and are not counted in `EvnCount`. *Here they are.*
- `ImgCount` only counts those of `Log.Picture`; a picture given to `Log.Message` is of the message. `FolderCount` is a method.
- `SaveResultsAs` is false, and writes an error, when the folder is not there.
- **Who called whom** (30 December 2026): an error has it, and the others when `CallStackSettings` says so: the routines, from the last one to the first, with their lines from 0. In DelphiScript each one has what it was given, `Third('two')`; in JavaScript, Python and VBScript, only its name; in JScript nothing is said.
- `aqString.stLeading`, `stTrailing` and `stAll` are 1, 2 and 3.
- `Options.Run` has `CaseSensitive`, `ClickOnButton`, `Delay`, `ErrorDialog`, `IgnoreOverWindow`, `ObjectSearchStrategy`, `PressEnter`, `PressEsc`, `SendWMClose`, `StopOnUnexpWindow` and `Timeout`; `Options` has nothing else.
- `WshShell` is the `WScript.Shell` of Windows. There is no `WshNetwork`.

## Swing and AWT

Measured on 29 December 2026 with `runner/sample/SwingSample.java` and Java 17.

- **The tree** has all the components, containers too: `SwingObject("MainFrame").SwingObject("JRootPane", "", 0).SwingObject("null.layeredPane")` and the content. The first one is the last that was added. Those of `java.awt` are `AWTObject`, and so is `CellRendererPane`.
- **The name** is `SwingObject("save")`, by `AWTComponentName`, or `SwingObject("JButton", "Add", 2)`: class, `AWTComponentAccessibleName` and `AWTComponentIndex`, **always with the index**, from 0. That is counted among those of the same class before it, whatever their text.
- **In the map**, each one by its `AWTComponentName`; without it, by `JavaFullClassName`, `AWTComponentAccessibleName` and `AWTComponentIndex`. Its name there is that of its class without the `J`: `Button`, `RootPane`. *Studio does the same, with the position only when there is another one with that text.*
- A frame and what Windows draws of AWT have `Handle`, `WndClass` and `WndCaption` too.
- **The window has to be in front:** clicking a control does not bring it there, as with those of WinForms, and what covers it takes the click: *The window is overlapped by the '…' window.* A menu is not even found: *Cannot obtain the popup menu for item 'Stock'.* `Activate` of the frame, before. *Here it does not matter.*
- **With the screen at more than 100 %**, the clicks go out of the controls: *…at point (84, 13) which is transparent or out of the window bounds.* As with JavaFX, it takes the units of Java for pixels.
- **A control is what its class is called, and not what it extends:** a class of the program that extends `JButton` has `Click`, but not `ClickButton`: *Unable to find the object ClickButton.* The groups are in **Object Mapping**, in the properties of the project: that of the buttons of Swing only has `javax.swing.JButton`, and a class can be added, with those that extend it (**Derived Classes**, by its documentation; not measured). *Here it has both, and the first time that `ClickButton` is used in one of them there is a warning. The recording writes `Click`, and the inspector does not offer the other one.*
- **In the log,** a `JCheckBox` is a check box, a `JRadioButton` a radio button, and an item of a `JTree`, *The tree item '|A|B' was clicked with the left mouse button.* A tab that is already seen is only a message, and `Activate` says something only when the window was not the active one.
- **`Visible`** is false in the page of a tab that is not seen, and true in what is inside of it.
- **What each one has:** `wText`, `SetText` and `wSelection…` in a text; `wItemCount`, `wItemList`, with `|` between them, `wSelectedItem` and `ClickItem` in a list and a box; `wState` in a `JCheckBox` and a `JToggleButton`, but `wChecked` in a `JRadioButton`; `wPosition`, `wMin` and `wMax` in a `JSlider`, `wValue` in a `JSpinner`, `wItems` in a `JTree`. A label has nothing: its text is `AWTComponentAccessibleName`.
- **Menus:** `SwingMenu` in a `JMenuBar`, and `SwingPopupMenu` in all.

## SWT

Measured on 31 December 2026 with `runner/sample/SwtSample.java`, SWT 3.115 and Java 17. For TestComplete they are controls of Windows that also have Java:

- **The name** is `SWTObject("Button", "Save")`: the short class of Java, the text of its window (`WndCaption`) and, only when another one by its side has the same class of window and the same text, its position (`Index`). There is no `AWTComponentName`, `AWTComponentAccessibleName` nor `AWTComponentIndex`, although the page of `SWTObject` says so.
- **`Index` is that of its window**, from 1, among those by its side with the same class of window, whatever they say: the two buttons `Add` are the 5 and the 6. A `CCombo` is `SWTObject("CCombo", "", 2)` because a `Spinner`, `SWTObject("Spinner", "", 1)`, has the same class of window, `SWT_Window0`. A position that is not its own finds nothing; without it, the first one. The full class, `org.eclipse.swt.widgets.Button`, does not do, and `*` does (*here, both*).
- **`WndCaption`** is as the program has it, with its `&`: `SWTObject("Button", "&Close it")`. It is empty in a `Text`, a `Combo`, a list or a table.
- **The tree** goes in the order of Windows, that is the one in which they were added. What Windows puts inside of a control is there too, with the class of Java of that control: a `Table` has another one inside, that is its header (`SysHeader32`), and a `Spinner` two (*here they are windows as any other: `Window("SysHeader32", "", 1)` is their name*). A `TabItem`, a `ToolItem` or a `TableColumn` is not. The windows that are hidden are: the list of a `CCombo` is `SWTObject("Shell", "").SWTObject("List", "")`. Next to the shells there are the other windows of the program, as `Window("tooltips_class32", "", 1)`, and `JavaRuntime()` (*here, all but that one*). `Visible` is false in what is inside of something hidden.
- **What each one has** is what a control of Windows of that class has: `wText` and `SetText` in a `Text` and a `Combo`; `wItemCount`, `wItemList` and `ClickItem` in a `List`, with `|` between them, and in a `Combo`, with the end of a line; `wColumnCount`, `wItem` and `ClickItem` in a `Table`; `wTabCount`, `wFocusedTab` and `ClickTab` in a `TabFolder`; `wPosition`, `wMin` and `wMax` in a `Scale`; `wDate` in a `DateTime`; `wButtonCount` and `ClickItem` in a `ToolBar`. A check box and a toggle have `wState`, a radio button `wChecked`, and any other button neither. A `Spinner`, a `CCombo`, a label, a group and a window have none of these (*here, a `Spinner` has `wValue`, a `CCombo` is used as a `Combo` and a table has `ClickCell`; the inspector does not offer them, and the recording does not write them*).
- **Menus:** `MainMenu.Click` takes `File|New`, `&File|&New` and `[0]|[0]`, and its captions do not have the `&`. One that is disabled does nothing (*here, it is an error*). `PopupMenu` is undefined, and the one that is open is `Window("#32768", "", 1)` (*here, `PopupMenu` is that of the control or the one that is open, and the recording writes it*).
- A `MessageBox` is `Window("#32770", "Question", 1)`, and a modal `Shell`, `SWTObject`.
- **`Left` and `Top`** are those inside of what contains it, and `ScreenLeft` and `ScreenTop` those of the screen: 14 and 114 in the first label (*here, both are of the screen, as with any other program of Java*).
- **In the map** a control has `JavaFullClassName`, `WndCaption`, also when it is empty, and `Index` when its name needs it.
- **What is recorded:** `ClickButton`, with `cbChecked` in a check box, `ClickItem` in a list and in a table, there with the column, `ClickItem("Fuel", 0)` (*here, without the first one, that is the same*), `ClickTab`, and the bar with a step of menu, `MainMenu`, `File|New`. A click where there is no item is `Click`, with its point.
- **Not measured:** a `Tree` with columns, that is inside of another window of SWT (*here there is only the tree, in its place*); and a program with SWT and Swing at once (*here, the windows of Swing and AWT go after the others, directly in the process*).

## WinForms and WPF

Measured on 28 December 2026 with `runner/sample/Sample.cs`, and with a map made by Studio of all its controls.

- **WinForms:** each control is `WinFormsObject("save")`, by its `Name`, that in the map is `WinFormsControlName`; the form too. A page of a tab without a name is `WinFormsObject("TabPage", "Lines")`, and it is also found by `WndClass` and `WndCaption`.
- **WPF:** the window is an `HwndSource`, with `WndClass` and `WndCaption`, and inside it the `Window` and its panels. A control is `WPFObject("save")`, in the map `WPFControlName`; without a name, `ClrClassName` and `WPFControlText`. What is seen in a page of a tab is next to its `TabItem`, not inside.
- **`ClrClassName` and `ClrFullClassName`** of a control of .NET are its type without its spaces and with them: `RadioButton` and `System.Windows.Forms.RadioButton`, `UpDownEdit` and `System.Windows.Forms.UpDownBase+UpDownEdit`. Capitals do not matter when they are looked for. What is not of .NET, as the process or the arrows of a `DateTimePicker`, does not have them. *Here a window of WinForms is asked for its type with the message `WM_GETCONTROLTYPE`, that its own tools use. WPF only says the last part of the name to the accessibility, and for a class that comes from a standard one, that of the standard one; its `ClrFullClassName` is asked from inside, and is the right one.*
- **In the map, a type is enough:** a control with only `ClrFullClassName`, and `Extended Find`, is found at any depth, and among several it is the first one that is seen. A form without a namespace is `CoffeeShop`, its class alone. *`Index` is taken in the map as its place among those that are like it in the same container, also those that are hidden, as in the names; in a map it has not been measured.*
- **Inside of a `NumericUpDown`** there are `WinFormsObject("UpDownButtons", "")` and `WinFormsObject("UpDownEdit", "")`, in that order: a control without a `Name` is its class and its caption, and that of a box is empty although it has a text. When several beside each other are called the same, all of them have a number, `WinFormsObject("Button", "Same", 1)`, that counts those that are not shown; without it, and with `FindChild("WndCaption", "Same")`, it is the first one, although it is hidden. `Child` and `ChildCount` count them too, each one in its place. `FindAllChildren`, `FindAll`, `Find`, `FindEx`, `FindChild` and `FindChildEx` give them in the same order, also from the process. *`WaitChild` does not here, and it has not been measured, nor have the hidden ones of WPF and of Delphi.*
- **A name that is not one of its members** is what is directly inside with that `Name`, whatever the capitals: `Process.MainForm`, `Form.save`. It is not looked for deeper, and it is not a property: `IsSupported` says that it does not have it, and `CheckProperty` and `WaitProperty` fail, also with "not equal" and with a path, `customer.wText`, that is *Invalid property name.* `GetPropertyValue` does give it. In WPF the process does not give its window, and the window, `HwndSource`, gives what it shows, `MainForm`; a control inside of a panel without a name is not directly in the window. It is waited for as any other object, in any kind of program, also with parameters, `Form.NoSuch(1)`, and by `GetPropertyValue`; `IsSupported` answers at once. *Here the window of WPF and what it shows are the same one. With several of the same name, the first one: it has not been measured.*
- **`Maximize`, `Minimize`, `Restore` and `Position`** are of the windows: a control does not have them. *The 'X' window was maximized.*, with the title that it has.
- **`Close` of a window that stays** is a message and not an event, after 2000 ms: *The window 'X' still exists in the system after the close command was used.* That of a process, after 60000: *Process "X" stayed in the system after the close command was used.*
- **When the project stops at the first error**, the last thing of the test is another error: *The test run has stopped because your test project is configured to stop on errors.* A window in the way is three: *Unexpected window: 'X'*, *Could not close the unexpected window* and *The operation cannot be completed due to an unexpected window.* *Here those that come after the first are only in the log that is written for TestComplete (`Entry::also`). With `--on-error` it is not the project what stops it, and the one of the project is not written.*
- **The place of a control of WPF**, `WPFControlOrdinalNo` and `WPFControlIndex`, that are the same number, begins with 1 and counts those of its same type in the same container, whatever they say and with a name or without it. What comes from a template is not an object: the cells are in their row, and the headers in the grid. One without a name is `WPFObject("TabItem", "Lines", 1)`, with that number also when it is the only one. Panels are objects too, `WPFObject("StackPanel", "", 1)`. *Here a panel is not clicked. Whether what is collapsed counts has not been measured: here it does.*
- **Its own members** are there with their names and give the same as `dotNET`: a text, an enumerated value and a colour are objects, with `OleValue`; numbers and booleans are themselves, and nothing is `null`. `Name` is that of TestComplete, `WinFormsObject("save")`. An indexed property is `Item(0)`. What is given to one is converted, also an enumerated value from its text. One that does not exist is an error, as any other object that is not found.
- **By `FrameworkId` and `ObjectIdentifier` it finds none of them.** They are only for what it sees through UI Automation: the windows of its list, by default `DirectUIHWND` and `Windows.UI.Core.CoreWindow`.
- **The cells, the items and the title bar are not objects** in WinForms. *Here they are, and they can be in the map; there they are not found. `Child` and `ChildCount` leave them out.*
- A label has no `wText`: it is `WndCaption`, or `Text`. `ClickButton` of a check box of WinForms takes no state (*here it does*): it is `wState`. That of WPF and of JavaFX does.
- **Menus:** `Form.StripMainMenu.Click('File|New')` in WinForms, and `WPFMenu.Click` of the `Menu` in WPF. The entries of a menu of WinForms are not objects.
- The calculator of Windows 11 has its window, but nothing inside, and its process is called `Microsoft.WindowsCalculator`.

## How a click is made, and how long it takes

Measured on 28 December 2026 on a label of WinForms, from a script, with *Delay between events* at 0 and the real mouse being watched.

- It uses the real mouse: the pointer goes at once to the point, without going through what is between, presses, and stays there.
- A click takes some 60 ms, and moving the mouse over a control, 17. The first one of a window takes some 800, that is brought to the front.
- After a click in the same point it waits, so that the two are not a double one: then each one takes some 700 ms. *`--input physical` waits too, and by default nothing has to be waited for.*
- *Here, a click takes some 100 ms by default, without moving the mouse, and some 150 with `--input physical`.*

## Indicator, and what is exported

- **`Indicator`** is a pile of texts over its own one, that `Text` says as `Playback`. `PopText` with nothing in it does nothing, and `Clear` empties it. It is of the whole run: what a test leaves is still there in the next one. `Text` cannot be changed.
- **`/ExportSummary`:** a `testsuite` for each project, in the order in which they run. A test inside a group has only its own name, one that is repeated is there each time, each error is a `failure`, and the times are whole seconds. The tests that did not run are not in it, and nor are the warnings.
- **`/ExportDetailedSummary`** writes nothing in 15.86, and does not complain.
- **`/NoSummary`** only takes the summary page out of the exported log; the one of the `Log` folder is the same. **`/ExportLogToXMLAlso`** puts an XML of each part of the log inside of the exported file.
- **The steps of PDF and OCR** are only there with the plug-ins of Intelligent Quality, that begin disabled: "Intelligent Quality Core" and, for those of PDF, "PDF to Text".

## The steps of OCR

- **OCR Action**, as 15.86 saves it: always with the same `Description` and `TBlockIntType="1"`, and first `Selected Text` and `Selected Preferences`, that begins as `spNone`. Then `Click` and `DblClick` have `x`, `y`, -1 by default, and `Shift`; `HoverMouse`, `ClientX` and `ClientY`, -1 by default; `Drag`, `x`, `y`, `ToX` and `ToY`, 0 and without a default, and `Shift`; `ClickNextTo`, `Direction`, that begins as `toBottom`, and `Offset`, 0; `SendKeys`, `Keys` before those two; and `Bounds`, none, with `InvokeKind="1"`.
- An older version saved `Click` and `ClickR` without a description, with a 0 in `TBlockIntType` and only the first two values. *They are read, run and kept as they are: only a new one, or one whose action is changed, is written as in 15.86.*
- In the projects of JavaScript, and in one of Python of that older version, `ObjectSyntax` is JScript and ends in `;`. *It is assumed that it is so in all the languages.*
- Its window offers `Bounds [Get]`, `Click`, `ClickM`, `ClickNextTo`, `ClickR`, `DblClick`, `DblClickM`, `DblClickR`, `Drag`, `DragM`, `DragR`, `HoverMouse`, `SendKeys` and `Text [Get]`, and no `Exists`. *`ClickM`, `ClickR` and `DblClickR` are written as `Click`, and `Text` as `Bounds`: they have not been seen saved by 15.86. A step with `Exists` is still read and run.*
- *What each one leaves is that of its documentation, and has not been measured:* OCR Action, `True` when the text is there and `False` when it is not, that is also an error; OCR Checkpoint, nothing. What is asked of a text is what it gives here.
- **`CheckText`** gives nothing, and says "The checkpoint '\*Coffee\*' passed." or "The checkpoint '\*x\*' failed. See Additional Information for details." Capitals do not count, with the settings of a new project. When something has been read, an empty text fails and `*` passes. When nothing has been read, `BlockCount` is 0 and `FullText` is empty, and both pass. *Here they pass too, with a warning that nothing has been read.*
- **`BlockByText`:** without that text, the error "The text 'Nothing' was not found."; with several and no preference, the warning "2 blocks were found by the text 'Coffee\*'. The first block was returned."; and with a preference that is not one of its eight, such as 3, 0, -9 or -20, the error "Invalid value of the selector parameter: 3.", and what it gives does not exist. *That `DetectTable` does the same, and that the steps say what their methods do, is assumed.*

## PDF

- **A PDF is a list of texts**, each one with its page and its place in points, from the top left corner and without decimals: that of its first letter, on the line where it is written. They go from top to bottom and, at the same height, from left to right. A gap as wide as the letters are high makes another one: the cells of a table are apart, and so are two columns. What is inside a picture is not there.
- **PDF to Text** and `PDF.ConvertToText` give the texts, one in each line. `PDF.GetTextContent` gives a JSON with their places.
- **PDF Checkpoint** keeps that JSON in `Files`, and not the PDF. Every text has to be the same **and in the same place**: a line more makes those below it fail. An ignored one is left out with whatever there is in its place, and only there. With another number of pages nothing else is said. *Here a point of difference in the place does not count, and what has moved is told apart from what has changed.*
- A file that is not a PDF is an exception that ends the test.

## Pictures

- **Compare Pictures** and `Regions.Compare` count the pixels that are not exactly the same: `PixelTolerance` is how many there may be. With `Transparent`, those of the first picture with the colour of its first pixel are not looked at. With another size they are never the same.
  `MessageType` is 0, nothing; 1, a message; 2, a warning, and 3, an error; `ReportDifference` only says whether the picture of the difference goes to the log. A picture that is not there is an error and `False`, and the test goes on. `Regions` is only there in a project that has it.
- **`Utils.Picture`** is a new one each time. `LoadFromFile` gives `False` when it cannot read it, and says nothing. `Pixels(x, y)` has the red in its lowest byte.
- **`Utils`** has nothing else than `Picture`, `Point`, `Rect`, `Size`, `Timers`, `Enumerator` and `CreateStubObject`: the functions of texts and numbers are not there.

## Image repository

- **`FindPosition`** gives a `Rect` relative to what is searched, in the measures of the control and not in pixels; without an area, in those of the screen. `null` when it is not there. A set or an image that does not exist is `undefined`.
- `Click(x, y, shift, area)` counts from the corner of the image, and -1 is its middle. `HoverMouse(x, y, area)`; `Drag(x, y, dx, dy, shift, area)`; `Exists(area)`. More values than those are an exception.
- It is waited for as long as the auto-wait timeout, also by `Exists` and `FindPosition`. Not finding it to click is an error, `Unable to simulate the Click action. No image was found.`, and the test goes on.
- What is done is an event: `The image 'Pay' was clicked with the left mouse button.` All the screens are searched, and it takes long: 12 seconds for an image that is not there, and one minute with a tolerance, in two screens of 4K.
- A program that adapts itself to the scale of a screen has another size in each one, and its picture is not found in the others. *Here, it is, by how alike they are.*
- `CheckImage` and the ones that touch are for phones: `No "current" device has been set`.

## dotNET

- **What it has:** `dotNET` has a member for each namespace of `mscorlib` and of the libraries of `CLR Bridge` (`CLRBridge_SelectedComponents`, in the settings of the project: rows with the whole name of the library or its path in `val0`). Those without a namespace are in `EmptyNamespace`. The interfaces are not there.
- **The names:** what is not a letter, a number or `_` is `_`, and a name that would begin with it begins with `z`: `List_1`, `z_Canon`, `zctor`. A type inside of another one is in the namespace, by itself: `System.SpecialFolder`. Two with the same name are told apart with `_2`.
- **Several methods with the same name** are numbered from the farthest type that has them to the nearest one; then by how many parameters they have, those with types to be given at the end, and by the names of the types of their parameters. The constructors are in the order in which the type has them. A type has what is public and
  static; an object, also what is private.
- **With another number of parameters** than those of its number, the first method of the same name that has as many is called: `zctor_4(2024, 2, 3)` does the same as `zctor_3`.
- **What is given back:** whole numbers, `Boolean`, `Char`, as a number, `Single` and `Double` are given as they are, by the type that is declared. The rest are objects, also a text; `OleValue` has the value of a text, a date, a decimal, one of a list of names, as its name, and an array. Nothing is `nil`.
- **What is given:** a date is a number for a parameter that takes anything, and nothing is 0. What cannot be converted is *Parameter type mismatch*, and something that is not an array for one that has to be, the message of Windows for types that do not match. An exception of .NET is said with the name of its library in the first line and then as .NET says it. What
  goes out by a parameter is put in its variable.

## Libraries

What its documentation says, that has not been measured:

- `DefineType` gives a number, that is used as a type in `DefineProc` and in other structures. In a function, a structure always goes by its place, with `vt_byref` or without it. *Here a type can also be said by its name, and then it goes whole.*
- `DefineEnvironment` gives an object with the same members as `DLL`, and without saying anything it is the one of 32 bits.
- Yes is -1 in all the types of yes or no.
- In JavaScript, JScript, Python, C#Script and C++Script what a function leaves by reference is lost, but in what `DLL.New` gives. A function cannot give a text (*here it can*), `void *` is not a type (*here it is `vt_ptr`*) and only `stdcall` is supported.
- Nothing is said of functions that call a routine of the script, and the functions of `Win32API` that take a pointer cannot be used. *`DLL.Callback`, and the name of a routine for `EnumWindows` and the like, are only here.*

## JavaClasses

What its documentation says, and what comes from scripts that work there. It has not been measured.

- **What it has:** the classes of the project (`JavaBridge_Classes`, in its settings: rows with the whole name of the class in `val0`), that are looked for in `JavaBridge_ClassPaths`: folders and `.jar` files, from the folder of the project or with their whole path. The points of a package are `_`, and a class inside of another one is a member of it. Of a class, what is static; an object, what it has.
- **The constructors** are `newInstance`, `newInstance_2`… A name that begins with `_` begins with `z`.
- **Several methods with the same name** end in `_2`, `_3`… The order is not said. Scripts that work call `PDDocument.load_3` of PDFBox 1.8 with a text, `PDFTextStripper.getText_2` with a `PDDocument` and `ImageIO.write` with a `File`: that is the order of `dotNET`, first by how many parameters they have and then by the names of their types, and not that of the class. *Here it is that one, also for the constructors, and for the private methods of an object, that count too.*
- **What is given back:** numbers and `Boolean`, as they are. A text, a decimal, a date, one of a list of names and an array are objects with `OleValue`; an array has `Items` and `Length`. *Here nothing is as in `dotNET`, an object that is not there, and a number that is declared as any object is still a number.*
- **An exception** is its class and what it says: `java.lang.ArithmeticException: / by zero`.

## Objects

Seen in 15.86, with a `NumericUpDown` of WinForms and a script of JavaScript.

- **`Objects`** has `Add`, `Remove`, `Count()`, `NameByIndex`, `FileNameByIndex`, `FileNameByName`, `NameByFileName`, `Contains`, `ContainsFile`, `NamesList()`, in a text with a line for each one, `FileNamesList`, `LastError()`, `Save`, `Load`, `Compare`, `Update`, `StoredObject(name)` and `Items(name)`. `Load`
  does not take a name, a path, nor a path and a name: *Type mismatch*. What it takes is not known, and *here it is an error*. `Objects.X` of something that is not there is `undefined`; *here it is an error, as in the other lists*.
- **One of them** has `Check(object)`, with only one parameter, `Name`, that is how its control is called and not its own name, `ChildCount`, `Children(i)`, `ChildByName`, `PropertyCount`, `Properties(i)`, with `Name` and `Value`, and `PropertyByName`. A value has its type: `Enabled` is a boolean.
- **`Check`** gives `True` and writes *The object checkpoint "X" passed.*, as a checkpoint, or `False` and an error, *… failed. See Details for additional information.*, with a table of the properties that are others: the stored value and the current one. It waits until it is the same: with an "Auto-wait timeout" of 1 second it takes 1.6. An object that does not
  exist is that error too, with *because the specified object does not exist* in its details. With another control, each of the ones that should be inside is an error of its own, *The object "WinFormsObject("UpDownEdit", "")" does not exist.*, three times over 10 seconds. *Here there is only one error, that says them all.*
- **The controls inside** go by their names: `WinFormsObject("UpDownEdit", "")`, the class and the text, in those without a name. In that box the text was "1", and it is not in its name.
- **A child that was not stored** does not count: `Check` is right with it.
- **`Compare(object, "X")`** gives `True` or `False` at once, without waiting. When it is not the same, there is a warning, *Objects.Compare error*, and with a name that is not there, an error: *There is no item named "X".* The other way around, or with two objects, it is *Type mismatch*.
- **`Save(object, "X", PropNames, ExceptedPropNames, …)`** gives `True`, also over one that is there, and keeps everything that is not an object, also `Handle` and the private fields: 256 properties of that control. By default, without what is inside. With both lists it is `False` and an error: *Either the "PropNames" or the "ExceptedPropNames"
  parameter must be empty.* Over one that was there, it has a new key in the list. *Here the private members are not read.*
- **`Update(object, "X")`** gives `True`. It only reads again what is kept, and the key stays. An item that was already in a variable stays as it was.
- **`Add(path, "X")`** puts a copy in the list. One that is already in the folder of the others is not copied: two items have the same file. *Here, a file with the name of another one takes a number, and `Remove` leaves a file that another item has.*
- **`Remove("X")`** takes its file away too.
- From the inspector, a control is kept with `Enabled`, `Visible`, `WndCaption` and, in a text box, `wText` and `wSelection`, that is the text that is marked. A step on them has not been seen: a keyword test compares one by calling its method.

## Database tables

Seen in 15.86, with a database of Access and the 32-bit TestComplete.

- **The step `Database Table Checkpoint`** is of the type `AE794690`, with the name of what it compares with in `Checkpoint`. That is in `Stores`, in `DBTables` (`.tcDB`, of the type `C3BE8E0F`), that has a `.tcBTable` for each one. Its data are next to it, in a file with the same name and `.dbt` after it.
- **The data:** `Source` has the `ConnectionString`, what it is (`Object`: `Table` or `Query`) and the name of the table or the text of the query (`DataObjectContent`). Then the `Columns`, with `IsKey` in the key ones, and the `Rows`, whose cells say their type: `Integer`, `String`, `Double` with a point, `Date` as
  `2021-03-04T05:06:07.000Z`, `Boolean` as `True`, and `1` for what is null. With a given number of rows, `Rows` has `SpecifedRowsCount`, written so.
- **In the log** it is a checkpoint of priority 500: *The database table checkpoint "X" passed.*, or an error, *… failed. See Details for additional information.* The details say *The "Price" field of row 0 contains a value (11) that differs from the stored one (10,5).*, *… contains a value type (Null) that differs from the
  stored one (Double).*, *Unable to find record 1 in the dataset.* with key columns, and *The number of rows in the stored database table (3) differs from the number of rows in the compared database object (1).* With key columns, a row that is only in the database is not said.
- **`DBTables.X`** has `Check()`, `Compare(ReportDifference, MessageType)`, `Name`, `Description`, `ColumnCount`, `RowCount`, `ColumnIndex(name)`, `Values(row, column)`, only by number, `ValuesSelected`, `ConnectionString`, `Login` and `Password`. `DBTables` has nothing else than its elements, not even `Count`. A row that is not there is *The row index is out of bounds.*
- **A `DB Table` variable of a database** keeps the user in `Login`, next to `ConnectionString` and `Query`, in `ConnectionInfo`. How the password is kept has not been seen. The window does not go on if it cannot connect.

## Scenarios

Measured in TestComplete 15.86, in the four languages. They do not work in DelphiScript.

- **`Scenarios`** is a part of the project of the type `{146B1623-3D4E-46FF-A0E5-CC234C212913}`, with the plug-in `Gherkin / BDD`: a `Scenarios.tcTestCases` with a `<Feature Path="X.feature" />` for each file. An entry of the plan has `X|*` or `X|Name of the scenario` as its `testMoniker`, with the name of the file and not that of the feature, and is called `Scenarios\X - [All Scenarios]` in the log.
- **The text of a function has to be the whole step.** Without `{arg}` it is an expression, and also itself: `it costs 5.00 (or more)` is found. `{arg}`, `{int}`, `{float}` and `{string}` are the same: `"…"`, `'…'` or a number, with `+5`, `.5`, `5.`, `007`, `1e5` and `0x10`, and without `1,5`, `12%` or a word. A whole number is an `int` in Python and a `Long` in VBScript.
- `And` and `But` are of the sort of the step before, or `Given` when there is none; `*` looks among all of them. There is a function `Step`, for any of them. There is neither `And`, `But` nor `BeforeStep`.
- **What goes wrong in a step does not end the scenario**: *Missing step definition: '…'.*, *2 step definitions match the step '…'.*, an exception or an error of the log. `Stop on exception` of the entry changes nothing. Only `Stop on error` stops it, and `AfterScenario` and `AfterFeature` run all the same. With *Stop current item*, an example only stops itself: the next ones run, and the scenarios after them too, unless `Gherkin_StopScenarioOutlineIfExampleFails` is on; a scenario without examples ends the feature. `Gherkin_StopScenarioIfStepFails` and `Gherkin_StopFeatureIfScenarioFailss` change nothing.
- `BeforeFeature` and `AfterFeature` are not called for an entry with only one scenario, but they are with tags.
- `Rule` is a line of the description, and the `Background` that it has, that of the feature. A `#` after a step is a part of it. The description keeps its margins and its empty lines.
- In a table, a cell between quotes goes without them, and `\|` is a bar. The long text goes without the margin of its quotes, with `\n`; ` ``` ` is good too.
- **The run of a row of the examples** is called `Name [column: value, …]`, inside of a folder with the name of the scenario, whose `<…>` is not changed there. An outline without rows does nothing.
- **`Tags` of a scenario** are only its own. To choose, they go with those of the feature and those of all its examples: `@a and @c` takes an outline that has each one in a table, and then runs no table, without an error. `not @a` takes also what has no tags, scripts and tests too.
- **In `Summary.dat` and in `/ExportSummary`**, the tests are those that begin and end while it runs, in the order in which they end: the scenarios, or the examples with `Gherkin_ExamplesAreTestCases`, that then have no folder for all of them; each test and each routine that some tags choose; what is between `aqTestCase.Begin` and `End`; and the entry itself when it is of a test or of a routine and `testCase` is `True`. One with others inside does not have their errors, but *The child test X failed*. To begin an `aqTestCase` inside of another one is an error: *Unable to start a nested test case from script code, because another test case has already started.*
- Its debugger is only for scripts and keyword tests, says its documentation: nothing is said of the lines of a `.feature`. Its editor runs the feature, the scenario or the step of the cursor. What comes with a step alone, as its `Background`, has not been seen.
- An entry with an expression is called in the log as the expression, without *Tags - *.
- Two scenarios with the same name run with the feature, and by their name give *Ambiguous scenario name: X.*
- `Features`, `Scenarios`, `Tags` and `Examples` have `Count` and `Item(i)`, and no `Items`, whatever its help says. A feature and a scenario have `StopOnError`, and an example `Tags` and `Run`.
- **In JScript, running a feature from a script** says that all the functions are repeated, and runs none. Here they run.

## Longest times

**That of a group** counts from its first test, and is said once, in the test that is running then; that test and the others go on.

When an entry of the plan goes over its `timeout` there is an error, `OnTimeout` is called with `Break` as `False`, and **the test goes on**, also its next iterations. With `Break := True` it ends there, and it is not repeated.

## The plan and the parts of a project

- **An entry that chooses by tags** has `*|@tag` as its `testMoniker`; one with an expression, `*|*`, and the expression in its parameter `Expression`. In the window *Select Test*, *Tags* is one more kind, with *[Tag Expression]* the first. In the log it is called `Name [Tags - @tag]` or
  `Name [the expression]`, and each test that it runs is inside, with its own log.
- **The default value of a parameter** is copied to an entry of the plan when it is added. Changing it later does not change the entry.
- **`KeywordTests`, `Script`, `Stores`, `Events`… are taken out of a project** with *Remove* of their menu. It asks: *Remove* only takes it out of the list, when the project is saved, and *Delete*, after asking again, deletes its folder at once, and it cannot be undone.
- **The file of a list has its own name**, `Script.tcScript`, `KeywordTests.tcKDT`…, in any folder. With another one it is not opened: *The 'Script_2' name is invalid for the Script element. The name 'Script' should be used.*
- **The longest time of a project in its suite** is `timeout`, in minutes.

## Its windows

How TestComplete asks for each thing, for Studio to be as similar as possible. A step is added with a double click on its operation, that is in groups at the left: *Test Actions, Logging, Web, Checkpoints, Mobile, Statements, Miscellaneous, Performance, AI, Data Access, Excel*
and *Visual Testing*, besides those that are used most. Those that need something open a wizard, with *Back, Next, Finish, Cancel* and *Help*; *Finish* can be used before the last page and takes the defaults of the others.

| Step | Pages | Defaults |
|---|---|---|
| Log Message | Type (message, error, warning, event), message and details; parameters | Message, `pmNormal`, folder -1 |
| Post Screenshot | The object, by dragging a target, pointing (`Shift+Ctrl+A`), a region of a window or typing it; message and details; parameters | The object typed gets `.Picture` at its end |
| Log Attributes | Only one: colour of the letters and of the background, bold, italic, underline and strikeout, with a sample; format of the remarks | Black on white, plain text |
| Process Action | A process among the open ones, with or without those of the system, or its name and its number; what to do; parameters | Close |
| Find Object | The parent object, typed or from the aliases; properties and values, with *Add* and *Remove*; what to do with it; parameters | |
| Catch | Only one: the last result, *Error Code*, *Description* or *Full information* | Description |
| Data-Driven Loop | A new variable or one that already is, of the suite, the project or the test; where its data come from; its file or its connection; its sheet or its table; from which record to which one | From the beginning to the end |
| Variable `DB Table` | Excel worksheet, CSV file, database table or database query; the file, or the connection with its login and its password; the sheet, the table or the query, with a button to see the rows | The first row has the names of the columns |

- **Find Object** does not let go on when it does not find the object at that moment: *No child object of "…" was found using the following properties*. Studio does not ask for it: the program may be closed.
- **Process Action** offers more methods when the process is open. Without it: `Close`, `CommandLine`, `CPUUsage`, `FileVersionInfo`, `HandleCount`, `Index`, `MemUsage`, `Path`, `Priority`, `ProcessName`, `ProcessType`, `SaveDumpToFile`, `Terminate`, `ThreadCount` and `UserName`.
  The properties are shown with `[Get]`.
- **The list of parameters** has a button in each one that opens *Edit Parameter*, with its mode: *Constant, Code Expression, Variable, Last Operation Result, Test Parameter, Onscreen Object, Table Data, Object Property* and *File Name*. A line below explains the chosen one. *Table Data*
  shows the variables with data and, inside of each one, its columns.
- **Test Parameters**, of an entry of the plan, is a table: *#, Name, Type* and *Value*. The type is that of the parameter or *Variable*, and then the value is chosen among all the variables of the project and of the suite, of any kind. The variable is read when the test begins, each time that it is repeated, and keeps its own kind. When it does not exist the parameter is empty, and nothing is said; *Studio warns of it*.
- **The table of steps** has *Item, Operation, Value* and *Description*. A step that was found is called `Find child of Sys`, a loop says `Var2 [Local] (All records)`, and the attributes, `Font: Black, Bold; Background: White; Remarks: Plain text`.
