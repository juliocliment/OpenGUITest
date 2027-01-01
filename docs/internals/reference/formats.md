# Reference: formats

The library that both programs share: how the files of TestComplete are, to read them and to change them.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## apps.rs

Programs that a project opens (`.tcTAs`): `TestedApps.X`. As in the other lists, whole lines move and a
value changes only its text.

- `const NAME: usize`: Positions of the values of a program.
- `const PROGRAM: usize`
- `const FOLDER: usize`
- `const PARAMETERS: usize`
- `const WORK_FOLDER: usize`
- `const COUNT: usize`
- `const SIMPLE: &str`: The way to open a program that does nothing else.
- `fn launched(app: Node) -> bool`: Whether `TestedApps.RunAll` opens it.
- `fn mode(app: Node) -> String`: The way to open it that is chosen: `Simple`, `RunAs`, `Debug` or `Profile`.
- `fn fields(app: Node, offset: usize) -> Option<Vec<Field>>`: Values of a program that can be changed: name, file, folder, parameters, working folder and times. Users and passwords are not read.
- `fn whole(fields: &[Field]) -> Field`: Folder and file of a program together, as people write a path. TestComplete keeps them apart.
- `fn set_whole(fields: &[Field], path: &str) -> P<Vec<Edit>>`: Another path for a program, written by hand.
- `fn check_name(taken: &[&str], name: &str) -> P<()>`: Whether a program of the list can be called so.
- `fn add(doc: &Doc, name: &str, program: &str, folder: &str, id: &str) -> P<Vec<Edit>>`: A program at the end of the list, as TestComplete writes it.
- `fn duplicate(doc: &Doc, index: usize, name: &str, id: &str) -> P<Vec<Edit>>`: The same program again, below, with another name.
- `fn remove(doc: &Doc, index: usize) -> P<Vec<Edit>>`
- `type Root<'a> = Option<(&'a str, &'a Path)>`: An environment variable with a folder.
- `fn expanded(text: &str, root: Root) -> String`: A text with its environment variables. Those that Windows does not know stay as they are written.
- `fn undefined(text: &str) -> Vec<String>`: The variables that a path or some parameters name and Windows does not have, once each. In `100%` or in the `%1 %2` of a script there is none.
- `fn used_variable<'a>(folders: impl Iterator<Item = &'a str>) -> Option<(String, PathBuf)>`: The variable with which the folders of other programs are written, if Windows knows it: the first one.
- `fn written(program: &Path, root: Root) -> (String, String)`: File name and folder of a program, as they are written: from that variable when it is inside.
- `const KNOWN: [&str; 11]`: Those that Windows always has, from the most particular one. `ProgramFiles` and `CommonProgramFiles` are not here: they are one folder for the programs of 32 bits, as TestComplete may be, and another one for those of 64.
- `fn folder_variables(others: impl IntoIterator<Item = String>) -> Vec<(String, PathBuf)>`: The variables that mean a folder, of those names and `KNOWN`, as Windows has them now. Those of a whole drive or of temporary files say nothing of a program.
- `fn shortened(program: &Path, variables: &[(String, PathBuf)]) -> Option<(String, String)>`: File name and folder of a program from the variable that says the most of its path, when it is inside of some.
- `fn fixed(folder: &str) -> bool`: Whether a folder says its drive, and so it is only that of this computer.
- `fn placed(list: &Path, folder: &str, root: Root) -> String`: A folder of a program. One that does not say its drive begins where the list of programs is.
- `fn located(list: &Path, home: Option<&Path>, folder: &str, program: &str, root: Root) -> PathBuf`: The program that a folder and a file name mean, in the list of a file. As TestComplete does, one that is not there is looked for from the folder of the project, `home`.
- `fn written_near(list: &Path, home: &Path, program: &Path, root: Root) -> (String, String)`: The same as `written`, but from the list when the program is in the folder of the project: it can be taken to another place.

## around.rs

What there is around a suite. Nobody says where the suites are: it is found out from the one that is open, looking in its folder and, at
most, in the two above, while there is something there that has to do with it.

- `struct Found`: The suites and the projects that there are in some place.
- `fn home(file: &Path) -> PathBuf`: The folder that has a suite, or a project, and what goes with it.
- `fn around(file: &Path) -> Found`: The suites and the projects around a suite or a project.
- `fn suites_from(folder: &Path) -> Vec<PathBuf>`: The suites around a folder, for who is in it.

## code.rs

Steps as lines of a script, in the language of a project: what is recorded with a script open. Only the steps that a line of code says the same as; the others
are an error, and never something that only looks like them.

- `const CONDITIONS: [&str; 8]`: The conditions of a property check, by their number.
- `fn braces(l: Option<Language>) -> bool`: JavaScript and the three that are JScript.
- `fn text(l: Option<Language>, t: &str) -> String`: A text, also one of several lines.
- `fn truth(l: Option<Language>, yes: bool) -> &'static str`
- `fn value(l: Option<Language>, f: &Field) -> P<String>`
- `fn call(l: Option<Language>, of: &str, method: &str, args: &[String]) -> String`: A call that is a line of its own.
- `fn of_xml(l: Option<Language>, xml: &str) -> P<Vec<String>>`: The lines of a step that is written as in the file of a test.
- `fn free_name(taken: &[String]) -> String`: A name for a new routine that no other one has: `Test1`, as TestComplete calls the first one.
- `fn lines(l: Option<Language>, s: &Step) -> P<Vec<String>>`: The lines of a step, without what is around them.
- `fn comment(l: Option<Language>, text: &str) -> Vec<String>`: A comment, that may have several lines.
- `fn routine(l: Option<Language>, name: &str, lines: &[String], end: &str) -> String`: A routine without parameters with those lines, to go at the end of a script.

## complete.rs

What can be typed at a place of a script: names of the map, routines, things of the project and what TestComplete has.

- `enum Kind`
- `struct Offer`
- `struct Names`: What there is in the project, for all its scripts.
- `struct Own`: What a test has, for the code of its steps.
- `struct Offers`: What can go at a place, and where the word that is being typed begins: it is what an offer replaces.
- `fn control_at(names: &Names, path: &Path, text: &str, at: usize) -> Option<String>`: The control of the map whose members would go at a place of a script: `Aliases.APP.Form` in `Aliases.APP.Form.Cl`, or in `x.` when it was given that.
- `fn at(names: &Names, unit: &str, text: &str, at: usize, asked: bool) -> Option<Offers>`: A script of DelphiScript, or the code of a step.
- `fn at_in(names: &Names, path: &Path, unit: &str, text: &str, at: usize, asked: bool) -> Option<Offers>`: `path` says the language. `asked`: also without having typed anything, and what has the word in the middle. Without it, a word that is already whole offers nothing.

## convert/map.rs

The maps of names until TestComplete 11: the objects had numbers in place of the values of their properties, that were apart, in a `Storage`. The later ones have them inside.
They are made as those of TestComplete 15, with the same information.

TestComplete 15.86 leaves these maps as they are when it converts a suite, so there is nothing to compare the result with, and it is said.

- `fn oldest(root: Old, _: &mut dyn FnMut() -> String) -> P<El>`: One in `<Nodes>`, of TestComplete 7 or 8.
- `fn numbered(text: &str) -> P<Option<Made>>`: One of TestComplete 9 to 11: version 4, already in `<Root>`, with the lists numbered. Nothing, when it is of a later one.

## convert/steps.rs

The keyword tests of TestComplete 7 and 8, that were also `<Nodes>`: the same as now with the names in small letters, and the lists numbered.

- `fn test(root: Old, id: &mut dyn FnMut() -> String) -> P<El>`: A whole test. One with something that is not known is not converted: its steps would do another thing, and nobody would see it.

## convert.rs

Suites of older versions in the format of now, that of TestComplete 15: those of TestComplete 11 or earlier, `<Nodes version="1">`, that cannot be read without this, and
those of 12 and 14, `<Root version="12.0">`, that are only brought up to date. They are never changed where they are: everything goes to a folder of its own, and
what is old is written there again.

The rule of never writing an XML from a tree is for the files that are changed, where what is not understood has to stay. Here a new file is made from one in another
format, so nothing of its text can stay: what does not get to the new one is counted and said (see [`Report::lost`]).

How each file ends was measured with TestComplete 15.86, that converts a suite when it opens and saves it.

- `struct Report`: What has been done. The files are as they are inside the folder of the suite.

**`Report`**

- `fn whole(&self) -> bool`: Whether the copy has everything that the suite names, in the new format, and does not use the original.
- `fn told(&self) -> Vec<(String, Vec<String>)>`: What there is to say, by parts: the title of each one and its lines.

**In the file**

- `struct Made`: What a file becomes: its new text, and what is not in it.
- `fn convert(from: &Path, to: &Path, id: &mut dyn FnMut() -> String) -> P<Report>`: Copies the folder of a suite or a project to another one, that is new or empty, with its old files converted.
- `fn is_old_file(path: &Path) -> bool`: Whether a file is of those that are converted.
- `fn suite_of(project: &Path) -> Option<PathBuf>`: The suite that has an old project, in its folder or in one of the two above.
- `fn file(path: &Path, text: &str, id: &mut dyn FnMut() -> String) -> P<Option<Made>>`: The new text of a file, by its extension; nothing when it is already right. The error is why it has to stay as it is.

## create.rs

New projects and suites. A project is made from another one: its settings, its name mapping, its scripts and its
programs, without its tests nor its tables. The first one of all is empty, with the form that TestComplete 15 gives to its files.

- `fn valid_file_name(name: &str) -> P<&str>`: A name that a file of Windows can have.
- `fn project(from: &Path, folder: &Path, name: &str, text: &dyn Fn(&Path) -> P<String>, id: &mut dyn FnMut() -> String) -> P<Vec<(PathBuf, String)>>`: Files of a new project like `from`, in a folder that does not exist yet: the project is the first one. `text` gives what a file has now.
- `fn map(id: &mut dyn FnMut() -> String) -> String`: Text of an empty map of names.
- `fn programs(key: &str) -> String`: Text of a list of programs without any, with the key that it has in its project.
- `fn blank_project(folder: &Path, name: &str, id: &mut dyn FnMut() -> String) -> Vec<(PathBuf, String)>`: Files of an empty project in a folder: the project is the first one. It has where to put its tests, its scripts, its map of names, its programs and its tables.
- `fn blank_suite(id: &mut dyn FnMut() -> String) -> String`: Text of a suite without projects.
- `fn suite(from: &Path, text: String, id: &mut dyn FnMut() -> String) -> P<String>`: Text of a new suite without projects, with the form of another one.

## dbtable.rs

The rows of a database that `Database Table Checkpoint` compares with (`.tcDB`, `DBTables.X`). Each one is a `.tcBTable`, that says nothing, and its data are next to it, in another file with
the same name and `.dbt` after it: where they come from, which columns and rows there were and which columns tell one row from another.

- `struct DbTable`
- `struct Column`
- `struct Cell`: What there was in a place, as it is written.
- `enum Sort`

**`Sort`**

- `fn name(self) -> &'static str`: As TestComplete calls it in its messages.

**In the file**

- `fn data(table: &Path) -> PathBuf`: The file with the data of one.
- `fn new_table() -> &'static str`: What goes in the `.tcBTable`.

**`DbTable`**

- `fn open(table: &Path) -> Result<DbTable, String>`: That of a file of the project.
- `fn read(text: &str) -> Result<DbTable, String>`
- `fn written(&self) -> String`: As TestComplete writes it.
- `fn renewed(&self, columns: &[String], rows: &[Vec<Cell>]) -> DbTable`: The same one with other data: the columns that are looked at, the keys and how many rows, as they were, when there are still some of them.
- `fn differences(&self, columns: &[String], rows: &[Vec<Cell>]) -> Vec<String>`: In what other data are not the same, as TestComplete says it. With key columns each row is looked for by them; a row that is only in the database is not said then.

**`Cell`**

- `fn same(&self, other: &Cell) -> bool`: Numbers are compared as such: a database may give the same one in another type.
- `fn shown(&self) -> String`: As it is said: decimals with a comma, and a date as it is written here.

