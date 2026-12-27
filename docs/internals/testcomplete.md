# What TestComplete does, measured

What its documentation does not say, or says in another way, and was seen in TestComplete 15.86 with a suite made for it, on 27 December 2026. The runner does the same, unless something else is said.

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
  An object that does not exist is not an exception: it is an error in the log, the test goes on and the `Catch` is not done, also inside of a script. *Here, in a script, it is an exception; and the code is always -2147418113.*
- **Find Object** looks at all the levels below the object, and not only at the first one. The values have wildcards and their case does not count, but the `&` of a caption does. All the properties have to be met. When nothing is found, after the longest wait, it is an
  exception that ends the test, unless a `Try` catches it: *No child objects of "…" were found using the specified criteria.*, with each property and its value in the remarks.
- **Process Action** on a process that is not there is an error, and the test goes on. A property that a process does not have ends the test. `Priority` is the number of Windows (32, normal), `MemUsage` is in kB, `ProcessType` is `x86` or `x64`, and `FileVersionInfo` is an object whose text is the version.
- **Post Screenshot** leaves the path of the picture. When what it takes does not exist, it is an error and the test goes on.
- **Log Attributes** leaves nothing, and nothing of it was found in the files of the log: neither the colours nor the letters, nor in the messages of the next test.
- **Compare Files:** when they are the same, it is a message and not a checkpoint. `HashValue` is not a number of bytes: it is one that TestComplete calculates from the difference, and says in the warning. It is not known how. *Here, with a `HashValue`, two different files are always different.*
- **Load from File** believes the encoding of the step: a file in UTF-8 that is read as ANSI comes out broken.
- **Save to File** puts its mark at the beginning in UTF-8 and in Unicode. As binary it only accepts what was read as binary. *Here it accepts a text.*
- **Send Request:** in the status code, 0 is any from 200 to 206, -1 does not check it, and another number is only that one.
- **Excel - Write Value** makes the file and the sheet when they are not there. A text that looks like a number is written as a text, and `True` as `-1`. *Here, as a boolean.* The name of the sheet has to be there, and its case counts.
- **Performance - Group Check** is in the log as a counter of its own, `GroupCounter1`.

## XML Checkpoint

Without any of its options, these are differences: a comment, an instruction, the declaration `<?xml …?>`, the order of the attributes, a `CDATA` instead of a text, and a space inside of a text. Only the spaces between the nodes are not, nor `<c/>` instead of `<c></c>`.

When the documents are not the same it does not fail at once: it looks at the file again until the longest wait is over.

## Variables with a CSV

The kind of a value depends on its column. When all its numbers are whole they are integers, and if not, all of them are decimals; what is not a number is a text. With Windows in Spanish, `0900` is 900, `5,5` is a decimal, `5.5` is 55, `1e3` is 1000 and `+3` is 3; `true` and
the dates are texts. Without a mark at its beginning, the file is read as ANSI. *Here the numbers are always read as with Windows in Spanish.*

## Variables with Excel or a database

Measured with files of Jet. The numbers of Excel are always decimals (type 5), also the whole ones; dates are dates (7), booleans are booleans (11) and an empty cell is Null (1), that is seen as an empty text. Those of a database have the kind of their column, and money is
`Currency` (6). *Here, a decimal.* In a sheet, a column with numbers and texts is all of texts. Without names in the first row the columns are `F1`, `F2`…, and the first row is one more.

A file or a table that is not there is an exception when the loop begins: *Unable to connect to the data source.* TestComplete of 64 bits needs the provider of Office of 64 bits also for Excel; that of 32 bits reads `.xls` and `.mdb` with what Windows has. *Here Excel files are
read without any provider, and those of databases have to be of 64 bits.*

## Scripts

- `VarToStr(True)` and `aqConvert.VarToStr(True)` give `true`; in the log, a boolean is `True`.
- A decimal is written with fifteen figures at most: `0,333333333333333`.
- `VarType`: 3 a whole number, 5 a decimal, 7 a date, 8 a text, 9 an object, 11 a boolean.

## Events

- When two controls answer the same event both are called, and their order changes from one run to another. *Here, that of the file.*
- What goes wrong in a handler is an error, what it was answering is written, and the test goes on.
- What a handler writes can call it again. After ten times, one inside of another, TestComplete says that it is a recursive call and ends the run.
- In `OnStopTestCase`, `StatusAsText` is `Ok`, `Warning` or `Error`.

## Longest times

When an entry of the plan goes over its `timeout` there is an error, `OnTimeout` is called with `Break` as `False`, and **the test goes on**, also its next iterations. With `Break := True` it ends there, and it is not repeated.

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
- **The table of steps** has *Item, Operation, Value* and *Description*. A step that was found is called `Find child of Sys`, a loop says `Var2 [Local] (All records)`, and the attributes, `Font: Black, Bold; Background: White; Remarks: Plain text`.
