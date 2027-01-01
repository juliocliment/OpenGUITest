# The files of TestComplete

What is known of them, from files that TestComplete 14 and 15 have written. They are XML, in UTF-8, with tabs and Windows line breaks, but the scripts, that are plain text.

## Rules for changing them

- Nothing is written from a tree: only what changes is replaced, and the rest stays the same, byte by byte.
- An element without contents is closed in its own tag. A step without steps inside has no `Children`.
- A key (`{…}`) is unique in its suite. TestComplete does not open one with the same key twice. New things have new keys.
- A test, a script or a stored file is found by its key from the lists, and by its name from the steps and the scripts. A new name has to reach the latter.

## A suite

| File | What it is | Read by |
|---|---|---|
| `.pjs` | The suite: its projects (`children`, some of them inside of a `folder`), their order and whether they run (`testItems`), and its variables | `suite.rs` |
| `.mds` | A project: its parts (`children`), its plan (`testItems`), its variables and its settings | `suite.rs`, `properties.rs` |
| `.tcKDT`, `.tcScript` | Lists of keyword tests and of scripts | `suite.rs`, `lists.rs` |
| `.tcKDTest` | A keyword test | `keyword.rs` |
| `.sd` | A unit of DelphiScript | `syntax.rs`, `script.rs` |
| `.js`, `.sj`, `.svb`, `.py`, `.scs`, `.scpp` | A unit of JavaScript, JScript, VBScript, Python, C#Script or C++Script. A project has them of one language, that of `config language` in its `.mds`; the steps of its tests say it too, in `LangId` | `languages.rs`: which routines and variables it has; `stops.rs`: where a run can stop |
| `.tcNM` | The name mapping: the real objects, and the aliases that point to them. The `Image` of an object says the picture (`FileName`, that is the `Checksum` of a file in `Images\Images.NMimg`) and which part of it is the object | `namemap.rs`, `names.rs`, `mapping.rs` |
| `.tcTAs` | The tested applications | `apps.rs` |
| `.tcAX` | The events | `events.rs` |
| `.tcStores` | The stores, each one in its own list | `suite.rs` |
| `.tcTbls`, `.tcTbl` | Tables, and one of them | `table.rs` |
| `.tcRegions`, `.tcFiles` | Pictures and files, that are next to the list. The text of a PDF is one of these files, a `.json` | `regions.rs`, `pdf.rs` |
| `.tcObjects`, `.tcObject` | Controls with their properties. The list is as that of pictures and files, and each one is a file in the folder `Objects`, next to it | `objects.rs`, `regions.rs` |
| `.tcIR`, `.tcIRIS` | The image repository, and one of its sets: the pictures of each control, which part of them it is and how much it may change | `images.rs` |
| `.tcXmls`, `.tcXmlCheckpoint` | XML documents. Each one has its folder, with how it is compared and the document, with the same name and `.xml` | `xmls.rs` |
| `.tcDB`, `.tcBTable`, `.dbt` | The rows of databases that are kept (`DBTables`): the list, how one is compared, and its rows | `dbtable.rs` |
| `.tcTestCases`, `.feature` | The scenarios: the list, and one of its files, that is only Gherkin | `gherkin.rs` |
| `.tcLogs`, `Log\<date>\` | The logs | `runner/src/tclog.rs`, `studio/src/tclog.rs` |

**What something runs** is said in the same way everywhere, in the plan and in the events: `KDT\{key of the test}`, or `{key of the script}Routine`. It is called a *moniker*.

**An entry of the plan** (`testItem`): `enabled`, `count`, `timeout` in minutes (0, without limit), `stopOnError` (0 continues, 1 stops the project, 2 the entry, 3 what the project says), `testCase`, and the parameters that it gives. A group has them too: its `timeout` is for all that it has inside. The projects of a suite have theirs in the same way.

**What it gives to a parameter** (`param0`, `param1`…) is in `value`, and `type` says of which kind: 0 a whole number, 1 a text, 2 yes or no, and 3 another one, with `varType` (5, a decimal, with a comma). With a variable, `localVarName` has its name and `localVarLevel` where it is, 0 in the suite and 1 in the project; then `value` is empty, `type` is still the same and there is no `varType`. Without one, `localVarName` is empty and there is no `localVarLevel`.

**The image repository.** `ImageRepository.tcIR` lists its sets, and each one is a `.tcIRIS` next to it, with its controls in `data`: an `item` has its name in `caption`, and an `image` for each of its looks. `imageFileName` is the picture, in `Data`, and
`selectionLeft`, `selectionTop`, `selectionWidth` and `selectionHeight` the part of it that is the control; `initialLeft` and the others are the same when it has just been added. `isComposite` is `True` when that part is not all the picture. `pixelTolerance` is how many
pixels may be different, and `colorTolerance`, how much each colour of the others. How `initialHash` is worked out is not known: TestComplete reads and finds one with zeros, which is what is written here. The key of a set is that of its place in the repository, and the key
of the repository, that of its place in the project.

## A keyword test

`TestData` has the steps, in `Children`; then come `Variables` and `Parameters`. Its tags are in an attribute, `Tags="@fast @web"`. A step is an `Operation`, whose `Type` says what it does, with a `Data`:

| `Type` begins with | Step | `Type` begins with | Step |
|---|---|---|---|
| `575D0372`, `CAAA7522` | On-Screen Action | `6F20B0D8` | Set Variable Value |
| `CE294ABA` | Menu Action | `6A1B4CEE` | Delay |
| `206B0810` | Run Script Routine | `DCEB53DA` | Run Code Snippet |
| `E8089E1C`, `16DC8186` | Run Keyword Test, Run Test | `BFB3C418` | Log Message, and its variants |
| `66F32D5F` | Run TestedApp | `28D3E73B`, `56B7409E` | Append and Pop Log Folder |
| `180A2D9C`, `19D49D7D` | Process Action, Image Based Action | `7A60DEB5`, `1CF89744` | Load from File, Save to File |
| `EEDC9229`, `A41774FA`, `92F2155F` | If, If Object, Else | `4D7C45F6` | Send Request |
| `BE98E2BD`, `60B8EBE8`, `94838C49` | While, For, Data-Driven Loop | `23822434`, `51174C35`, `9D363D3E` | Excel: Read Value, Write Value, Add Row |
| `F503A89E`, `6F092AB6` | Label, Go to Label | `1DAB76D5`, `7600E387` | Performance: Start, Check |
| `457A3880`, `DA0842B1`, `4B9A062D` | Try, Catch, Finally | `CC79E703`, `E83005D2` | Performance: Get Value, Group Check |
| `792A19F3`, `80DF6CF2` | Stop Execution, Return | `2F0A05A2`, `CDD7459C` | Property Checkpoint, Compare Properties |
| `5B065688`, `D993D251` | Comment, Group | `29FFF95E`, `5006C6DA`, `BC54211C` | Table, Region and File Checkpoint |
| `1C967ED8` | Find Object | `FB11A755` | Post Screenshot |
| `68CC7043`, `05071558` | PDF to Text, PDF Checkpoint | `B7781ED9` | Compare Pictures |
| `5156EB31` | OCR Action | `0C2E7372` | OCR Checkpoint |
| `B4307B61`, `ACACF149` | Push and Pop Indicator Text | `2ED75FE4`, `FDA9DF5F`, `75CEBD0F` | Compare Files, XML and Excel Checkpoint |

**If Object** says its condition in `CheckMode`, and nothing when it is only whether the object exists: `73E6B7BF` does not exist, `C0FB15D7` visible, `0C953BA0` not visible, `D20EFEF6` enabled and `6AAAB843` disabled. `7E8BDC68` is that of existing, that is understood too.

**OCR Action** says what it does in `Action` and always has a 1 in `TBlockIntType`; an older version wrote a 0 in `Click` and `ClickR`, without a description nor more than the first two values. Its first two parameters are `Selected Text` and `Selected Preferences`, and then come those of the action. Its `ObjectSyntax` says that it is JScript, and ends in `;`, whatever the language of the project is: here the object is read without it, and it stays in the file when the object changes. **OCR Checkpoint** has only its two parameters, `SearchArea`, an object, and `Text`.

"Log Attributes" has no `Type`: it is of a plug-in, and says it in its `Moniker`. Its values are elements of another `Data`, inside of the first one, with the colours as Windows numbers them. "Find Object" has what it looks for in a `PropertyList`, with an `Item` for each property, after its `ObjectSyntax`, and
`CatchLastResultType`, in a Catch, is 0 for the code, 1 for the description and 2 for both. An `InvokeKind="1"` says that a property is read, and not a method called.

The whole identifiers and the shape of each step are in `formats/src/templates.xml`. A step with another one is kept as it is and shown as unknown.

**A value** is a `Parameter`, or a side of a condition, and says where it comes from:

| It has | It is |
|---|---|
| `VarType`, `ValueType` and `ValueValue` | A value. `ValueType` 1 is a whole number, 2 to 5 a decimal, 6 a text, 7 a boolean, 9 a text in hexadecimal, for those with line breaks, and 0 nothing |
| `ParamType="{83D6F80C-…}"` | A variable: `VariableType` 1 of the suite, 2 of the project, 4 of the test |
| `ParamType="{91E40FC5-…}"` | A parameter of the test |
| `ParamType="{874735FC-…}"` | A column of a variable with data: the same as a variable, and `ColumnName` |
| `ParamType="{A6C17AFB-…}"` | The name of a file, in `FileName` |
| `ParamType="{D44DB91E-…}"` | The last result |
| `ParamType="{FC0DF733-…}"`, `{5EF65F78-…}`, `{2B146992-…}` | An object, a property of one, or an expression |

`DefVarType`, `DefValueType` and `DefValueValue` are the kind and the value that the parameter has by default.

**A step can have as many values as it needs** in two cases: the headers of a request are parameters called `Header:Name`, and the columns of a new row, `ColumnA`, `ColumnB`…

## The text of a PDF

`{"pages":[{"page":1,"width":612,"height":792}],"entries":[{"page":1,"text":"Total","x":33,"y":242,"ignored":false}]}`, in UTF-8 with its mark, and with what is not ASCII as `\u20AC`. The places are in points, from the top left corner. It is what "PDF Checkpoint" compares; the PDF is not kept.

## Stored objects

In `Stores`, the list is of the type `30501691`, and each of its `child` has a `data` with the signature `5EFCFFBB`, its `FileName` and `Update`. The file, from 15.86:

```xml
<Root identifier="Stores.Objects" version="2" mode="6" name="" className="" groupName="" objectType="0" selected="True">
	<properties />
	<children>
		<child name="WinFormsObject(&quot;amount&quot;)" className="WindowsForms10.EDIT.app.0.1" groupName="" objectType="3" selected="True">
			<properties>
				<property name="Enabled" type="3" kind="0" selected="True" basic="False" value="True" />
				<property name="wText" category="Extended" type="2" kind="3" selected="True" basic="False" value="1" />
			</properties>
			<children />
		</child>
	</children>