## describe.rs

Steps told in Spanish, but for the instructions: `If`, `While`, `SetText`... are said as in TestComplete. Only by what each operation means: nothing here knows a particular test.

- `enum Part`: A piece of a sentence, so that the window can give each one its look.
- `enum Category`
- `fn category(kind: &Kind) -> Category`
- `fn plain(parts: &[Part]) -> String`
- `fn nothing(s: &Step, f: &Field) -> &'static str`: What an action does with a value that is empty: in a list it is the item without text, and not the first one.
- `fn logged(written: &str) -> Option<String>`: What an action of a log says, as its step is told: `Aliases.Shop.Main.drink.ClickItem(Latte)`. Nothing when it is not one of the usual ones, or cannot be told without losing something: then it stays as it is written.
- `const OPERATORS: [&str; 16]`: Codes of `cmpEqual`, `cmpNotEqual`..., for the checks of a property (`Condition`).
- `const CHECK_SIGNS: [&str; 16]`: The same ones, as they are written.
- `const SIGNS: [&str; 6]`: Those of an `If` and of a `While`, that are numbered in another way.
- `const COMPARISONS: [&str; 6]`: Codes of the comparisons of an "if" or a "while" (`Operator`). **They are not those of the checks**: 3 and 4 are the other way round, as the conditions of the suites show (`aqString.Find(...)` 3 `0`, `i` 4 `30`).
- `fn step(s: &Step) -> Vec<Part>`
- `struct Columns`: A step in columns, as TestComplete shows it.
- `fn columns(s: &Step) -> Columns`
- `fn label(s: &Step, f: &Field) -> String`: Name of a value in the panel of the step.
- `fn format_name(f: Format) -> &'static str`

## edit.rs

Changes of structure: whole steps, variables and parameters.

TestComplete writes each element in its own lines, indented with tabs, so everything here moves whole
lines. An element without contents is never written with an opening and a closing tag, and a step
without steps inside has no `Children`.

- `struct Steps`: Consecutive steps with the same parent. Also entries of a list of tests.

**`Steps`**

- `fn one(path: &[usize]) -> Option<Steps>`
- `fn after_moving(&self, parent: &[usize], index: usize) -> Steps`: Where they end up when they move to a place given as it is before.
- `fn contain(&self, path: &[usize]) -> bool`: Whether a place is one of these steps or inside them.

**In the file**

- `fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>>`
- `fn elements<'a, 'b>(n: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>>`
- `struct Lines<'a>`: Text of a file with the positions of its lines.

**`Lines<'_>`**

- `fn of(&self, n: Node) -> Range<usize>`: Whole lines of an element, with its indentation and its last line break.
- `fn start(&self, at: usize) -> usize`
- `fn end(&self, at: usize) -> usize`
- `fn depth(&self, n: Node) -> usize`
- `fn closing(&self, n: Node) -> usize`: Start of the line with the closing tag.

**In the file**

- `fn read<T>(doc: &Doc, f: impl FnOnce(Node, &Lines) -> P<T>) -> P<T>`
- `fn indented(fragment: &str, depth: usize, new_line: &str) -> String`: Lines of a fragment at another depth and with the line breaks of the file.
- `fn replace(doc: &Doc, path: &[usize], fresh: &str) -> P<Vec<Edit>>`: Another kind of step in the place of one, all at once. `fresh` is as it begins: it takes the steps that the other had inside, whether it was disabled, how long it waits for its object and, among those that only say something, what they said.
- `fn group(doc: &Doc, steps: &Steps, name: &str) -> P<Vec<Edit>>`: Puts some steps inside a new group with this name, where they are.
- `fn wrap(doc: &Doc, steps: &Steps, container: &str) -> P<Vec<Edit>>`: The same inside of any other step that can have them, that comes without any.
- `fn ungroup(doc: &Doc, path: &[usize]) -> P<(Vec<Edit>, usize)>`: Takes a group out and leaves what it had in its place: disabled, if the group was. Returns also how many steps there were.
- `fn holds(kind: &Kind) -> bool`: Whether a kind of step can have others inside.
- `fn set_method(doc: &Doc, path: &[usize], fresh: &str) -> P<Vec<Edit>>`: Another operation for a step: on the same object, or another routine, test or kind of message. `fresh` is a new step that does it: what both take stays as it was, like the point of a click, and so do the description that someone wrote, the wait and whether it is disabled.
- `fn set_routine(doc: &Doc, path: &[usize], routine: &str) -> P<Vec<Edit>>`: Another routine of the same script for a step that runs one.
- `fn copy(doc: &Doc, steps: &Steps) -> P<String>`: The steps as text, without indentation: what goes to the clipboard.
- `fn count(fragment: &str) -> P<usize>`: Number of steps in a text of the clipboard; an error when it is something else.
- `fn insert(doc: &Doc, parent: &[usize], index: usize, fragment: &str) -> P<Vec<Edit>>`: Puts steps before the one at `index`, or at the end.
- `fn remove(doc: &Doc, steps: &Steps) -> P<Vec<Edit>>`
- `fn relocate(doc: &Doc, steps: &Steps, parent: &[usize], index: usize) -> P<(Vec<Edit>, Steps)>`: Takes steps to another place, given as it is before moving them. Returns also where they end up.
- `fn set_disabled(doc: &Doc, steps: &Steps, disabled: bool) -> P<Vec<Edit>>`
- `fn set_wait(doc: &Doc, path: &[usize], ms: &str) -> P<Vec<Edit>>`: Milliseconds to wait for the object of a step; without them, those of the project.
- `fn set_check(doc: &Doc, path: &[usize], check: ObjectCheck) -> P<Vec<Edit>>`: What "if the object…" looks at. Without the attribute, whether it exists.
- `fn add_comparison(doc: &Doc, path: &[usize]) -> P<Vec<Edit>>`: Adds a comparison to the condition of a step.
- `fn add_argument(doc: &Doc, path: &[usize], name: &str) -> P<Vec<Edit>>`: Another value for a step that can have as many as it wants: a header of a request, a column of a row.
- `fn remove_argument(doc: &Doc, path: &[usize], name: &str) -> P<Vec<Edit>>`
- `fn remove_comparison(doc: &Doc, path: &[usize], index: usize) -> P<Vec<Edit>>`: Takes a comparison out of a condition, by its position among those of the first level.
- `fn dedented(text: &str, depth: usize) -> String`
- `enum Type`: Kinds of variables and parameters that can be created.

**`Type`**

- `const ALL: [Type; 4]`

**In the file**

- `fn add_variable(doc: &Doc, name: &str, kind: Type, id: &str) -> P<Vec<Edit>>`
- `fn copied_variable(doc: &Doc, index: usize, name: &str) -> P<String>`: A variable of a file as it is written there, with another name: to have it in another file too.
- `fn put_copied(doc: &Doc, name: &str, variable: &str, id: &str) -> P<Vec<Edit>>`: Puts one that `copied_variable` gives.
- `fn add_data(doc: &Doc, name: &str, data: &Data, id: &str) -> P<Vec<Edit>>`: Another one, that goes through the rows of a file or of a database.
- `fn set_data(doc: &Doc, index: usize, data: &Data) -> P<Vec<Edit>>`: Another place for the rows of one that already is.
- `fn set_rows(doc: &Doc, index: usize, columns: &[(Option<usize>, String)], rows: &[(Option<usize>, Vec<Cell>)]) -> P<Vec<Edit>>`: Other columns and rows for a variable that has them inside. Each column and each row says which one it was, if it was there: what has not changed stays as it is written, also a cell of a type that is not known here.
- `fn remove_variable(doc: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn add_parameter(doc: &Doc, name: &str, kind: Type) -> P<Vec<Edit>>`
- `fn remove_parameter(doc: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn rename_declared(doc: &Doc, variable: bool, index: usize, name: &str) -> P<Vec<Edit>>`: Another name for a variable or a parameter, only where it is declared.
- `fn retype_parameter(doc: &Doc, index: usize, kind: Type, old: &str) -> P<Vec<Edit>>`: Another kind for a parameter. `old` is the value that it has now.
- `fn retype_variable(doc: &Doc, index: usize, kind: Type, old: &str) -> P<Vec<Edit>>`
- `fn swap_declared(doc: &Doc, variable: bool, index: usize) -> P<Vec<Edit>>`: Changes a variable or a parameter with the one after it.
- `fn rename_argument(doc: &Doc, names: &[String], old: &str, new: &str) -> P<Vec<Edit>>`: Another name for a parameter where a test gives it a value to another one. `names` are those of the test called.
- `fn add_item_parameter(project: &Doc, key: &str, name: &str, kind: Type) -> P<Vec<Edit>>`: The lists of tests repeat the parameters of each test: what a new one needs in a project.
- `fn remove_item_parameter(project: &Doc, key: &str, name: &str) -> P<Vec<Edit>>`
- `fn rename_item_parameter(project: &Doc, key: &str, old: &str, new: &str) -> P<Vec<Edit>>`
- `fn retype_item_parameter(project: &Doc, key: &str, name: &str, kind: Type) -> P<Vec<Edit>>`: Another kind for a parameter in what the projects run, with the same value when it can be.
- `fn swap_item_parameters(project: &Doc, key: &str, first: &str, second: &str) -> P<Vec<Edit>>`: Keeps the order of the test: `first` goes after `second`, when they are together.

## events.rs

Events of a project (`.tcAX`): what happens while it runs, and the test or the routine that answers it.

- `struct Known`: An event of TestComplete, as its type library says it.
- `const EVENTS: [Known; 18]`
- `fn find(name: &str) -> Option<&'static Known>`
- `struct Handler`: What answers an event.
- `struct Control`: A group of events: each one has a name, that its handlers receive in `Sender`.
- `fn of(doc: &Doc) -> Vec<Control>`
- `fn names(controls: &[Control]) -> Vec<String>`: Each event once, though several controls have it.
- `fn control_of(doc: &Doc, event: &str) -> String`: Name of the control where an event would be answered: the one that has it, or the first one.
- `fn add(doc: &Doc, events: &[&str], made: &str, id: &mut dyn FnMut() -> String) -> P<Vec<Edit>>`: Puts events, that nothing answers yet, in the first control. Those that are already there are left as they are. `made` is as in `answer`.
- `fn remove(doc: &Doc, event: &str) -> P<Vec<Edit>>`: Takes an event out, with what answers it.
- `fn answer(doc: &Doc, event: &str, by: Option<(&str, &str)>, made: &str, id: &mut dyn FnMut() -> String) -> P<Vec<Edit>>`: A test or a routine for an event, instead of the one that it had; nothing takes it away. What the control needs is added: `made` says when, as `27/12/2026 14:23:35`.
- `fn rename_test(doc: &Doc, key: &str, new: &str) -> Vec<Edit>`: Another name for a test in what it answers.
- `fn routine(control: &str, event: &Known) -> (String, String)`: How the routine that answers an event begins: `procedure GeneralEvents_OnLogError(Sender; LogParams);`.
- `fn new_list(key: &str) -> String`: A new list, with nothing yet, for a project where it has this key.

## gherkin.rs

Scenarios written in Gherkin, the `.feature` files of `Scenarios`, and which function of a script answers each step.

As TestComplete reads them: `Rule` is only a line of the description, and what comes after a step in its line is a part of it, also a `#`.

- `struct Feature`
- `struct Scenario`
- `struct Examples`
- `enum Sort`: What a step is: `And` and `But` are what the one before them is, and `*` fits all.
- `struct Step`

**`Step`**

- `fn rows(&self) -> Option<Vec<Vec<String>>>`: The rows of its table, for a script: what is between quotes goes without them.
- `fn written(&self) -> String`: As it is in the file.

**In the file**

- `struct Run`: One of the times that a scenario runs.

**`Feature`**

