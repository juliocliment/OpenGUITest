# Studio, from the inside

## The session

`session.rs` is what is open and what has been changed, without the window: everything that the window does can be done, and tested, from it. It has the suite and the files that have been opened, each one as a `Doc`.

- **A `Doc`** (`formats/src/xml.rs`) is the text of a file. It is never written again from a tree: a change is a list of `Edit`, a range and the text that takes its place, applied together or not at all. It keeps what is needed to undo each one.
- **`Session::apply`** applies changes to several files as one. `done` and `undone` are lists of the files of each change, so undoing takes back all of them, in whatever file they are. `version` goes up each time: what was calculated before may be in another place.
- **After a change**, `refresh` reads again only the file that changed, and updates the suite with it.
- **A later version** (`install.rs`) waits in `.update`, next to the program, until Studio is opened again. With `unins000.exe` in the folder, it was installed: what waits is the installer of that version, that runs in silence once the programs and what is in `libs` have been moved to `*.old`, as they may be open. If anything fails, all of it goes back.
- **A `Place`** is something that can be edited: a value of a step, the name of a variable, a cell. `field()` gives its value and how it is written, and `set()` changes it with whatever has to change with it. A box of the window only needs a `Place`.
- **A file that is taken away** is a change as any other: its text becomes a mark (`Doc::removal`), so undoing brings it back, also after saving, and its name is free meanwhile. Those of `Session::binned` go to the Recycle Bin when saving.
- **Saving** writes the files that changed. If another program has changed one meanwhile, it says so and asks.

| File | What it does |
|---|---|
| `session_files.rs` | Creating, renaming and removing tests, scripts, tables and projects. A new name reaches everything that uses it, or nothing is changed and the reason is given |
| `session_events.rs` | Events and what answers them |
| `session_map.rs` | Adding controls to the name mapping, and changing, renaming and taking out its objects |
| `session_replace.rs` | Changing what a search has found |
| `session_remove.rs`, `session_near.rs` | Taking something out, with who uses it, and what there is around the suite that can be added |
| `session_db.rs`, `session_scenarios.rs` | The rows of databases, and the scenarios with the functions that answer them |
| `session_disk.rs` | What other programs change |
| `health.rs` | Everything that would not work, without running it |
| `tagged.rs` | What the tags of a project choose. The files are read once, and it is asked for each entry of the plan; the window keeps it until the session has another version |
| `session_objects.rs` | The objects of `Stores`: what is compared, and their values |
| `session_images.rs` | The image repository: its sets, and the pictures of each one |
| `search.rs` | Looking for a text in the whole suite |

## The window

`ui.rs` has `Studio`, the state of the window, and paints it in each frame; each of the other files, one of its parts. `egui` has no memory of what is painted, so a part is a function that reads the session and paints. What is slow is kept with the `version` for which it was
calculated, and is calculated again when that changes.

- **Changing something while painting:** the session is being read, so what was clicked is kept in a variable, and it is done after painting.
- **`commit()`** ends what is being typed. It is called before anything that depends on it. If the value is not right it returns `false`, and what was going to be done is not done.
- **What takes time** goes in another thread, that sends its result through a channel and asks for another frame.
- **Small windows** use `ui_dialog.rs`. When one is open the keys of the main window do nothing: a new one has to be added to the list in `ui.rs`.

