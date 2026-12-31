# OpenGUITest for agents of AI

`OpenGUITestMcp.exe` joins an agent of AI with **OpenGUITest Studio**, by the [Model Context Protocol](https://modelcontextprotocol.io). The agent works with the suite that is open in Studio: it reads it, runs its tests, finds out why they fail, looks at the controls of the application, writes tests and changes them, and goes through a run step by step. Everything that it does is seen there.

It is only a bridge: who does the work is Studio, and who runs the tests, the runner. If Studio is closed, it is opened the first time that the agent needs it, and not before. When the agent ends, Studio stays open.

## Setting it up

The agent opens the program by itself: it only has to know where it is. The installer leaves it in `%LocalAppData%\Programs\OpenGUITest`, unless another folder was chosen. Most agents take this, in the file of their settings, as it is:

```json
{
  "mcpServers": {
    "openguitest": {
      "command": "cmd",
      "args": ["/c", "%LocalAppData%\\Programs\\OpenGUITest\\OpenGUITestMcp.exe"]
    }
  }
}
```

Those with a file in TOML:

```toml
[mcp_servers.openguitest]
command = 'cmd'
args = ['/c', '%LocalAppData%\Programs\OpenGUITest\OpenGUITestMcp.exe']
```

It goes through `cmd` because many agents do not understand the variables of Windows. With the zip, or in another folder, `command` is the whole path of `OpenGUITestMcp.exe`, without `args`. It has to be next to `OpenGUITestStudio.exe`.

**What it can do is chosen in Studio**, in **Settings** → **Agents**, or in `conf\OpenGUITestStudio.ini`. A change counts at once.

| Setting | In `[Agents]` | What it is |
|---|---|---|
| Read the suite | `agents=yes` | Its tests, scripts, tables and logs, and the controls of the programs that it tests. Without it, an agent can do nothing |
| Run the tests | `agent_run=no` | And open the programs of the suite |
| Change the suite | `agent_edit=no` | In the window, without saving. It is seen, and `Ctrl+Z` undoes at once all that a tool did |
| Save what it changes | `agent_save=no` | Only what the agents have changed: when the person has something else without saving, it is not done |
| Folders whose suites it can open | `agent_folders` | Separated by semicolons. Besides those that have been opened in Studio |
| Folders where it can only read | `agent_read_folders` | It neither runs nor changes anything of them, also when they are inside of one of the others |
| Options of its runs | `agent_options` | Those of the [runner](runner.md) that go in all of them, such as `--only-local --hold-documents`, to leave the computer alone |

**A test does all that it says:** it closes programs, writes files and reaches databases, also when an agent runs it. An agent that can change, save and run can do in this computer all that a test can.

What runs is what is saved. Without the permission to save, the agent leaves its changes in the window, the person looks at them and saves them, and then they can be run.

## What it can do

| Tool | What it gives |
|---|---|
| **To know what there is** | |
| `studio` | What is open: the suite, the test and the step in front, what is not saved, and what is allowed |
| `suites`, `open_suite` | The suites that can be opened, and opens one. Not when something is not saved |
| `show` | Puts a test, a step, a routine or a table in front of the person |
| `suite_overview` | The projects of the suite or, of one of them, its plan, tests, scripts, tables, applications, settings and variables |
| `read_test`, `read_script`, `read_table` | The steps of a test, in sentences and with their numbers, or a file of scenarios; a script or one of its routines; and a stored table, or the rows of a database that are kept (`DBTables`), without how it is connected |
| `read_object` | A control that is kept in `Stores` > `Objects`: its properties, those that are compared or all of them, and what it has inside |
| `read_file` | The data of a CSV, or a file or a picture that the tests compare with |
| `read_map` | The aliases of the name mapping, and how each one is recognised |
| `search` | Where a text is: who uses a control, a table or a routine |
| `check` | What would not work, without running it: the problems of Studio and those of the runner |
| **To run** | |
| `run` | Runs the suite, a project or some tests, in the panel of Studio. It can stop at some steps |
| `run_status`, `run_stop` | How the run in progress goes, its errors and messages so far, and how the application is seen; and stops it |
| `debug` | A run that is stopped: its values, evaluates code, changes a variable, and goes on step by step |
| `runs`, `read_log` | The runs of before, also those of TestComplete, and the whole log of a test |
| `failures` | Each error of a run: its test, its step or its line of a script and what it says now, what happened just before and the picture. And, when some tests did not run, after which one the run stopped |
| **To see the application** | |
| `apps`, `open_app` | The programs of the suite and which ones are open, and opens one |
| `app_controls` | The controls of a program, with their texts and the alias that the map gives them |
| `app_control`, `app_picture` | The properties of a control, or the rows of a grid; and how the program, or a control, is seen |
| `app_do` | Uses the controls without a test, to know how the application behaves: writes, chooses, clicks and reads. It needs `agent_run` |
| `map_control` | Puts a control in the name mapping, and says its alias |
| **To change** | |
| `step_kinds` | The kinds of step, and the values of each one |
| `add_steps`, `change_step`, `remove_steps`, `move_steps` | The steps of a test |
| `edit_script` | A script, or a file of scenarios |
| `change_table`, `change_variable`, `change_test`, `change_plan`, `change_project`, `change_app` | A table; the variables and the parameters; the tags of a test; what runs, and in which order; the settings of a project; and how a program is opened |
| `change_object` | An object of `Stores`: what is compared of it, its values, by hand or those that its control has now in the application |
| `create`, `remove`, `rename` | Tests, scripts, tables, scenarios, programs, files, pictures, XML, PDF, objects of the application, events, a name mapping, projects and suites |
| `undo`, `save` | The last change of an agent, and all of them |

- **The number of a step** is the same everywhere: `4/1` is step 1 inside of step 4, counting from 0, as in `--from` of the runner.
- **The agent sees what is not saved**, but what runs is what is in the disk: with something not saved, `run` says so and does nothing.
- **A tool does all or nothing:** when one of the steps that it adds is wrong, none is added, and it says why.
- **After each change it says what would not work** in that file, as the list of problems of Studio.
- **Only the programs of the suite are looked at:** those of `TestedApps` and those that the maps say. While a run is in progress, the runner has them: `run_status` says how they are seen.
- **Only the files of the suite are read or added:** those of its folder, and those of the folders of the settings.
- **Where the person wants a run to stop does not count** in those of an agent, that says its own places.
- **With several copies of Studio open**, each one of its folder, the agents use the first one.
- **The values of the variables of the type Password are not said.** What a step has written in it is.
- The sentences of the steps are in the language of Studio.
- **What only the person does:** the passwords, the rows of a database (`DBTables`), and recording a test.