- `fn read(text: &str) -> Result<Feature, String>`: Its problems say the line.
- `fn open(path: &std::path::Path) -> Result<Feature, String>`
- `fn tags_of(&self, scenario: &Scenario) -> Vec<String>`: The tags with which a scenario can be chosen: its own ones, those of the feature and those of its examples. As in the other tests, without their `@`.
- `fn fits(&self, scenario: &Scenario, wanted: &crate::tags::Wanted) -> bool`: Whether a scenario is chosen by its tags: with all of them together, also those of its examples. Then only the tables whose own tags fit run, see `runs`.
- `fn runs(&self, scenario: &Scenario, wanted: &dyn Fn(&[String]) -> bool) -> Vec<Run>`: The times that a scenario runs, with the steps of the background. `wanted` says, by all the tags that it has, whether a table of examples does.

**In the file**

- `enum Given`: Something that a step gives to its function.
- `fn given(text: &str) -> Given`: A value of a step: a number when it is one, and a text without its quotes otherwise.
- `struct Pattern`: The text with which a function says which steps are its own.

**`Pattern`**

- `fn new(text: &str) -> Pattern`
- `fn wrong(&self) -> bool`: It is not a right expression.
- `fn fits(&self, text: &str) -> Option<Vec<Given>>`: The values that a step has for the function, when it is one of its steps.

**In the file**

- `enum Answers`: What a function answers: the steps of a sort, or something that happens.
- `const ANSWERS: &[(&str, Answers)]`
- `fn begins(line: &str) -> bool`: Whether a line of a script begins a function that answers steps: `Given("..."`, or `@given("..."`.
- `fn in_comments(text: &str) -> Vec<(Answers, String, String)>`: The word that VBScript has in a comment above a routine: `'[Given the form is open]`. With the name of the routine.
- `fn of_entry(moniker: &str) -> Option<(&str, Option<&str>)>`: What an entry of the plan runs, when it is of scenarios: `Feature|*` or `Feature|Name of the scenario`.
- `fn listed(list: &std::path::Path, text: &str) -> Result<Vec<(String, std::path::PathBuf)>, String>`: The features of a `.tcTestCases`, with their names.
- `struct Written`: A function of a script that answers something, as it is written.
- `fn written(language: Language, text: &str) -> Vec<Written>`: Those of a script, without running it: only the ones whose text is written where they are.
- `struct Unanswered`: A step that nobody answers, or that several functions do.
- `struct Functions(Vec<(Sort, Pattern)>)`: The functions of the steps, ready to be asked for many features: making their expressions is what takes the time.

**`Functions`**

- `fn new(functions: &[(String, Written)]) -> Functions`: They go with their unit.
- `fn unanswered(&self, feature: &Feature) -> Vec<Unanswered>`: The steps of a feature that have no function, or more than one.

**In the file**

- `fn unanswered(functions: &[(String, Written)], feature: &Feature) -> Vec<Unanswered>`: The same, of only one feature.
- `fn pattern_of(step: &str) -> String`: The text with which a function would answer a step: its values are `{arg}`.
- `fn skeleton(language: Language, steps: &[&Step], end: &str) -> String`: The functions for some steps, that only say that they are not done yet, as TestComplete writes them.
- `fn keyword_of(words: &str, line: &str) -> Option<(usize, bool)>`: The sort of the words of a line, to colour it: how long its keyword is, and whether it is a step.
- `fn language_of(text: &str) -> &'static str`: The language that a file says.
- `fn new_feature(name: &str) -> String`: A file with nothing done yet.
- `const EMPTY_LIST: &str`
- `fn add(list: &Doc, file: &Path) -> Result<Vec<Edit>, String>`: Puts a file in the list.
- `fn remove(list: &Doc, index: usize) -> Result<Vec<Edit>, String>`: Takes one out of it, by its place.

## healed.rs

A control of the name mapping that has been replaced with one that is like it: what the runner says of it in the log, and what the editor reads there to take the
change to the map.

- `struct Healed`: Where the object is in the map, by its real names from its program; by what it was looked for, and what the other one has.

**`Healed`**

- `fn said(&self) -> String`: The details of its warning.
- `fn read(text: &str) -> Option<Healed>`: From a message of the log, with its details.

## images.rs

`Image Repository`: sets of pictures of controls, to look for them on the screen. `ImageRepository.tcIR` lists the sets, `.tcIRIS`, and each one says its items: the
file of each picture, which part of it is the control and how much it may change. As TestComplete 15.86 writes them.

- `struct Look`: A picture of a control.
- `struct Item`: A control, with all the looks that it may have.
- `fn sets(doc: &Doc) -> Vec<(String, PathBuf)>`: The sets of a repository, with their names.
- `fn items(doc: &Doc) -> Vec<Item>`: The controls of a set.
- `fn new_repository(key: &str) -> String`: A repository without sets. Its key is that of its place in the project.
- `fn new_set(key: &str, name: &str) -> String`: A set without controls. Its key is that of its place in the repository.
- `fn add_set(repository: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`
- `fn remove_set(repository: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn add_look(set: &Doc, index: usize, file: &Path, area: [usize; 4]) -> P<Vec<Edit>>`: Another picture of a control, after those that it has: any of them is it.
- `fn remove_look(set: &Doc, index: usize, look: usize, composite: bool) -> P<Vec<Edit>>`: Takes one of the pictures of a control out. The last one goes with it: a control without any is not found. `composite` says whether the first one that stays is only a part of its picture: it is said of all of them.
- `fn add(set: &Doc, name: &str, id: &str, file: &Path, size: (usize, usize), area: [usize; 4]) -> P<Vec<Edit>>`: A control at the end of a set. `file` is its picture, of a size, and the area the part that is looked for.
- `fn remove(set: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn rename(set: &Doc, index: usize, name: &str) -> P<Vec<Edit>>`
- `fn tolerate(set: &Doc, index: usize, look: usize, pixels: i64, colour: i64) -> P<Vec<Edit>>`: How many pixels of one of its pictures may be different, and how much each colour of the others.
- `fn choose(set: &Doc, index: usize, look: usize, size: (usize, usize), area: [usize; 4]) -> P<Vec<Edit>>`: Another part of one of its pictures, as if it had just been added with it.
- `fn rename_in_test(test: &Doc, set: &str, old: &str, new: &str) -> P<Vec<Edit>>`: The steps of a test that use a control, with its new name.

## ini.rs

Settings of the two programs: `key=value` by sections, written by hand and by the programs. A change only touches the
lines of its key: the comments and the rest stay as they are.

- `fn place(folder: &Path, program: &str) -> PathBuf`: Where the settings of a program are, from its folder: in `conf`, with its name.
- `fn example(file: &Path) -> PathBuf`: The one that comes with the program, with every setting explained: a new version changes it, and never that of who uses it.
- `fn begun(file: &Path) -> String`: What a change begins with: what the file has or, while there is none, the example.
- `fn write(file: &Path, text: &str) -> std::io::Result<()>`: Writes them, with their folder when it is not there yet.
- `fn with(text: &str, section: &str, key: &str, values: &[String]) -> String`: Text with those values for a key, one in each line, or without it when there are none. They take the place of the ones it has; if it has none, they go at the end of the section, which is made when it is not there.
- `fn values(text: &str) -> impl Iterator<Item = (String, String, &str)>`: Lines with a key and a value: section, key and value, the first two in lower case.

## invent.rs

Data that are made up, to feed a test: rows with a kind of value in each column. The same seed gives the same ones, in any computer.

- `enum Sort`: What a column has.

**`Sort`**

- `const ALL: [Sort; 11]`
- `fn has_limits(self) -> bool`: Whether it goes from a value to another one.
- `fn usual(self) -> (&'static str, &'static str, &'static str)`: What it has at first: from, to and its text.

**In the file**

- `struct Column`

**`Column`**

- `fn new(name: &str, sort: Sort) -> Column`

**In the file**

- `fn rows(columns: &[Column], count: usize, seed: u64) -> Result<Vec<Vec<String>>, String>`: The rows, or what is wrong in a column. Those of a person go together: the address of a row is made with its names.
- `fn csv(columns: &[Column], rows: &[Vec<String>]) -> String`: As a CSV with the names of the columns, as `rows::fields` reads it.

## kept.rs

The values that the persistent variables keep from one run to the next one. TestComplete has them apart from the project and from the suite, in
`Shop.mds.tcLS` and `Shop.pjs.tcLS`, next to them, that are of each computer.

- `enum Kept`: What one of them keeps. There are no dates nor tables.
- `fn file_of(own: &Path) -> PathBuf`: Where the values of a project or of a suite are.
- `fn read(text: &str) -> Vec<(String, Option<Kept>)>`: Their names and what they keep, in their order; nothing for one without a value, as the temporary ones. A file that is not right has none.
- `fn written(text: Option<&str>, suite: bool, list: &[(String, Option<Kept>)]) -> String`: The file with other values: all the variables, in the order of their list. Only that part of it changes; without a file that can be read, `text` is a new one. `suite`, it is of a suite and not of a project.

## keys.rs

Names of the keys in what `Keys` types: `[Tab]`, `[Enter]`, `[F5]`... TestComplete looks at their capitals.

- `fn typed(text: &str) -> (String, Vec<String>)`: What can be typed of a text, and what is said of each key that is left out for its capitals: for TestComplete `[TAB]` is not a key. It warns and goes on without it, and what comes next depends on that.
- `fn wrong_in_code(language: Option<Language>, code: &str) -> Vec<(usize, String)>`: The same in the calls to `Keys` of a script or an expression, with where each text is.

## keyword.rs

Keyword tests (`.tcKDTest`): their steps, and where each value that can be changed is in the file.

- `enum Format`: What a value is, which decides how it is checked and written.
- `enum Source`: Where a value comes from: what can be chosen for a parameter of a step.

**`Source`**

- `const ALL: [Source; 15]`

**In the file**

- `struct Column`: A column of a variable with data: `People.Name`, `Project.People.Name` or `ProjectSuite.People.Name`.

**`Column`**

- `fn read(text: &str) -> Option<Column>`: The name of a variable has no points; that of a column may have them.

**In the file**

- `struct Field`: A value of a step, and where it is.

**`Field`**

- `fn source(&self) -> Option<Source>`: Where the value comes from, when it can be another place.
- `fn assign(&self, source: Source, value: &str) -> Result<Vec<Edit>, String>`: The changes that take the value from another place. `value` is checked like any other.
- `fn only_variables(&self) -> bool`: Where a step leaves something: it can only be a variable, of one place or another.
- `fn sources(&self) -> Vec<Source>`: The places where the value can come from.
- `fn variable(&self) -> Option<String>`: Name of the variable that it uses: the whole of it, or one of its columns.
- `fn with_variable(&self, name: &str) -> String`: The same value when its variable has another name.
- `fn is_local(&self) -> bool`: A variable that is neither of the project nor of the suite.
- `fn editable(&self) -> bool`
- `fn set(&self, value: &str) -> Result<Vec<Edit>, String>`: The changes to the file that give it another value.
- `fn copied(&mut self, n: Node, offset: usize, attribute: &str, how: &'static str)`: Another attribute has to change with this one.
- `fn attribute(n: Node, offset: usize, attribute: &str, name: &str, format: Format) -> Option<Field>`: Value of an attribute that holds nothing else.
- `fn planned(n: Node, offset: usize) -> Option<Field>`: A parameter that the plan of a project gives to a test: its value, or the name of a variable of the project or of the suite.
- `fn missing(name: &str) -> Field`: A value that the file does not have: it is seen, but not changed.
- `fn to_edit(&self) -> String`: The value to be typed: line breaks as the text box writes them.
- `fn from_edit(&self, typed: &str) -> String`: Back from the text box, with the line breaks of the file.
- `fn shown(&self) -> String`: Name of the value when it has one (`skNoShift`), or the value.

**In the file**

- `fn check(format: Format, value: &str) -> Result<String, String>`: The value as it is written, or why it cannot be.
- `fn value_attributes(source: Source, value: &str) -> Result<String, String>`: The attributes of a value, as TestComplete writes them.
- `const COLOURS: [(u32, &str); 16]`: The colours that TestComplete offers for the log, in its order: blue, green and red of Windows, and the name.
- `enum ObjectCheck`
- `fn is_popup(menu: &str) -> bool`: Whether a menu, by the name that a step gives it, is one that a control opens over it, and not that of its window.
- `enum Kind`
- `enum Cond`: Condition of an "if" or a "while". The sides are positions in the fields of the step.
- `struct Step`