| Files | Part |
|---|---|
| `ui.rs`, `ui_menu.rs`, `ui_bar.rs`, `ui_tabs.rs`, `ui_drawers.rs` | The frame: tree, menus, bar, tabs and the columns at the sides, that are fixed or unfold from a strip. How they give way to the middle in a small window is in `fitted`, and does not change what was chosen |
| `ui_steps.rs`, `ui_columns.rs`, `ui_palette.rs`, `ui_declared.rs` | A test: its steps, the operations, its variables and parameters |
| `ui_script.rs`, `ui_offers.rs`, `ui_table.rs` | Scripts, the names that are offered, and tables |
| `guide.rs`, `ui_guide.rs` | The guides of `docs`, that go inside the program: what they have, and their window. It understands only what they use, and a test says when there is something else |
| `ui_data.rs` | The window that asks where the rows of a variable come from, and the columns that can be chosen, kept until the file changes |
| `ui_invent.rs` | The window that makes a CSV file with made-up rows. What they have is in `formats/src/invent.rs` |
| `ui_plan.rs`, `ui_properties.rs`, `ui_apps.rs`, `ui_regions.rs`, `ui_images.rs`, `ui_files.rs`, `ui_events.rs`, `ui_databases.rs`, `ui_objects.rs`, `ui_scenarios.rs`, `ui_document.rs` | The rest of a project, and what a stored file has inside |
| `ui_create.rs`, `ui_lists.rs`, `ui_remove.rs` | Adding, arranging and taking out |
| `ui_convert.rs` | The window that converts a copy of an old suite, with `formats/src/convert.rs` |
| `ui_inspect.rs`, `ui_browse.rs`, `ui_members.rs`, `ui_aim.rs`, `ui_mapping.rs`, `ui_taking.rs`, `ui_record.rs` | What needs the program open: the inspector, pointing, the map, tables and recording |
| `ui_run.rs`, `ui_debug.rs`, `ui_log.rs`, `ui_log_summary.rs`, `ui_accept.rs`, `ui_picture.rs` | Running, stopping, and the log |
| `ui_low.rs`, `ui_search.rs`, `ui_find.rs`, `ui_health.rs`, `ui_options.rs`, `ui_updates.rs`, `ui_disk.rs`, `splash.rs` | Searching, problems, settings, versions, changes from outside, and the small window while it opens |

## Only one window

A second Studio gives what it was going to open to the first one, and ends (`only_window`, in `ui_agents.rs`). They talk by a pipe, as the agents of AI ([mcp.md](mcp.md)): whoever has its name, that comes from the path of the program, is the window. One that is closing does not take anything, and the new one waits for the
name: that is how a later version takes the place of this one. If the first one does not answer in some seconds, the second one is opened all the same. Those that are opened for a picture (`OPENGUITEST_STUDIO_BACKGROUND`) do not count.

## Using the runner

`runner.rs` makes the command line and follows the run through its API. `trace.rs` and `tclog.rs` read the results, those of the runner and those of TestComplete, and go from an error to its step. `inspect.rs` talks to `OpenGUITestRunner inspect`: the questions have a number, nobody waits
for the answers, and each one is taken when it arrives.

The logs of the tree are what `log.rs` finds in the `Log` folders. A log is of the suite, or of the project, whose file is next to that folder, and not of the name of the folder. Deleting some (`log::delete`) also takes them out of the `.tcLogs` lists, that TestComplete numbers without gaps.

## Testing the window

`ui_tests.rs` has a `Screen`: a window that paints in memory. It knows every text that was painted and where, so a test clicks on what it says (`click("Save")`), types, and looks at the session or at the files. A button with only an icon is clicked by its name. The runner is a
false one, a small script that answers as the real one.

To see the window as it is, without taking the focus from anyone, there is `tools/window.ps1`, and the variables `OPENGUITEST_STUDIO_*` that open it in a given place.

## Drawing without a graphics card

When the DirectX adapter is the processor, `plain.rs` paints in the place of `egui-wgpu`. It is a plugin of egui that takes what there is to paint, cuts it into triangles and leaves a single callback that draws all of them. Measured on 29 December 2026 with a window of 2850 × 1575: reading a texture smoothed costs some 90 ms for a whole layer, as it is, 6, and only a colour, 2. The library smooths everything. Here what has only a colour does not read any texture, the letters are read as they are, and only the pictures and the letters that are slanted or turned are smoothed. A frame went from 133 ms to some 30, and the picture is the same, point by point.

## Steps as code

`formats/src/code.rs` writes a step as a line of a script. It is what recording in a script uses: `ui_record.rs` gets from the runner the same steps as always, and `put_at` turns each one into lines, that wait in `Recording::code` until the end.
Only what a line says the same as is written: any other step is an error, that the small window shows. In C#Script and C++Script the members go in brackets, `Aliases["App"]["Form"]`, as TestComplete writes them.

`formats/src/to_script.rs` does it with a whole test, with its conditions, its loops and its variables. `LastResult` is only written where somebody uses it: `uses_last` goes back to the steps that may have given it. What has no line of code leaves `Log.Error` in its place, so that the
routine cannot pass having done less than the test. `session_convert.rs` puts it in the script and copies to the project the variables with rows.