</Root>
```

- Inside of `Root` there is only one control, the outer one, with those that it has inside in its `children`. `mode` is 6 with them and without them; in the file of `aqObject.SaveObjectSnapshotToFile`, 0.
- `objectType` is 2 for a button, a check box and a radio button, 3 for a text box, and 1 for the others that have been seen: a list that unfolds, a table, a label, tabs and a box with arrows.
- `type` is that of the value: 1 a whole number, 2 a text, 3 a boolean, 6 a decimal, and also a whole number of 64 bits, and 7 an object, that is only in the snapshots. `kind` is 0 for what is only read, 3 for what can also be written and 4 for a field. *Here it is 3 only when it is known that it can be written.*
- `category` is `Extended` in what TestComplete adds, as `wText`, `.NET` in what the program has, and `Private` and `Protected`; what any window has goes without it. The properties go by their names, and the private ones, after all the others.
- A value of several lines is in hexadecimal, in UTF-16, and says so with `isBinary="True"` before it.
- `selected` is whether it is compared. Only `True` has been seen, because what is not chosen is not written; *a box that is unticked in Studio writes `False`*.
- That of version 11 is another format, of nodes, and is not read.

## Variables

`Variable` with `Name`, `Type`, `Local` and `Descr`, and a `DefValue` whose attribute depends on the type: `StrValue`, `IntValue`, `FloatValue`, `BoolValue`. An empty text has none. Those of a project and of a suite are the same, inside of `variables/data/Items`. With
`Local="True"` its value is kept in this computer, and not in the project.

- The older versions write a code as the type: `{8ECBD24A-6DA1-4476-A473-EE3A52F06A83}` is `DB Table`, with the same inside, `{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}`, a `Table` with its texts in hexadecimal, and `{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}`, a text in hexadecimal.
- **`Table`** has its rows in `DefValue`, with `RowCount` and `ColumnCount`: `Columns`, with `ColumnName0`, `ColumnName1`…, that may not be there, and a `Row` for each one, with `No`, `Cell0`, `Cell1`… One that is not a text has `Cell1Type` before it, with the type of COM: 3 a whole number, 2 one of 16 bits, 5 a decimal, 11 a true or a false, 8 a text, 1 a null and 0 nothing. A cell that is not there is an empty text. TestComplete does not read 6, 7 nor 20, an amount, a date and a whole number of 64 bits: they are shown as they are, and the log says it. They are read and not written.
- **`DB Table`** with a CSV file: `DefValue Kind="{CE6E0605-AE4F-45D5-8174-7C99555F214B}"`, with a `ConnectionInfo` that says its file, its separators and whether its first row has the names. The other places have another `Kind`:
  - `{94ACFE87-…}`, Excel: `FileName`, `Table`, that is the sheet with a `$` at its end, and `HasColumnNames`.
  - `{E41F84FB-…}`, a table of a database: `ConnectionString` and `Table`.
  - `{002E9C22-…}`, a query: `ConnectionString` and `Query`.
  - The user is in `Login`; how a password is kept is not known: a connection with something else is told and is not used, nor changed.
  - A new variable without anything chosen has an empty `DefValue`.
- **`Password`**: see `secrets.rs`. It is only kept out of sight, not safe.

## Events

A `.tcAX` has controls, that are groups of events. In the `config` of each one there is an `eventInfo` for each event and, after them, a `handlerInfo` for each one that is answered, with the moniker in `handlerMoniker`. The identifiers of the events are those of the type library of
TestComplete, and are in `events.rs`.

## The log

A folder for each run. `Description.tcLog` says when and how it went, `RootLogData.dat` has the tree of what ran, and there is a file for each test. They are nodes and properties (`Node`, `Prp`), with the dates as days since 1899-12-30. In a message, `type` is 0 a message, 1 an
event, 2 a warning, 3 an error, 4 a picture, 5 a file or a link, 6 a log inside of this one, and 7 a checkpoint; `owner id` is the folder where it is; `link` is the file of a `Log.File`, that is in the same folder, or an address.