**`Step`**

- `fn field(&self, name: &str) -> Option<&Field>`
- `fn count(&self) -> usize`

**In the file**

- `const WHERE: &str`: How the fields of `Kind::FindObject` that say what is looked for begin.
- `const CAUGHT: [&str; 3]`: What a `Catch` leaves as the last result, as TestComplete numbers it. It is the description when it is not said.
- `struct Data`: Where a variable of the type `DB Table` takes its rows from.
- `enum Origin`: The four places where TestComplete can take the rows of a variable from.
- `struct Csv`: How a CSV file is written.
- `fn has_data(n: Node) -> bool`: Whether a variable takes its rows from somewhere else.
- `struct Inside`: The rows of a variable that has them in its own file. They are read and shown, and not changed.
- `enum Cell`: What one of its cells has.

**`Cell`**

- `fn shown(&self) -> String`: As it is seen.
- `fn with(&self, text: &str) -> Cell`: The same cell with another text: of the type that it had, when it can be, or a text.
- `fn written(&self, i: usize) -> String`: Its attributes in its row. An empty text is not written.

**In the file**

- `fn has_rows(n: Node) -> bool`: Whether a variable is a table, with its rows inside or from somewhere else.
- `fn inside_of(n: Node) -> Option<Inside>`
- `fn data_value(data: &Data) -> Result<String, String>`: The initial value of a variable with data, as TestComplete writes it. Without indentation.
- `struct Declared`: A parameter or a variable of the test.
- `struct KeywordTest`

**`KeywordTest`**

- `fn read(doc: &Doc) -> Result<KeywordTest, String>`
- `fn count(&self) -> usize`
- `fn uses(&self, name: &str, kind: &str) -> usize`: Steps that use a variable or a parameter of the test. `kind` is `Variables` or `Parameters`, as scripts call them.
- `fn step(&self, path: &[usize]) -> Option<&Step>`: The step at a path of positions.
- `fn visit<'a>(&'a self, f: &mut impl FnMut(&'a Step))`

**In the file**

- `fn variables(list: Node, offset: usize) -> Vec<Declared>`: Variables of a project or of a test, in their element of the file.

## lang.rs

```text
The language of the texts of the editor. In the code they are in English. Each of the others is a file of the folder `lang`, that goes
next to the program, such as `es.tsv`: in each line, the English text, a tab and its translation. What is not there is seen in English. The runner does not choose any, and speaks English.

- `t!("text")` is a text, and `tf!("{} of {name}", value; name = value)`, one with values inside. A translation may put them in
  another order, with `{0}` and `{1}`.

- `n!("text")` only marks one that is in a constant: whoever shows it uses `t!(CONSTANT)`.
- Two texts that are the same in English and not in other languages have a note at the end, that is not shown: `Open¦state`.
```

- `struct Language`
- `fn load(folder: &Path)`: Looks for the languages in the files `<code>.tsv` of a folder. Only the first time counts, before anything else of here.
- `fn all() -> &'static [Language]`: Those that can be chosen besides English.
- `fn choose(code: &str)`: Everything asked for from now on is in that language; in English, when there is no such one.
- `fn chosen() -> &'static str`
- `fn read(file: &str) -> impl Iterator<Item = (String, String)>`: The texts of a file, with what is written in them as `\n`.
- `fn tr(text: &str) -> &str`: A text in the chosen language. It may also be one that is not known until then, such as those that the runner says.
- `fn decimals(number: String) -> String`: A number that is already written with a point, with what the language has instead.
- `fn thousand() -> char`: What the language puts between the thousands.
- `fn fill(text: &str, list: &[&dyn Display], named: &[(&str, &dyn Display)]) -> String`: Puts the values in a text: `{}`, the next one; `{0}`, the one of that place; `{name}`, the one with that name. `{{` is a brace.

## languages.rs

The scripts that are not of DelphiScript: what language they have and their routines. Their code is for the engine of Windows, not for ours.

- `enum Language`
- `struct Foreign`: The code of a unit of another language.

**`Foreign`**

- `fn absent(&self) -> Vec<(usize, String)>`: What it uses of TestComplete that is not here, and in which line.

**`Language`**

- `fn engine(self) -> Language`: The one that runs it. That of `Foreign` and `Expr::Foreign` already is.
- `fn of(path: &Path) -> Option<Language>`: That of a file, by its extension. Nothing is DelphiScript, or one that is not known.
- `fn of_id(id: &str) -> Option<Language>`: That of the keyword tests, by the identifier that TestComplete writes in each step. Nothing is DelphiScript, or one that is not known.
- `fn id(language: Option<Language>) -> &'static str`: The identifier that TestComplete writes, in the steps and in the project.
- `fn blank(language: Option<Language>) -> &'static str`: A script to begin with: a routine that does nothing.
- `const ALL: [Option<Language>; 7]`: All the languages that there can be: those that TestComplete recommends go after its own one.
- `fn called(language: Option<Language>) -> &'static str`: The name of one of them, also of that of TestComplete.
- `fn ending(language: Option<Language>) -> &'static str`: How the names of its files end.
- `fn name(self) -> &'static str`: How Windows and TestComplete call it.

**In the file**

- `fn expression(language: Option<Language>, text: &str) -> Result<Expr, String>`: What a step calculates. The path to an object is the same in all of them, and the usual thing; the rest is for the engine.
- `fn assigns(language: Option<Language>, text: &str) -> bool`: Whether the code of a step gives a value to something. In Python and VBScript it is an expression for TestComplete.
- `fn snippet(language: Option<Language>, text: &str) -> Result<Vec<Stmt>, String>`: The code of a step.
- `fn unit(path: &Path, name: &str, text: &str) -> Result<Unit, String>`: A script, in the language that its file says. In the other ones only the engine knows whether the code is right.
- `fn places(path: &Path, text: &str) -> Vec<Place>`: Where the routines of a script of another language are.
- `fn bare(language: Language, text: &str) -> String`: The code with spaces where there are texts and comments, and the same lines. What is there is at the same place as in the text, also after a letter of several bytes.
- `fn texts(language: Language, text: &str) -> Vec<(Range<usize>, Piece)>`: Where the texts and the comments are.
- `fn code_inside(language: Language, before: &str, text: &str) -> Vec<Range<usize>>`: Where the code that a text has inside is: `${x}` in JavaScript, and `{x}` in an `f"…"` of Python. `before`, what there is before the text.
- `fn functions_of(language: Language) -> &'static str`
- `fn keywords(language: Language) -> impl Iterator<Item = &'static str>`
- `fn pieces(path: &Path, text: &str) -> Vec<(Range<usize>, Piece)>`: The coloured pieces of a script, in the language that its file says.
- `fn pieces_in(language: Option<Language>, text: &str) -> Vec<(Range<usize>, Piece)>`: The same of a code whose language is known, as that of a step.
- `struct Words<'a>`: The words of a script without its comments, to know what it names.

**`Words<'a>`**

- `fn of(path: &Path, text: &'a str) -> Words<'a>`
- `fn word(&self, i: usize) -> &'a str`
- `fn is_name(&self, i: usize) -> bool`
- `fn same(&self, a: &str, b: &str) -> bool`: Whether two names are the same: in JavaScript and Python another case is another name.
- `fn is_own(&self, w: &str) -> bool`: Whether a name is something of the script: it is given a value, or declared, as a parameter or as a variable.

**In the file**

- `fn absent(path: &Path, text: &str) -> Vec<(usize, String)>`: What a script uses of TestComplete that is not here: its line, and `Mobile` or `aqFile.OpenBinaryFile`. Only what is surely one of its objects: before a point, not after another one, and not something that the script calls so.
- `fn is_script(path: &Path) -> bool`: Whether a file is a script, of any language.
- `fn is_name(c: char) -> bool`
- `fn imported(bare: &str) -> Vec<&str>`: The same, each one where it is written.
- `fn quoted(language: Option<Language>, text: &str) -> String`: A text as code of a language; without one, of DelphiScript.

## lib.rs

What the runner and the editor share: how the files of TestComplete are, to read them and to change
them. It knows neither of them.

- `const NAME: &str`: Name of the product, for what it leaves in Windows: the pipe of the agent and the turn of the runs. The programs go without it.

## lists.rs

Changes in the lists: tests of a project (`.mds`), its keyword tests (`.tcKDT`) and projects of a suite
(`.pjs`). As in `edit.rs`, whole lines move. Here a list is always written, `<children />` when empty.

- `fn put(doc: &Doc, lines: &Lines, list: Node, index: usize, fragment: &str) -> Vec<Edit>`: Puts lines in a list before the element at `index`, or at the end.
- `fn take(doc: &Doc, lines: &Lines, list: Node, range: Range<usize>) -> P<Vec<Edit>>`
- `fn copy_items(doc: &Doc, items: &Steps) -> P<String>`: Entries as text, without indentation.
- `fn insert_items(doc: &Doc, parent: &[usize], index: usize, fragment: &str) -> P<Vec<Edit>>`
- `fn remove_items(doc: &Doc, items: &Steps) -> P<Vec<Edit>>`
- `fn remove_entries(doc: &Doc, paths: &[Vec<usize>]) -> P<Vec<Edit>>`: Takes several entries out at once, wherever they are.
- `fn move_items(doc: &Doc, items: &Steps, parent: &[usize], index: usize) -> P<(Vec<Edit>, Steps)>`: Takes entries to another place of the list. Returns also where they end up.
- `fn with_new_ids(items: &str, mut id: impl FnMut() -> String) -> String`: The same entries with other identifiers: two entries cannot share theirs.
- `fn new_group(name: &str, id: &str) -> String`
- `fn new_tagged(id: &str, text: &str) -> P<String>`: An entry that runs all the tests with some tags. Its name says them.
- `fn with_tags(doc: &Doc, path: &[usize], text: &str) -> P<Vec<Edit>>`: Other tags for one of them. If it was called as they were, it is called as the new ones.
- `fn new_scenario(id: &str, feature: &str, one: Option<&str>) -> String`: An entry that runs a keyword test, with its parameters at their defaults. An entry that runs a feature, or one of its scenarios.
- `fn new_routine(id: &str, script_key: &str, routine: &str) -> String`: An entry that runs a routine of a script, without parameters.
- `fn new_item(name: &str, id: &str, test_key: &str, declared: &[Declared]) -> String`
- `fn relative(from: &Path, to: &Path) -> String`: Way from a file to another one, with the bars of Windows.
- `fn add_file(list: &Doc, name: &str, key: &str, file: &Path) -> P<Vec<Edit>>`: Adds a file to those that a list knows: a keyword test, a script, a table or a project.
- `fn add_files(list: &Doc, files: &[Listed]) -> P<Vec<Edit>>`
- `fn add_stores(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts `Stores` in a project that does not have it.
- `fn add_apps(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts `TestedApps` in a project that does not have it.
- `fn add_events(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts `Events` in a project that does not have it.
- `fn add_scenarios(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts `Scenarios` in a project that does not have it.
- `fn add_images(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the image repository in a project that does not have it.
- `fn add_map(project: &Doc, key: &str, name: &str, file: &Path) -> P<Vec<Edit>>`: Puts a map of names in a project that does not have it.
- `fn add_tests_or_scripts(project: &Doc, tests: bool, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of keyword tests, or that of scripts, in a project that does not have it.
- `fn new_tests_or_scripts(tests: bool) -> String`: A new one, with nothing yet.
- `fn add_tables(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of tables in a `Stores` that does not have it.
- `fn add_regions(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of pictures in a `Stores` that does not have it.
- `fn add_files_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of files in a `Stores` that does not have it.
- `fn new_files_list() -> String`: A new list of files, with nothing yet.
- `fn add_xmls_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of XML documents in a `Stores` that does not have it.
- `fn add_databases_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: The same, of the rows of databases.
- `fn new_databases_list() -> String`
- `fn add_objects_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>>`: Puts the list of objects in a `Stores` that does not have it.
- `fn new_objects_list() -> String`: A new list of objects, with nothing yet.
- `fn new_xmls_list() -> String`: A new list of XML documents, with nothing yet.
- `fn new_regions() -> String`: A new list of pictures, with nothing yet.
- `fn new_stores() -> String`: A new `Stores`, with nothing yet.
- `fn new_tables() -> String`: A new list of tables, with nothing yet.
- `fn remove_file(list: &Doc, key: &str) -> P<Vec<Edit>>`: Takes a file out of a list by its key. The file itself stays.
- `fn move_project(suite: &Doc, from: usize, to: usize) -> P<Vec<Edit>>`
- `fn add_project(suite: &Doc, name: &str, key: &str, file: &Path) -> P<Vec<Edit>>`
- `fn remove_project(suite: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn new_test(mut id: impl FnMut() -> String) -> String`: Text of a keyword test without steps, as TestComplete writes one.
- `fn copy_test(original: &Doc, old: &str, new: &str, mut id: impl FnMut() -> String) -> P<String>`: Text of a copy of a keyword test: with its own identifiers, and naming itself by its new name.
- `fn valid_test_name(name: &str) -> P<&str>`: A test is called by its name from scripts: only letters without accents, digits and `_`.
- `fn valid_name<'a>(what: &str, name: &'a str) -> P<&'a str>`: The same for a script or a table: `what` is how it is called.

## mapping.rs

Adding controls to a name mapping, as TestComplete does by itself when a test uses one that it does not know: each
control by its class and its Delphi name, inside those that contain it, and an alias for each one.

- `struct Control`: A control as the program says it.
- `struct Mapped`: What has to change for a control to be in the map.

**`Control`**

- `fn plain_class(&self) -> &str`: What it is without what is only of .NET.
- `fn in_net(&self) -> Option<String>`: How a control with a name in .NET is reached from the one that contains it: `WinFormsObject('save')`.
- `fn in_java(&self) -> Option<String>`: How a control of Java is reached from the one that contains it: `JavaFXObject('save')`, `SwingObject('save')`, `SWTObject('Button', 'Save')`.

**In the file**

- `fn java_method(swing: bool, class: &str) -> &'static str`: How TestComplete reaches a control of a program of Java. With Swing, those of AWT are told apart by their class.
- `fn is_java(known: &[(String, String)], c: &Control) -> Option<bool>`: Whether these properties of a map are those of a control of Java. Nothing when it is not of Java.
- `fn is_known(known: &[(String, String)], c: &Control) -> bool`: Whether these properties of a map are those of a control.
- `struct Tree`: The controls of the program, one inside another.
- `fn arranged(mut windows: Vec<Tree>, windowed: &dyn Fn(&Control) -> bool) -> Vec<Tree>`: The controls as TestComplete puts them in the maps: those without a window of their own (labels, images, flat buttons) are not in what contains them, but directly in the form.
- `enum News`
- `struct Entry`: A control for which the map is not up to date.
- `fn programs(doc: &Doc) -> Vec<String>`: The processes of a map, from the one with more controls inside. The last ones are usually only passed by.
- `fn difference(old: &str, new: &str) -> Edit`: What changes from one text to another, in one piece.
- `fn add(doc: &Doc, program: &str, chain: &[Control], mut id: impl FnMut() -> String) -> P<Mapped>`: Finds what is missing for a control to be used in a test, given with its containers, the outermost first. `program` is the name of the process.
- `fn update(doc: &Doc, program: &str, tree: &[Tree], only: Option<&dyn Fn(&[usize]) -> bool>, mut id: impl FnMut() -> String) -> P<(Vec<Entry>, Vec<Edit>)>`: Compares the map with the controls that the program has now. Only the chosen ones change, or all of them. What the program does not have now stays: its window may not be open.
- `fn recognise(doc: &Doc, path: &[String], before: &[(String, String)], values: &[(String, String)]) -> P<Vec<Edit>>`: Another way to recognise an object, given by its real names from its program: the values of the properties that it already has. It has to be recognised yet as `before` says: otherwise somebody has changed it.
- `fn rename(doc: &Doc, alias: &str, new: &str) -> P<Vec<Edit>>`: Another name for an alias. The object that it stands for keeps its own.
- `fn set_criteria(doc: &Doc, alias: &str, values: &[(String, String)]) -> P<Vec<Edit>>`: Other properties to recognise the object of an alias. What is the same is not touched, and the new ones go at the end.
- `fn remove(doc: &Doc, gone: &HashSet<String>, named: &HashSet<String>) -> P<Vec<Edit>>`: Takes objects out of the map: those of `gone`, `aliases.app.form` in lower case, with everything inside them, and the real ones that only they stood for. `named` are the real ones that something uses by themselves, `sys.app.form`: those stay.

## members.rs

What the runner has of the objects of TestComplete, as its documentation writes it: the runner says with it what is missing, and the
editor what can be typed.

- `const HELPERS: &[(&str, &str)]`: The helpers whose members are all known here.
- `const OBJECTS: &[(&str, &str)]`: The other objects, with what is used of them. Those without anything have the names of something of the project, or are not known.
- `const GIVES: &[(&str, &str)]`: What the objects of a script give besides texts and numbers: `Process>Process`, a member and the name in `MADE` of what comes out of it. As it is known without running anything, only what is always the same: not what `Sys.OleObject` or a variable of the project have.
- `const MADE: &[(&str, &str)]`: The objects that others give, with what they have, written as in `GIVES`. `<Dataset` is all that another one has. The controls are apart: see `Control` in `given`.
- `fn all_of(object: &str) -> Vec<(&'static str, Option<&'static str>)>`: What an object has, by its name in `HELPERS`, `OBJECTS` or `MADE`: each member and, when it is known, what it gives.
- `fn given(object: &str, member: &str) -> Option<&'static str>`: What a member of an object gives, by its name in `MADE`.
- `const WIN32: &str`: What `Win32API` has: constants, functions and structures. How it is written is in its first line.
- `fn of_windows() -> impl Iterator<Item = &'static str>`: The names of `Win32API`, once each one.
- `fn fields_of(structure: &str) -> Vec<&'static str>`: The fields of a structure of `Win32API`, by any of its names.
- `const LACKING: [(&str, &str); 1]`: What is known to be missing of objects that are here: only this is said of them, because the rest may be a name of the project.
- `const ABSENT: [&str; 9]`: The objects of TestComplete that are not here at all.
- `const VARIABLES: &str`: Those of `Project.Variables` and `ProjectSuite.Variables`, besides the variables.
- `const CONTROLS: &[(&str, &str)]`: What TestComplete adds to each class of controls. Values are read with "get".
- `const CLASSES: &[(&[&str], &[&str], &str)]`: The classes of `CONTROLS` that go with a class of a program, by a part of its name, and what Delphi has in them. The first line that fits. A program may have classes of its own: when none fits, nothing is known.
- `fn of_class(class: &str) -> Option<Vec<&'static str>>`: What is known of the controls of a class, from the most to the least its own. Nothing when it is not known.
- `const OF_CONTROLS: &str`: Of any control, besides `CONTROLS`.
- `const FUNCTIONS: &str`: Functions and constants that are written alone.

## namemap.rs

Name mapping (`.tcNM`): the names a test can write and how each object is recognised.

The file has two trees: the real objects with their recognition properties, and the aliases, which
point to them and may skip levels.

- `struct Object`: An alias and the object it stands for.
- `struct Map`
- `fn criteria(n: Node) -> Vec<(String, String)>`
- `fn identifier(text: &str) -> String`: How TestComplete identifies a control that is seen through the accessibility of Windows: its text with each run of signs turned into one `_` (`Disco local (C:)` is `Disco_local_C_`).
- `fn component(criteria: &[(String, String)]) -> Option<&str>`: Name given in Delphi, whatever the property used to map the object.

**`Object`**

- `fn controls(&self) -> Option<Vec<(String, String)>>`: What contains it in the program and itself, as class and name, from its window. Nothing when some of it is not known.

**In the file**

- `fn names_in(text: &str) -> Vec<String>`: Names of the map that a text uses, `Aliases.APP.Form.Button`, each one once.

**`Map`**

- `fn load(path: &Path) -> Result<Map, String>`
- `fn read(doc: &Doc) -> Map`: The same, with what has not been saved yet.
- `fn has(&self, alias: &str) -> bool`
- `fn longest(&self, code: &str) -> Option<&Object>`: The object that a code begins with: of `Aliases.APP.Form.Button.Caption`, the button.
- `fn alias_of(&self, names: &[&str]) -> Option<&str>`: Alias of a control, from the Delphi names of its containers and its own, the outermost first. Containers without a name, or that the map skips, do not matter.
- `fn process_of(&self, alias: &str) -> Option<&str>`: Name of the process of the program that an alias is of.
- `fn alias_for(&self, program: Option<&str>, chain: &[crate::mapping::Control]) -> Option<&str>`: The alias of a control of a program, given with those that contain it.
- `fn alias_in(&self, program: Option<&str>, names: &[&str]) -> Option<&str>`: The same, of a control of that program: two of them may have a window with the same name.

## names.rs

Name mapping: from `Aliases.Program.FormA.btnOk` to how each object is recognised.

The file has two trees: the real objects with their recognition properties, and the aliases,
which point to them and may skip levels. An object without an alias is still reachable by its
mapped name from the alias of its parent.

- `struct NameMap`
- `struct MapNode`
- `const TYPES: [&str; 2]`: The type of a control of .NET: whole, and without its spaces.

**`MapNode`**

- `fn get(&self, property: &str) -> Option<&str>`
- `fn component(&self) -> Option<&str>`: Component name given in Delphi, whatever the property used to map it.
- `fn accessible(&self) -> Option<(&str, &str)>`: How a control is told from the others when it is seen through the accessibility of Windows: the property and its value. Those of WinForms and WPF have their own in TestComplete, with the name that the program gives them or, without it, their type.
- `fn is_by_type(&self) -> bool`: Whether nothing but its type, in .NET, tells it.
- `fn told_by(&self, criteria: Vec<(String, String)>) -> MapNode`: The same object, recognised by something else.
- `fn is_java(&self) -> bool`: An object of a program of Java, with JavaFX, Swing, AWT or SWT: a window or something in it.
- `fn is_drawn_control(&self) -> bool`: A control that its window draws, given by its class. Those with `FrameworkId` are of the accessibility of Windows, as in its file dialogs.

**`NameMap`**

- `fn load(root: Node) -> Result<NameMap, String>`
- `fn with_pictures(mut self, map: &Path) -> NameMap`: Finds the pictures that are kept next to the map. `Images.NMimg` says which file is each one; many maps no longer have them.
- `fn picture(&self, node: usize) -> Option<(&Path, [i32; 4])>`: The file with the picture of an object, and the part of it that is the object.
- `fn real(&self, name: &str) -> Option<usize>`: `Sys`, what is above all the real names: `NameMapping.Sys`.
- `fn child(&self, parent: Option<usize>, name: &str) -> Option<usize>`
- `fn chain(&self, node: usize) -> Vec<&MapNode>`: Real objects from the process down to the node.
- `fn path(&self, node: usize) -> Vec<usize>`: The same, by their position in `nodes`.
- `fn process(&self, name: &str) -> Option<usize>`: The process of that name, if the map has it.
- `fn written(&self, node: usize) -> String`: How a script names one of the real objects right below `Sys`: by its alias, when it has one.
- `fn processes(&self) -> impl Iterator<Item = &str>`: Names of the processes it has.
- `fn is_process(&self, node: usize) -> bool`

## nodes.rs

An XML document by its nodes, to see it as a tree and to change it. The changes are made in the text, so that the rest of it stays as it was.

- `enum Sort`
- `struct Node`
- `enum Place`
- `fn read(text: &str) -> Result<Vec<Node>, String>`: The nodes of a document, or why it is not right: line and what is wrong.
- `fn at<'a>(all: &'a [Node], path: &[usize]) -> Option<&'a Node>`: The one at the end of a path of positions.
- `fn admits(of: Sort, place: Place, new: Sort) -> bool`: Whether it can have others inside, and of which sorts there.
- `fn rename(text: &str, path: &[usize], new: &str) -> Result<Vec<Edit>, String>`
- `fn set_value(text: &str, path: &[usize], new: &str) -> Result<Vec<Edit>, String>`
- `fn remove(text: &str, path: &[usize]) -> Result<Vec<Edit>, String>`
- `fn add(text: &str, path: &[usize], place: Place, new: Sort) -> Result<Vec<Edit>, String>`: A new node by the side of another one, or inside. The names are to be changed later.

## objects.rs

Objects to compare others with (`.tcObjects`, `Objects.X`). Each one is a file next to the list, `.tcObject`: a control as it was, with some of its properties and,
when they were wanted, the controls that it has inside.

- `const STORED: u32`: What the `mode` of a file is when it is one of `Objects`, with or without what is inside. In that of a snapshot it is 0.
- `const INTEGER: &str`
- `const TEXT: &str`
- `const BOOLEAN: &str`
- `const DECIMAL: &str`
- `const OBJECT: &str`: It has nothing to be compared with: only that there was an object.
- `struct Kept`: A control, as it was.
- `struct Property`

**`Kept`**

- `fn compared(&self) -> usize`: How many properties are compared, in it and in what it has inside.
- `fn count_of_properties(&self) -> usize`: How many properties there are, in it and in what it has inside.
- `fn count(&self) -> usize`: How many controls there are, with this one.
- `fn at(&self, path: &[usize]) -> Option<&Kept>`: One that is inside, by the positions that lead to it. Without any, this one.
- `fn at_mut(&mut self, path: &[usize]) -> Option<&mut Kept>`
- `fn chosen(&self) -> Option<Kept>`: Only what is chosen: what is not compared is not written in a new file. One that contains something chosen stays.

**In the file**

- `fn read(doc: &Doc) -> P<Kept>`: What a file has. One that is not as those that are known is an error, and is left as it is.
- `fn open(file: &Path) -> P<Kept>`
- `fn from_text(text: &str) -> P<Kept>`: The same, of the text of a file that is not in the disk.
- `fn decimal(text: &str) -> Option<f64>`: A number as it is written in these files and in the log, with a comma or a point. What is not a number and what has no end are written as Windows does, `-nan(ind)` and `-inf`; older files have `NaN`.
- `fn check_value(p: &Property, value: &str) -> P<()>`: Whether a value that is typed can be that of a property, by its type.
- `fn can_be_kept(value: &str) -> bool`: Whether a value can be in one of these files: there are signs that no XML has.
- `fn written(kept: &Kept, mode: u32) -> String`: A new file, as TestComplete writes it.
- `type Spot = (Vec<usize>, Option<usize>)`: Something of a file: a control, by the positions that lead to it from the outer one, or one of its properties.
- `fn select(doc: &Doc, spot: Spot, on: bool) -> P<Vec<Edit>>`: Whether a control, or one of its properties, is compared.
- `struct Fresh`: What a property is going to have: its value and, when that is not of the type that it had, the type.

**`Fresh`**

- `fn new(spot: Spot, p: &Property, value: String, sort: &str) -> Fresh`: `sort` is the type of the value now. The one that was kept stays while the value can be of it: a whole number may be kept as a decimal.

**In the file**

- `fn renew(doc: &Doc, new: &[Fresh]) -> P<Vec<Edit>>`: The values that some properties have now, with their types.
- `fn set_values(doc: &Doc, new: &[(Spot, String)]) -> P<Vec<Edit>>`: Other values for some properties. Their types stay.
- `fn parts(name: &str) -> Option<(&str, Vec<String>)>`: `WinFormsObject("save", "Save", 2)`: how it is looked for, and with what.
- `fn pair(kept: &[Kept], names: &[String]) -> Vec<Option<usize>>`: Which ones of some controls, by their names, are those that are kept: in the same order, and each one only once. Nothing for one that is not there.
- `fn renewed(kept: &Kept, now: &Kept) -> P<Vec<Fresh>>`: What everything that is kept has in another one, as it is now, to put it instead. Something that is compared and is not there is an error.
- `struct Named`: The objects that a script, or the code of a step, names.
- `fn named(path: &Path, text: &str) -> Named`: `Objects.box.Check(…)`, `Objects.Items("box")` and `Objects.Save(…, "box")`, in the language that the file says.
- `fn check_name(name: &str) -> P<()>`: Whether a name can be used: `Objects.Save` is the method, and never an object with that name.
- `fn is_missing<'a>(name: &str, mut list: impl Iterator<Item = &'a str>, made: &[Option<String>]) -> Option<bool>`: Whether a name is missing: nothing when it is in the list or a script makes it, and `false` when a script makes some whose names are not known.

## pdf.rs

Text of a PDF: page by page, or each text with its place, that is what `PDF Checkpoint` keeps and compares.
Two documents made in the same way give the same text: it is for comparing them, and for looking for something in them.

- `struct Pdf`

**`Pdf`**

- `fn open(path: &Path) -> Result<Pdf, String>`
- `fn len(&self) -> usize`
- `fn text(&self, page: usize, paragraph: &str) -> String`: Text of a page, from 0, as PDFBox gives it. `paragraph`, what goes after each one, besides its new line.
- `fn content(&self) -> Content`: Its texts as TestComplete takes them apart: each one with its place, from the top and to the right.

**In the file**

- `struct Entry`: A text of a PDF, with its page from 1 and its place in points.
- `struct Content`: What a PDF says: what `PDF Checkpoint` keeps, and compares with another one.

**`Content`**

- `fn text(&self) -> String`: Its texts, one in each line: what `PDF to Text` leaves.
- `fn stored(&self) -> String`: As `PDF Checkpoint` keeps it in its file.
- `fn given(&self) -> String`: As `PDF.GetTextContent` gives it.
- `fn read(text: &str) -> Option<Content>`: What there is in the file of a checkpoint.
- `fn renewed(&self, other: &Content) -> Content`: What another PDF says, to be kept in the place of this one: what is ignored here goes on being so.
- `fn differences(&self, other: &Content) -> Vec<String>`: What another PDF has in another way: with other pages, only that. A point of difference in a place does not count: it depends on how it is measured. What is ignored is so with whatever there is in its place.

## properties.rs

Settings of a project (`settings` of a `.mds`) that are worth changing. TestComplete keeps more than a hundred, and nearly
all of them are the same in all the projects.

- `enum Group`
- `struct Known`: One of them: how it is called in the file and in TestComplete, and its place in its window.
- `const AUTO_WAIT: &str`
- `const EXAMPLES_ARE_TESTS: &str`
- `const STOP_OUTLINE: &str`
- `const KNOWN: [Known; 9]`
- `struct Property`
- `fn all(doc: &Doc) -> Vec<Property>`: Those that a project has.
- `fn libraries(doc: &Doc) -> Vec<String>`: The libraries of .NET that `dotNET` has in a project, by their name or their file: those of its page `CLR Bridge`.
- `struct Java`: What a project says in its page `Java Bridge`.
- `fn java(doc: &Doc) -> Java`
- `fn set(doc: &Doc, property: &Property, value: &str) -> P<Vec<Edit>>`: Changes one, and what goes with it.

## regions.rs

What is kept to compare with: pictures of the screen (`.tcRegions`, `Regions.X`), files (`.tcFiles`, `Files.X`) and objects (`.tcObjects`, `Objects.X`). Each one is
a file next to the list, and the three lists are written in the same way.

- `const NAME: usize`: Positions of the values of a picture.
- `const UPDATE: usize`: TestComplete takes the picture again, instead of comparing it.
- `fn fields(n: Node, offset: usize) -> Option<Vec<Field>>`
- `enum Stored`: What there is in a list.

**`Stored`**

- `fn of_list(list: &std::path::Path) -> Stored`
- `fn list(self) -> &'static str`: Name of its list, and of its folder.
- `fn extension(self) -> &'static str`

**In the file**

- `fn add(doc: &Doc, name: &str, file: &str, id: &str) -> P<Vec<Edit>>`: One at the end of the list, as TestComplete writes it. `file` is seen from the folder of the list.
- `fn rekey(doc: &Doc, index: usize, id: &str) -> P<Vec<Edit>>`: Another key for one of the list, as when TestComplete stores an object over one that was there.
- `fn remove(doc: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn rename_in_test(what: Stored, test: &Doc, old: &str, new: &str) -> P<Vec<Edit>>`: The steps of a test that compare with one, with its new name.

## rename.rs

Another name for a keyword test, a script or a table, everywhere it is named.

- `struct Word<'a>`: A word of a code: where it is, what it is, and how it is read.
- `fn words(language: Option<Language>, code: &str) -> Vec<Word<'_>>`: The words of a code in its language, without its comments. What a text calculates inside is code too: `${x}` in JavaScript, and `{x}` in an `f"…"` of Python. `a["b"]` is read as `a.b`: it is how TestComplete writes C#Script and C++Script.
- `fn in_code(language: Option<Language>, code: &str, kind: ListKind, old: &str, new: &str) -> Option<String>`: The code of a step with the new name, or nothing when it does not name it. Texts and comments stay as they are.
- `fn in_script(language: Option<Language>, code: &str, kind: ListKind, old: &str, new: &str, itself: bool) -> Option<String>`: The same with a script. In the languages that are not DelphiScript only the one that asks for a unit knows it: `itself` is for its own file.
- `fn hidden(language: Language, code: &str, unit: &str) -> bool`: Whether a script of another language has something of its own that is called as a unit that it asks for.
- `fn variable_in_code(language: Option<Language>, code: &str, old: &str, new: &str) -> Option<String>`: Code with another name for a variable of the project: `Project.Variables.Old`.
- `fn suite_variable_in_code(language: Option<Language>, code: &str, old: &str, new: &str) -> Option<String>`: Code with another name for a variable of the suite: `ProjectSuite.Variables.Old`, or `VariableByName('Old')`.
- `fn variables_of(suite: bool, language: Option<Language>, code: &str) -> (Vec<(usize, String)>, Vec<String>)`: The variables of the suite, or of the project, that a code takes for granted, with their places, and those that it makes.
- `fn variable_in_test(test: &KeywordTest, old: &str, new: &str) -> Result<Vec<Edit>, String>`: Changes in a test for another name of a variable of the project.
- `fn in_test(doc: &Doc, test: &KeywordTest, kind: ListKind, old: &str, new: &str) -> Result<Vec<Edit>, String>`: Changes in a keyword test: the steps that use what is renamed, and the code that names it.
- `fn aliases_in(language: Option<Language>, code: &str) -> Vec<String>`: The same, in lower case and with points.
- `fn alias_in_code(language: Option<Language>, code: &str, alias: &str, new: &str) -> Option<String>`: Code with another name for an object of the map, `Aliases.App.Form`, also where something that it has inside is named.
- `fn maybe_in_code(language: Option<Language>, code: &str, alias: &str) -> Vec<usize>`: The lines where a code names something of an object that is not written from `Aliases`, as `form.save` after `form = Aliases.App.Form`: it may be that one.
- `fn in_list(doc: &Doc, key: &str, new: &str, file: &str) -> Result<Vec<Edit>, String>`: Changes in a list of files: the entry of the file with this key, that stays in its folder.
- `fn in_plan(doc: &Doc, key: &str, old: &str, new: &str) -> Vec<Edit>`: Entries of a project that run a test and are called as it.
- `fn in_table(doc: &Doc, old: &str, new: &str) -> Vec<Edit>`: The name that a table has inside.

## rows.rs

The rows of the files that feed a test: how a CSV is cut, and which sheets and columns there are to choose from.

- `fn separator_of(text: &str) -> char`: The separator of a CSV that does not say it: the one that is more times in its first line.
- `fn fields(text: &str, separators: &str, united: bool, quote: Option<char>) -> Vec<Vec<String>>`: Rows and fields of a CSV. One between quotes may have separators, new lines and, twice, quotes. `united`, several separators together are only one.
- `fn sheets(file: &Path) -> Result<Vec<String>, String>`: Names of the sheets of an Excel file, as TestComplete stores them: with a `$` at the end.
- `fn columns(file: &Path, data: &Data) -> Result<Vec<String>, String>`: Names of the columns of a file; those of a database are only known by asking it.
- `fn first(file: &Path, data: &Data, count: usize) -> Result<(Vec<String>, Vec<Vec<String>>), String>`: Names of the columns of a file and, as text, its first rows.

## script.rs

DelphiScript as the editor sees it: coloured pieces, routines, and names that do not exist.

- `enum Piece`
- `const KEYWORDS: [&str; 37]`
- `fn pieces(text: &str) -> Vec<(Range<usize>, Piece)>`: Splits a script, whatever its errors. Spaces are left out.
- `struct Place`
- `fn routines(text: &str) -> Vec<Place>`: Routines of a script in order.
- `struct Fold`: A stretch of lines that can be folded under its first one, counting from 0.
- `fn folds(text: &str) -> Vec<Fold>`: What can be folded: the routines, the blocks and the long comments. One for each first line, the longest, whatever the errors of the script.
- `fn moved_folds(folded: &[usize], old: &str, new: &str) -> Vec<usize>`: The same folded lines after a change in the text: those of what has been written again are lost.
- `fn line_of(text: &str, at: usize) -> usize`: Line of a position, counting from 1.
- `fn start_of_line(text: &str, line: usize) -> usize`: Where a line begins, counting from 1.
- `struct Problem`
- `fn problems(name: &str, text: &str, others: &HashMap<String, Unit>) -> Vec<Problem>`: What is wrong in a script. `others` are the other units of its project, by name in lower case.
- `fn calls(language: Option<crate::languages::Language>, text: &str, unit: &str, routine: &str, own: bool) -> Vec<usize>`: Lines where a routine is called. With `own`, the script is the one of the routine, or uses its unit, and its name is enough; otherwise it has to be `Unit.Routine`.

## secrets.rs

The values of the variables of the `Password` type, as TestComplete writes them, so that both can use the same project.

It only keeps them from being seen: the length and the text, in UTF-16, are compressed with zlib, and each byte is changed with that of
a mask that is always the same. Who has the project can read them, with this program or with TestComplete: it is not a place for a
password that has to be safe from them.

- `fn read(written: &str) -> Option<String>`: The text of one, from what is written in the project. Nothing when it is not written in this way.
- `fn hide(text: &str) -> Result<String, String>`: How a text is written in the project.

## spreadsheet.rs

Reads the cells of Excel files, `.xlsx` and `.xls` (BIFF8), without Excel: what the scripts of the
tests need to compare two of them or to take data from one.

- `enum Cell`: What a cell has.

**`Cell`**

- `fn is_empty(&self) -> bool`
- `fn shown(&self) -> String`: As it is seen without a format.

**In the file**

- `struct Sheet`: A sheet of a workbook.

**`Sheet`**

- `fn value(&self, row: usize, column: usize) -> Cell`
- `fn used(&self) -> (usize, usize, usize, usize)`: First and last row, first and last column, from 1: as `UsedRange`.

**In the file**

- `fn read(path: &Path) -> Result<Vec<Sheet>, String>`: The sheets of an Excel file, with what their cells have.
- `fn unzip(b: &[u8]) -> Option<HashMap<String, Vec<u8>>>`
- `fn reference(r: &str) -> Option<(usize, usize)>`: `BC12` -> (12, 55)

## steps.rs

New steps. Each one has the shape that TestComplete gives to the steps of its kind in the real suites
(`templates.xml`, taken from them), and the tests check that it keeps being so.

- `type Offer = (&'static str, &'static str, &'static str)`: Steps that can be created without anything else, by groups: identifier and name. Identifier, name in TestComplete and what it does.
- `const MENU: [(&str, &[Offer]); 6]`
- `const KINDS: [Offer; 59]`: What a step is, before what it does in particular: identifier of one that is so, its name in TestComplete and what it is for. The operation on an object, or the kind of message, is chosen later in the step. `test` and `routine` ask first which one.
- `const GROUPS: [(&str, &[&str]); 8]`: The groups of `KINDS`, with the names and the order of TestComplete.
- `fn groups() -> impl Iterator<Item = (&'static str, Vec<&'static Offer>)>`: Each group with its kinds of step.
- `const FREQUENT: usize`: How many of the kinds of step that are offered first there are always.
- `fn frequent(last: &[String], test: &HashMap<&'static str, usize>, suite: &HashMap<&'static str, usize>) -> Vec<&'static Offer>`: The kinds of step to offer first: the last ones that were used; then, those that are more times in a test and in its suite, and at the end any other, until there are `FREQUENT`.
- `fn count_kinds(test: &crate::keyword::KeywordTest, times: &mut HashMap<&'static str, usize>)`: How many steps of each kind a test has.
- `fn kind_of(kind: &Kind) -> Option<&'static str>`: The one of `KINDS` that a step is.
- `fn named(o: &Offer) -> &'static str`: How a step is called: as in TestComplete, whatever the language is.
- `fn methods() -> impl Iterator<Item = &'static Offer>`: Operations that a step on an object can do, to change one for another: those of the first group that need only the object.
- `struct Near`: What a new step takes from the place where it is added.
- `fn create(id: &str, near: &Near) -> Result<String, String>`: A new step as text, without indentation.
- `const OF_PROCESS: [Offer; 15]`: What a step can ask to a process, as TestComplete offers it: its name, how TestComplete describes it and what it is here. Those that only say something end in `[Get]` there.
- `fn of_process(name: &str, action: &str) -> Result<String, String>`: A new step on a process, that does something else than closing it.
- `const OF_IMAGE: [Offer; 12]`: What a step can do with a control that is found by its picture.
- `fn of_image(set: &str, item: &str, action: &str) -> Result<String, String>`: A new step on a control that is found by its picture.
- `const OF_OCR: [Offer; 11]`: What a step can do with a text that is read, as TestComplete offers it, but for what is not done here: `DblClickM`, `DragM` and `DragR`.
- `fn of_ocr(object: &str, action: &str) -> Result<String, String>`: A new step on a text that is read in what is seen of an object. The template has the values of all the actions, and each one takes its own.
- `fn found(id: Option<&str>, object: &str) -> Result<String, String>`: A new step that looks for an object and does with it what the step `id`, of those of `methods`, does; without `id`, it asks whether it exists.
- `enum Given`: Value for a parameter of a new step.
- `fn code(code: &str) -> Result<String, String>`: A new step of code.
- `fn state_of_box(object: &str, checked: bool, language: Option<Language>) -> Result<String, String>`: A box of WinForms with a state: in TestComplete its `ClickButton` takes none, and it is `wState` what is changed.
- `fn main_menu(object: &str, member: &str, item: &str, language: Option<Language>) -> Result<String, String>`: What is chosen in a menu that is reached by a member of what has it: `Form.StripMainMenu.Click('File|New')`.
- `fn given(id: &str, object: &str, values: &[(String, Given)]) -> Result<String, String>`: A new step on an object, with some of its parameters by their name.
- `struct Member`: What can be called of an object, as it is written in a step.

**`Member`**

- `fn signature(&self) -> String`: `AddDays (InputDate, Days)`

**In the file**

- `fn most_parameters(object: &str, method: &str) -> Option<usize>`: How many parameters a method of one of those objects takes at most. Nothing when it is not known, or when it takes as many as it is given.
- `fn fewest_parameters(object: &str, method: &str) -> usize`: How many parameters a method of one of those objects needs, as far as it is known.
- `fn callable() -> Vec<&'static str>`: The objects whose methods are known.
- `fn members_of(object: &str) -> Vec<Member>`: What can be called of an object. Of a control, what all of them have.
- `fn call_member(object: &str, member: &str) -> Result<String, String>`: A new step that calls a method of an object. Its parameters begin without a value: of which type they are is not known.
- `fn call_test(name: &str, declared: &[Declared]) -> String`: A step that runs another keyword test, with its parameters at their defaults.
- `struct Routine`: A routine that a test can run.

**`Routine`**

- `fn arity(&self) -> usize`: How many parameters it has.
- `fn signature(&self) -> String`

**In the file**

- `fn read_script(path: &Path) -> Result<String, String>`
- `fn routines(script: &Listed) -> Result<Vec<Routine>, String>`
- `fn call_routine(r: &Routine) -> String`: A step that runs a routine, with its parameters at their defaults.
- `struct Catalog`: Names that the steps of a project can use.

**`Catalog`**

- `fn load(project: &Project) -> Catalog`
- `fn now(project: &Project, map_of: &dyn Fn(&Path) -> Option<Map>, text_of: &dyn Fn(&Path) -> Option<String>) -> Catalog`: The same with what has been changed and not saved: a map, or the text of a script. The rest is in the disk.

**In the file**

- `fn declared(path: &Path) -> Result<Vec<Declared>, String>`: Parameters of a test that is not open.

## stops.rs

Scripts of other languages as a run with pauses needs them: with a call before each statement, in the same lines. The engines do not say by
themselves where they are. And the names that can be seen at a line.

- `fn marked(language: Language, unit: &str, text: &str) -> String`: The code with a call to `$at(unit, line, …)` before each statement, at most one in each line, that does not change.  In JavaScript and JScript the call also has how to calculate something there and, in JScript, the function that it is in. VBScript cannot give that: while the call says so, the code that `$code` gives is executed there; and it tells which procedures it goes into and out of, with `$in` and `$out`.
- `fn traced(text: &str, calls: impl Fn(&str) -> bool) -> (String, Vec<(u32, u32, String)>)`: A script of VBScript that knows by itself where it is, without stopping: it leaves the line in `$l`, a variable of its own, before each statement that may call something, and only asks for something when it goes into a procedure, with `$in`, that also has the line of who called it, and out of it, with `$out`, that gives it back. `calls` says which names are of routines. With it, its procedures: the lines where each one begins and ends, and its name.
- `fn own_names(language: Language, text: &str) -> Vec<String>`: The variables of a script that are not of any of its functions, for the other units.
- `fn names_at(language: Language, text: &str, line: u32) -> Vec<String>`: The names that can be seen at a line, counted from 1: those of its routine or, out of them, those of the script.

## suite.rs

Suites (`.pjs`) and projects (`.mds`): what they contain and the files behind each part.

- `struct Suite`
- `enum ListKind`: What a list of a project has.
- `struct Project`
- `enum ExtraKind`
- `struct Extra`: A part of a project that is shown as it is.
- `struct Entry`
- `struct Listed`: A file listed in a `.tcKDT`, a `.tcScript` or a `.tcTbls`.
- `struct Listing`: A project that has a keyword test, and how it calls it.
- `struct TestItem`: An entry of the list of tests of a project.
- `enum Target<'a>`

**`TestItem`**

- `fn tags(&self) -> Option<&str>`: The tags or the expression with which it chooses its tests, when it does; nothing if a variable gives them.
- `fn is_enabled(&self) -> bool`

**In the file**

- `fn resolve(base: &Path, relative: &str) -> PathBuf`
- `fn file_id(path: &Path) -> PathBuf`: The same file can be written with different capitals.
- `fn has_extension(path: &Path, extension: &str) -> bool`
- `fn listed(path: &Path) -> Result<Vec<Listed>, String>`: Files of a list, as it is in the disk.
- `fn extra_entries(kind: ExtraKind, doc: &Doc) -> Vec<Entry>`: What there is in one of the parts that are not lists of files.
- `fn placed<'a, 'b>(n: Node<'a, 'b>) -> Node<'a, 'b>`: Where the path of an item is: in itself or, as TestComplete 11 wrote it, in its `data`.
- `fn list_of(doc: &Doc) -> Vec<Listed>`: Files of a list.

**`Suite`**

- `fn users(&self, test: &Path) -> Vec<String>`: Names of the projects that have a test.
- `fn load(path: &Path) -> Result<Suite, String>`
- `fn arrange(&mut self, doc: &Doc)`: Puts the projects as the file of the suite says now. Those already read are not read again.
- `fn put_list(&mut self, project: usize, kind: ListKind, list: Option<(Vec<Listed>, PathBuf)>)`: Reads again a list of a project that has changed. The list of keyword tests, or of scripts, of a project, when it is another one or it has gone.
- `fn relist(&mut self, doc: &Doc)`

**In the file**

- `struct Placed`: A project in the list of a suite.
- `fn order(doc: &Doc) -> Vec<Placed>`: Projects of a suite in the order they run.
- `fn lists_of(project: &Path) -> Vec<(ListKind, PathBuf)>`: The lists of tests, scripts and tables of a project, without reading the rest of it.
- `fn files_of(project: &Path) -> Vec<PathBuf>`: All the files that a project names, those of its lists and what they have, without the programs that it opens.
- `fn projects_near(suite: &Path) -> Vec<PathBuf>`: Every project near a suite: those that are around it, and those that it names wherever they are.
- `fn keys(project: &Path, text: &dyn Fn(&Path) -> Option<String>) -> Vec<(String, String)>`: Keys of what a project is made of, with the name of each thing: its lists, and what is in them. `text` gives what a file has now. TestComplete wants them different in the whole suite, also when two projects share a file.
- `fn project_key(suite: &Path, project: &Path) -> Option<String>`: Key that other suites give to a project.
- `fn siblings(suite: &Path) -> Vec<PathBuf>`: Suites near this one, itself included.
- `fn examples(programs: &Path) -> Vec<PathBuf>`: The suites to begin with, that are in `examples`, next to the programs: each one in its folder.
- `fn suites_with(project: &Path) -> Vec<PathBuf>`: Suites that have a project, among those that are near it.
- `fn project_with(file: &Path) -> Option<PathBuf>`: The project that has a file: a test, a script or a table. It is looked for in the folders above it, the nearest first: a project has its own ones inside.
- `fn variables(doc: &Doc) -> Vec<Declared>`: Variables of a project or of a suite.
- `fn items(doc: &Doc) -> Vec<TestItem>`: Entries of the list of tests of a `.mds`.
- `fn language(doc: &Doc) -> Option<crate::languages::Language>`: The language of a project.
- `fn with_language(doc: &Doc, language: Option<crate::languages::Language>) -> Result<Vec<Edit>, String>`: Another language for a project.

**`Project`**

- `fn load(path: &Path, enabled: bool) -> Project`
- `fn entries_of(&self, test: &Listed) -> Vec<Vec<usize>>`: Entries of the list of tests that run a keyword test, by their positions.
- `fn each_item(&self, f: &mut impl FnMut(&[usize], &TestItem, bool))`: Every entry, with its place and whether it runs: it is enabled, and so are its groups.
- `fn plan_size(&self) -> (usize, usize)`: Entries that run, and all of them. The groups do not count.
- `fn keyword(&self, name: &str) -> Option<&Listed>`
- `fn files(&self, kind: ListKind) -> &[Listed]`: Files of one of its lists.
- `fn list(&self, kind: ListKind) -> Option<&PathBuf>`: File with one of its lists.
- `fn target<'a>(&'a self, item: &'a TestItem) -> Option<Target<'a>>`: What an entry runs: a keyword test, or a routine of a script.
- `fn target_of<'a>(&'a self, moniker: &'a str) -> Option<Target<'a>>`: The same, as TestComplete writes it: also what answers an event.
- `fn item(&self, path: &[usize]) -> Option<&TestItem>`: The entry at a path of positions.

## syntax.rs

DelphiScript lexer and parser: the subset (and the quirks) found in the real suites.

- `enum Literal`: What is written as it is: numbers, texts and the like.
- `enum Expr`
- `enum Stmt`
- `struct Param`
- `struct Decl`
- `struct Routine`
- `struct Unit`
- `fn parse_unit(name: &str, src: &str) -> P<Unit>`
- `fn parse_expression(src: &str) -> P<Expr>`
- `fn parse_snippet(src: &str) -> P<Vec<Stmt>>`: Code snippet of a keyword test: one or more statements.

## table.rs

Expected tables (`.tcTbl`): what a grid or a list had to have. As in `edit.rs`, whole lines move, and a
cell changes only its text.

- `struct Column`
- `struct Cell`
- `struct Table`

**`Table`**

- `fn is_empty(&self) -> bool`: Whether there is nothing in it, not even its columns: there is nothing to change, nor to compare with.
- `fn read(doc: &Doc) -> P<Table>`

**In the file**

- `fn set_cell(doc: &Doc, row: usize, column: usize, text: &str) -> P<Vec<Edit>>`
- `fn set_ignored(doc: &Doc, row: usize, column: usize, ignored: bool) -> P<Vec<Edit>>`: Whether a cell may have anything.
- `fn set_key(doc: &Doc, column: usize, key: bool) -> P<Vec<Edit>>`: Whether the rows are matched by a column.
- `fn new_table(name: &str, object: &str, (columns, rows): (usize, usize)) -> P<String>`: Text of a new table of empty cells, as TestComplete writes one.
- `fn set_partial(doc: &Doc, partial: bool) -> P<Vec<Edit>>`: Whether only these rows are compared, and the control may have more.
- `fn insert_row(doc: &Doc, index: usize, cells: &[Cell]) -> P<Vec<Edit>>`: Puts a row before the one at `index`, or at the end.
- `fn remove_row(doc: &Doc, index: usize) -> P<Vec<Edit>>`
- `fn move_row(doc: &Doc, from: usize, to: usize) -> P<Vec<Edit>>`: Takes a row to another place, given as it is before moving it.
- `fn remove_column(doc: &Doc, index: usize) -> P<Vec<Edit>>`: Stops looking at a column. Those that stay keep their numbers, so they are still the same ones.
- `struct Brought`: What changes in a table with what the control has now.

**`Cell`**

- `fn is(&self, shown: &str) -> bool`: Whether it is what a control shows, as when they are compared.

**In the file**

- `struct Shown`: What a grid or a list has, with all its columns.
- `fn table_with(name: &str, object: &str, shown: &Shown, partial: bool) -> P<String>`: Text of a table with what a control has.
- `fn bring(doc: &Doc, table: &Table, control: &Shown, whole: bool) -> P<Brought>`: Puts what the control has now, given with all its columns. Only the rows that the table looks at: those with the same key or, in one that has only the first ones, as many as it has; with `whole`, all of them. Cells that may have anything, and those that are the same, stay.

## tags.rs

Tags of the routines of a script, and the expressions that choose by them: `(@fast or @web) and not @slow`.

- `fn of_script(text: &str) -> Vec<(String, Vec<String>)>`: The tags of each routine that has some, by its name. They are in the comments right above it, without empty lines in between, and each of those comments begins with one.
- `fn written(typed: &str) -> Result<String, String>`: Tags as they are typed, with or without their `@`, as a keyword test keeps them: `@fast @web`.
- `enum Wanted`

**`Wanted`**

- `fn read(text: &str) -> Result<Wanted, String>`
- `fn fits(&self, tags: &[String]) -> bool`: Capital letters count.

**In the file**

- `fn of_entry(moniker: &str) -> Option<&str>`: What an entry of the plan that chooses by tags has in its `testMoniker`: one of them or, with an expression that goes in its only parameter, nothing. An entry of another kind gives none.
- `const EXPRESSION: &str`: The parameter of the entry that has the expression.

## to_script.rs

A keyword test as a routine of a script, in the language of its project. What a line of code cannot say the same as is not made up: it is a comment and an
error in the log, so that nobody takes for right a test that does less than before.

- `struct Written`: A test that has been written as a routine.
- `fn tables(test: &KeywordTest) -> Vec<usize>`: The variables of a test whose rows are used by something that is written: they have to be somewhere else, because a routine has none.
- `fn write(test: &KeywordTest, called: &str, name: &str, own: &str, l: Option<Language>, tables: &HashMap<String, String>) -> Written`: A test as a routine of the script `own`. `called` is the name of the test, and `tables`, where the rows of its variables are in the project now.
- `fn joined(script: &str, l: Option<Language>, new: &Written) -> P<String>`: A script with a new routine at its end, and with the scripts that it uses said at its beginning. Its lines end in `\n`.

## xml.rs

A TestComplete file open for editing: XML or, for the scripts, plain text.

The XML is never written again from a tree: the original text is kept and each change replaces only
the characters it needs. What is not touched stays the same byte by byte.

- `struct Edit`: Characters to replace and what goes in their place, already escaped.
- `struct Doc`
- `enum SaveError`

**`Doc`**

- `fn open(path: &Path) -> Result<Doc, String>`
- `fn path(&self) -> &Path`
- `fn is_saved_as(&self, bytes: &[u8]) -> bool`: Whether that is what was read from the disk, or written in it, last.
- `fn new_line(&self) -> &'static str`: Line break of the file.
- `fn text(&self) -> &str`
- `fn create(path: &Path) -> Doc`: A file that does not exist yet: it has no text until something is put in it. Undoing that, once saved, takes the file away.
- `fn is_empty(&self) -> bool`: Whether there is no file: one not created, whose creation has been undone, or taken away.
- `fn removal(&self) -> Vec<Edit>`: The change that takes the file away.
- `fn plain(&self) -> String`: The text without its BOM and with `\n` as its line breaks, as a text box wants it.
- `fn retype(&self, new: &str) -> Vec<Edit>`: Changes the text to another one: only the stretch that differs. It is taken as `plain` gives it, whatever its beginning and its line breaks: the file has its own, and TestComplete does not read a script that has them twice.
- `fn read<T>(&self, f: impl FnOnce(roxmltree::Node, usize) -> T) -> T`: Reads the file. Positions given to `f` start after the BOM: `offset` turns them into positions of the text.
- `fn apply(&mut self, edits: Vec<Edit>) -> Result<bool, String>`: Applies one change, which may touch several places. It is a single step to undo. Returns whether the text is another one: when it is not, there is nothing to undo.
- `fn undo(&mut self) -> bool`
- `fn redo(&mut self) -> bool`
- `fn can_undo(&self) -> bool`
- `fn can_redo(&self) -> bool`
- `fn modified(&self) -> bool`
- `fn save(&mut self, overwrite: bool) -> Result<(), SaveError>`: Writes the file next to the old one and then takes its place, so a failure never leaves half a file.

**In the file**

- `fn is_old(path: &Path, text: &str) -> bool`: Whether it is in the format of TestComplete 11 and before, that `convert` changes. Without what it usually says of its own format, only a file of TestComplete is: other programs may have `Nodes` too.
- `fn splice(text: &str, mut edits: Vec<Edit>) -> (String, Vec<Edit>)`: The new text, and the edits that would bring back the old one.
- `fn read_text(path: &Path) -> Result<String, String>`: Text of a file that is only read, whatever its encoding: some scripts and settings are not in UTF-8.
- `fn escape(value: &str) -> String`: Escapes a value the way TestComplete does, both in attributes and in texts.
- `fn decode_hex(value: &str) -> Option<String>`: Texts that XML would spoil (line breaks, control characters) are kept as UTF-16 in hexadecimal.
- `fn decode_base64(value: &str) -> Option<String>`: What is not ASCII in the value of a variable, as TestComplete 15.86 saves it: `ñ` is `.??B64??.:w7E=:.??B64??.`, its UTF-8 in base 64. It also reads it as it is, that is how the older versions and this program write it.
- `fn encode_hex(value: &str) -> String`

## xmls.rs

XML documents to compare others with (`.tcXmls`, `XML.X`). Each one has its folder, with the document and how it is compared (`.tcXmlCheckpoint`).

- `const OPTIONS: [&str; 6]`: What can be left out when comparing, as attributes of the file, in the order of the window of TestComplete.
- `struct Options`: How a document is compared.
- `fn document(checkpoint: &Path) -> PathBuf`: The document of a checkpoint, next to its file.
- `fn unmarked(text: &str) -> String`: A document as text in UTF-8: without the encoding that it had in its file, that would no longer be true.
- `fn fields(doc: &Doc) -> Vec<Field>`: The options of a checkpoint, to change them.
- `fn options(doc: &Doc) -> Options`
- `fn new_checkpoint(source: &Path) -> String`: A new checkpoint, as TestComplete writes it, for a document that comes from a file.
