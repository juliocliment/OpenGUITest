# OpenGUITest Runner guide

OpenGUITest Runner (`OpenGUITestRunner.exe`) runs TestComplete suites as they are, without TestComplete or TestExecute.

## Usage

`OpenGUITestRunner.exe` does everything, with what it needs in `libs`: `agent.dll`, the library that it loads in the application to see it from the inside; `net.dll`, for `dotNET` in the scripts and to see the applications of .NET from the inside; `agent.jar`, for the applications of Java and for `JavaClasses`; and `library32.exe`, for the libraries of 32 bits that the scripts use. **The settings** come, in this order, from the command line, from `conf\runner.ini` and
from the defaults. The file is not needed.

```powershell
.\OpenGUITestRunner.exe run My_Suite      # by its name, or the path of a .pjs or a .mds
.\OpenGUITestRunner.exe list My_Suite     # the tests that would run
.\OpenGUITestRunner.exe check My_Suite    # what is missing, without opening the application
.\OpenGUITestRunner.exe convert C:\Old\My_Suite.pjs C:\New    # a copy of an old suite, in the format of now
.\OpenGUITestRunner.exe --help
```

`run` runs the tests, and nothing else. It does not reset databases, start services, or open or close the application: the tests do that, if they say so, or whoever launches them.

- **The application** is the one that the name mapping says. The one that is open is used, whether a test opened it or not. If there is none, the step waits for as long as the project says, and fails.
- **If the application is already open** and a test opens it, it is not opened again, as in TestComplete: a warning says so, and the one that is open is used. Only the copies of that same file count. `TestedApps.App.Run(2)` opens those that are missing to be two, and `Run(1, true)`, or *IgnoreRunning* in the step, another one whatever there is. `Close` and `Terminate` end all its copies.
- **With the session of Windows locked**, or with its lock screen over everything, the tests go on, and each one has a warning in the log: what needs the screen does not work, and in the programs of WPF each text takes some seconds more and the menus do not open.
- **`TestedApps` opens what it says:** programs, with their working folder, and `.bat` files, which are waited for at most as long as a control.
- **Scripts of JavaScript, JScript and VBScript** (`.js`, `.sj`, `.svb`), and of C#Script and C++Script (`.scs`, `.scpp`), that are JScript with another name, run with the engines of Windows: nothing has to be installed. A Windows that does not have one says so, and runs the rest. JavaScript is that of 2017: classes, `=>`, `async` and `require("Unit")`, but not `?.` nor `{...object}`.
- **Scripts of Python** (`.py`) run with the Python that is installed, 3.8 or later: the one that `--python` says or, without it, the last version that is installed. The last 3.x is the best one; TestComplete brings 3.13, in case a script needs the same. `OpenGUITestRunner python` says which one is used. The units are modules: `import Tools`. What an installed package has can be used too. The one inside of TestComplete is not used.
- **In all of them:** the expressions and the code inside a keyword test are of the language of its project; a pause can be made inside, with `--debug`; and a loop without end is cut when the time of the test is over. An object that does not exist is an error in the log and the script goes on, as in TestComplete: a `try` does not see it; an `async` routine that fails is a warning, where TestComplete says nothing. A unit with a syntax error is a warning, and the rest runs: in TestComplete nothing would run. They are not run with `only_local` nor with `files`, because what they do cannot be watched.
- **Scripts do everything they say:** close other programs, copy and delete files, connect to databases and services. With Excel installed, Excel is used; without it, workbooks can still be read, but not saved.
- `--retry`, or `retry=yes` in `runner.ini`, runs the tests with errors again at the end, each one preceded by what opened the application: the earlier project that began by doing it, whole, or, when its own project does it, only the test that opened it, and the one that closes it goes after. What the
  others of its project prepare, such as signing in, is not done again: it has to be in the test that opens the application, or in a project of its own. It says which ones always fail, which ones are unstable and which ones could not be repeated, because what goes before them stopped the run; the exit
  code is still 1. What they changed in the database the first time stays changed.
- `--no-wait` ends with code 3, without touching anything, if there is another run in progress.

**To leave alone the computer** of whoever runs the tests there are four options. None is used unless it is asked for:

| Option | In `[Isolation]` | What it does |
|---|---|---|
| `--printers A,B` | `printers` | The application only prints on those: what it sends to another one goes to the last |
| `--hold-documents` | `hold_documents=yes` | The documents and pages that it opens with other programs are noted down, without opening them. A test that waits for the browser will fail |
| `--files <folder>` | `files` | What the tests write out of the folder of the application goes there, and is found there afterwards |
| `--only-local` | `only_local=yes` | The tests do not reach databases or services of other computers. What the application does by itself is up to the firewall |

**When something fails**, what the project and its suite say is done (see [Whose settings are followed](#whose-settings-are-followed)). `--on-error` chooses it for the whole run: `suite` stops everything at the first error,
`project` skips the rest of its project, `test` leaves only that test, and `continue` goes on with everything. The remaining tests appear as not run in the report and in JUnit. When stopping, the clean-up or closing tests do not run either.

If the run goes on after a failure, the windows that the test left open stay as they are. `--close-windows` closes them before the next test, which may change the result of those that follow.

**A keyword test with a kind of step that is not known here** runs the other ones. The unknown one is an error in the log when the test gets to it, and counts as any other for what to do after an error. The steps that it contains are not run, nor the `Else` that follows it, and a step that uses its last result ends the test, because nobody knows what it would have been. `check` says these steps before running anything. A step that is turned off does nothing, whatever it is.

**Controls that are not in the name mapping.** Inside a program or a control that is in it, they are looked for by their Delphi name, and the log says so once per project. When each project ends they are added to its map
(`.tcNM`), with the name that the tests use, if looking for them by their class and name leads to the same control. With `--keep-map` (`fill_map=no`), or if the file is read-only, the map does not change.

**Controls that have changed (self-healing).** With `--heal` (`heal=yes`), or `/SelfHealing:On`, when the wait for a control of the name mapping ends and it is not there, the one that is most like it is used until the run ends:

- It is looked for only next to where it was, inside of what contained it, among those that can be seen, have its class and its kind, and are not in the map with another name.
- The texts by which it was recognised have to be alike: `btnSave` is now `saveButton`, or `Customer` is `Customers`. A name with one more word, as `Delete` and `Delete all`, or with another beginning, as `Connect` and `Disconnect`, is another control. When they do not decide, the picture of the control that the name mapping keeps does, if it is still there: another text or another colour is another control.
- When neither of them points to only one, nothing is chosen, and the step fails as always.
- The log has a warning, *Object 'Save' was replaced with a similar object*, that says by what it was looked for and what it has now. The name mapping does not change: in Studio, **Take it to the name mapping**, in the detail of that warning, does it.

It is off by default: a test that fails because a control has changed may be right. TestComplete chooses only with the picture.

**What a run leaves**, with `--formats`, one, several or `all`: `tclog` (the log, in the format of TestComplete), `html` (`report.html`), `junit` (`junit.xml`), `log` (`log.txt`, the same as the console), `tclogx` and `htmlx`
(those of the TestExecute plugin; both together, `testexecute`). By default, `tclog,html,junit`.

**Where:** in the `Log` folder of the suite, one folder for each run, as TestComplete does; when `--project` chooses a single project, in that of the project. The run is also added to its list (`Suite.pjs.tcLogs` or
`Project.mds.tcLogs`), so the runs of both programs are seen together in TestComplete and in Studio. With `--results <folder>`, the rest goes to that folder and `tclog` stays in `Log`.

The messages of that log are the sentences of TestComplete, so that two runs can be compared line by line. Those of OpenGUITest, which say on which control, are in the details, and are what the console, the report and Studio show.

**If TestComplete has the suite open meanwhile**, the run does not appear there: TestComplete writes its list as it had it in memory, and removes what has been added. The runner warns about it. To see the run, close the suite in
TestComplete, execute `OpenGUITestRunner logs <suite>`, which adds the missing ones again, and open it again. The log is not lost: it is still in its folder.

**Time limit of a test**, with `--max-test <minutes>` (no limit by default): after it, the test fails and the next one runs. Some loops in tests never end if the application is waiting for something. When the settings of the projects are
followed, the one that an entry of the plan has in TestComplete also counts, and that of each project in its suite. As there, going over one of those is only an error: the test goes on, unless `OnTimeout` says that it ends. That of a group of the plan is for all that it has inside, and counts from its first test.

**Time limit of the whole run**, with `--max-run <seconds>` (no limit by default), or `max_run` in `runner.ini`: after it, the test in progress fails and nothing else is run or repeated. The time spent waiting for another run
to end does not count. It is what `/Timeout` does in the command line of TestExecute. Both limits are checked between steps, lines and pauses: something that does not return, such as a database query, is not interrupted.

**With the real mouse and keyboard:** `--input physical` moves the mouse and types as a person would, like TestExecute. Nobody can touch the computer meanwhile: moving the mouse, or the Pause key, stops the run. It does not
start with the session locked. By default (`direct`), clicks and keys are sent to the application and the computer is free. It can also be set with `input` in `[Run]`. If a list does not open when it is clicked, it is opened with a
message and a warning is left.

**Sleeping and locking:** during a run the computer does not go to sleep or turn off the screen, so it is not locked for being idle either. No setting of Windows is changed, and everything goes back to normal at the end. It does
not prevent anybody from locking it with `Win+L`, and maybe not a policy of your organisation either. When the session is locked, each test says so in the log with a warning,
before its first error if it happens in the middle, and there is a message when somebody signs in.

**Environment variables that are missing:** if the path or the working folder of a program of `TestedApps`, or the file of some data, names one that Windows does not have, the error says so first, with its name: *The environment variable
%Home% is not defined on this computer*. In the parameters it is a warning, and the program is opened. After defining it, the program from which the tests are run has to be opened again.

**Status window**: it appears at the top right. It turns red with the first error of the test in progress, and says how many there are. With Ctrl pressed it can be dragged, and it stays there for the next times; Ctrl and a double click return it to its place. `--window` chooses a corner (`top-right`, `top-left`, `bottom-right`, `bottom-left`), a point (`x,y`) or `no`.

It has two buttons. **Pause** waits before the next step, or the next line of a script, and **Resume** goes on: that time does not count for the limits of the test, of the project nor of the run, but it does in how long the test has taken. In a run of Studio it is the same pause as that of its bar: it shows the step and the values, and it goes on from any of both. Of a run that Studio did not begin, it only says that it is paused. The one that **aborts the run** asks for a second click, because the window is over others: the test in progress ends with the error `aborted by the user`, the others do not run, and the exit code is 1. The rest of the window lets clicks through. With `--input physical` there are no buttons: moving the mouse already stops the run.

All of this can be fixed in `conf\runner.ini`, in the folder of the program. While it is not there, it is a copy of `conf\runner.example.ini`, which explains each setting and says which option it corresponds to. It can also be changed in the settings window of Studio, which runs the tests with the same ones.

`--project`, `--test` and `--skip` choose projects and tests of the plan. What is not in it can be run too:

- `--item "KeywordTests|Name"`, `--item "Script|Unit|Routine"`, `--item "Scenarios|Feature"` or `--item "Scenarios|Feature|Name"`: that test, that routine or those scenarios, instead of the plan. It can be repeated. Parameters take their default value; a routine that needs one is not run.
- `--tags "@fast and not (@web or @slow)"`: the tests and the routines with those tags. As in TestComplete, those of a routine are in the comments right above it, `// @fast @web`, and capital letters count. A `not` takes also what has no tags.
- `--variable name=value` and `--suite-variable name=value`: another value for a variable of the projects or of the suite, only during that run. It has to fit the type of the variable; if the variable does not exist, it does
  during the run, as a text.

`--quiet` removes the status window. The exit code is 0 if everything goes well, 1 if a test fails, 2 if it could not run and 3 if there was another run in progress.

### Suites of older versions

A suite that TestComplete 11 or an earlier version wrote is in another format, and cannot be run. `convert` makes a copy of it in that of TestComplete 15. One of 12 or 14 is brought up to date in the same way. TestComplete is not needed.

```powershell
.\OpenGUITestRunner.exe convert C:\Old\My_Suite.pjs C:\New
```

- **The original does not change.** Everything in the folder of the suite, or of the project, is copied to the other one, that has to be new or empty. The runs that are in a folder `Log`, when there is nothing of the suite with them, and the folders of a version control, such as `.git`, are not: they stay with the original.
- **The copy does not touch the original:** a path of a list, of a tested application, of a picture, or of the data of a variable or of a database, that led to the folder of the original leads to the copy, and the summary says in which files. **What is written in the scripts and in the steps does not change:** a script that says `C:\Old\data.txt` still uses it. The summary says which files name that folder, and how many times; they have to be looked at by hand. It does not look in the files that are not of TestComplete, as an `.ini` or a `.udl`, nor in the scripts that are not in UTF-8.
- It converts the suites, the projects, the lists of scripts, of tests and of the stores, the tested applications, the events, the keyword tests and the name mapping. What is not converted is copied as it was, and is said, with why: a test with a step that has something that is not known, a stored object (`.tcObject`), a file that is not in UTF-8, and the low-level procedures, that are not supported.
- **At the end it says** what it has converted; what it could not; the files that the suite names and are not in the disk; those that are named and not copied, because they are out of the folder or in one that is not copied; and what the old files said and the new ones do not. Most of the latter is what TestComplete leaves out too, as the settings that it does not have any more.
- Settings that the project did not have are not added. One makes a difference, and is said: without *Ignore overlapping window*, a window over the application is not an error here; TestComplete puts that it is when it opens the project.
- TestComplete does not convert a suite when one of its files is missing. Here the rest is converted.
- **The name mapping** of TestComplete 11 or earlier is converted too. TestComplete leaves it as it was, so there is nothing to compare it with, and the summary says it.

It ends with 0 when the copy has everything, 1 when something could not be converted, is not in the disk, is not copied or still names the folder of the original, and 2 when there is no copy: the folder has something, or the suite is already in the format of now.

### Whose settings are followed

With `--settings project` (the default), those of each project and its suite, as TestComplete does:

| Setting | What it does |
|---|---|
| Auto-wait timeout | The longest wait for a control. Also with the runner's own settings. `--wait` changes it for all projects |
| Delay between events | Pause after each click, key or order to a window. Setting a text (`SetText`, `wText`) does not count |
| On error | Go on, leave that test or stop the project; stopping also cuts the test. A test of the plan can have its own |
| Stop on error of the suite | If a project fails, the following ones do not run |
| Ignore unexpected window | If a modal window still prevents an action when the wait ends, it is an error. When the run does not have to stop, the window is closed: by pressing the control with the focus, `Esc`, `Enter` and its close button, in that order; then the action is done. If it does not close, everything stops (with `--on-error`, only that test). When checked, the action is lost and nothing is said |
| Stop execution | With an unexpected window, everything stops. Not with `--on-error`: the window is closed, and the run goes on or stops as that option says |
| Ignore overlapping window | When not checked, if another window of the application covers the point to be clicked, it is an error and everything stops; with `--on-error`, only that test and what the option says. When checked, the control is clicked |

"On object recognition error" is not told apart: according to the documentation of TestComplete, it only counts when "On error" is to go on, and not for objects of the name mapping. Nor is "Stop and rerun current item": it leaves the
test, without repeating it.

With `--settings own`: no pauses, no window is closed, and the run stops as `on_error` says. `--on-error`, or `on_error` in `runner.ini`, always goes first.

**Pictures:** `--pictures errors` (the default) keeps one in the first three errors of each test; `log`, in everything that is logged; and `steps`, also before each click, key or text, like the Visualizer of TestComplete. Actions
are always logged, with the point that is clicked, the key, the full name of the object and, with `steps`, its frame in the picture. What is typed is logged, except in boxes that hide it. Pictures go to `pictures\` as they are
taken, and equal ones are kept once. A picture of a 1592×1034 window delays the test by about 40 ms and takes about 400 KB. With several windows open it takes longer: in a complete suite, about 260 ms on average. There are at most
1000 per test. The `.htmlx` has them inside.

There is no need to leave the mouse free: clicks are sent to the application as messages.

### Jenkins

There are two outputs, that can be asked for together:

- **Standard:** `junit.xml`, for the `junit` step. With the JUnit Attachments plugin, the pictures appear too.
- Each error says in which test and step it happened: in `report.html`, counting from 1; in `junit.xml`, as the property `error.N.steps` (`Test 2/0 > Inner 4`), counting from 0 and including disabled steps.
  If a table fails, `error.N.table` says which file of the results has what the control contained (`tables/3-12.json`: `{"columns":[…],"rows":[[…]]}`). It is not there if it had more than 5000 rows or had already changed.
- `junit.xml` also says when the run and each test began (`timestamp`), and which projects ran (`projects`, separated by `|`).
- **That of TestExecute:** `--formats testexecute`, the files that its Jenkins plugin reads (format of version 14.10 and later). Tests that did not run appear with a warning, because that format has no such state.
  `--export-log <file>` chooses the name and, with `.mht`, leaves the page and its pictures in a single file, that a browser opens; `--no-summary` leaves the summary out of the `.htmlx` or the `.mht`, as `/NoSummary`.
- **A run that has already ended:** `OpenGUITestRunner export <folder of the run> <file>`, in the format of the ending of the file: `.html` (a single file, with its pictures), `.pdf` (Microsoft Edge makes it, or Google Chrome), `.mht`, `.htmlx`, `.tclogx`, `.xml` (JUnit) or `.txt`. It uses what the run left; what is missing is made by Studio, that gives it the messages (`--messages`).
- **A short summary:** `--export-summary <file>`, as `/ExportSummary`: the JUnit of TestComplete, with each project apart, its tests and their errors, and without those that did not run.

The runner also accepts the command line of TestExecute, with its exit codes (0 right, 1 with warnings, 2 with errors, 3 could not run, 4 cut by `/Timeout`), and its own options can be added:

```powershell
OpenGUITestRunner.exe Suite.pjs /run /exit /project:P /test:"Group|Test" /ExportLog:r.tclogx --results r
OpenGUITestRunner.exe Suite.pjs /run /exit /project:P /unit:Tools /routine:Clean /PrjVar:user=john
```

Some arguments are accepted and do nothing here, and a warning says why: `/EnableModule`, `/agpatcheroff`, `/ForkLimitUnlimited`, `/ForkLimitBrowser` and `/RestServerPort`, whose service is only of TestComplete (the runner has [its own](#following-a-run)). `/install` and `/uninstall` are an error: their plug-ins only work inside of TestComplete.

**In a freestyle job that has the step "TestComplete Test"**, an "Execute Windows batch command" takes its place. The steps before and after it stay as they are:

```bat
"C:\OpenGUITest\OpenGUITestRunner.exe" run "%WORKSPACE%\MyProjects\Suite.pjs" --quiet --results "%WORKSPACE%\openguitest\%BUILD_NUMBER%"
```

- In its **Advanced**, "ERRORLEVEL to set build unstable" has to be `1`: a test that fails makes the build unstable and the next steps run, as with the plugin. Without it the job ends there. With this order the warnings are 0; with `/run`, as TestExecute, they are 1.
- After the build, "Publish JUnit test result report" with `openguitest/${BUILD_NUMBER}/junit.xml`, and "Archive the artifacts" with `openguitest/${BUILD_NUMBER}/**`, that keeps `report.html` with its pictures. Its style is also in `report.css`, next to it: Jenkins blocks the one inside of the page. It has a summary, a table of tests and, with a click in one, the tree and its log; it needs no scripts. To go to the step that failed, download the files and open their `junit.xml` in Studio, with **Run** → **Open a log…**.
- The program needs a desktop. `echo %SESSIONNAME%` in the job has to say `Console` or `RDP-Tcp#…`: with an agent that is a service of Windows there is none. The plugin opens a session by itself in some cases; this program does not.

**Slow nodes.** Tests do not depend on time: before each action the runner waits until the application is free, for as long as it is working. What does have a limit is giving up when something does not appear. On a node short of
resources, `--patience 3` (or `patience=3` in `runner.ini`) multiplies those limits; tests that go well do not take longer. If there are very long tests, raise `--max-test` too.

Each project has in its `.mds` the longest wait for a control ("Auto-wait timeout"), and that is what is used. In those that do not have it, 10 seconds, which `wait` changes in `runner.ini`. `--wait` goes before all of them. The
patience multiplies both. Besides the pause between actions of each project, the runner always waits until the application finishes the step.

**The pace.** Each click, key or order lasts at least 400 milliseconds, so that a run can be followed. All that it needs is inside of that time: finding the control, what the application takes to attend it and the pause of the project. A slow application, or a project
with a longer pause, does not wait for anything else. `--pace`, or `pace` in `runner.ini`, changes it; with 0 it goes as fast as it can, that is better in a server where nobody looks. It does not count with `--input physical`, and no test needs it to go well.

To continue a test half way, with the application already open at the right point:

```powershell
.\OpenGUITestRunner.exe run <suite> --project <project> --exact "<test>" --attach <process> --from 4/1 --to 6
```

`--attach` is only needed if several are open. `4/1` is step 1 inside step 4, counting from 0, as in `error.N.steps` of `junit.xml`. `--to` is optional. A test cannot begin or end inside a loop, and the variables have their
initial value: what the skipped steps calculated is not there.

To imitate a slow node on a fast computer, `--cpu 25` leaves the application 25 % of a core. It is useful to find steps that only work when the application is fast. It does not imitate a slow disk or database.

**Limitations with Jenkins.** It has not been tested in a real installation. The plugin looks for TestExecute in the Windows registry (`HKLM\SOFTWARE\SmartBear\TestExecute\<version>\Setup`), so by itself it does not find this
program. The Jenkins agent needs an open Windows session.

### Continuous integration

Any system that runs an order of Windows and reads JUnit can be used: the exit code is 1 when a test fails, and `junit.xml` says which ones.

**The computer that runs it.** It has to be Windows. Suites that open no windows, such as those that only calculate, compare files or ask a service, also run in a service without a desktop. The tests of an application need a session of Windows that is open: the agent of the system has to be started in it, and not as a service. The machines that GitHub lends, `windows-latest`, have one: the suite of the example, with its windows, runs there in each version. With `--input physical`, that session cannot be locked either.

**GitHub Actions.** The repository has its own action. It downloads OpenGUITest, runs the suite and writes the tests that failed in the summary of the job:

```yaml
jobs:
  tests:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: juliocliment/OpenGUITest@main
        with:
          suite: Tests\Shop.pjs
          arguments: --project Till --retry
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: results
          path: openguitest-results
```

| Input | What it is |
|---|---|
| `suite` | The `.pjs` or the `.mds`, from the folder of the repository |
| `arguments` | More options, as in the command line |
| `version` | Which version of OpenGUITest, as `0.4.1`. Without it, the last one. Better a fixed one, so that a new version does not change what the tests say |
| `folder` | One that is already in the computer, instead of downloading it |
| `results` | Where the results go: `openguitest-results` by default |
| `fail` | With `no`, a test that fails does not make the job fail. A suite that cannot run always does |

Its outputs are `results`, the whole path of that folder, and `code`, what the runner ended with.

**The others** can call the script that the action uses, [tools/ci.ps1](../tools/ci.ps1), copied to their repository: `-Suite`, `-Arguments`, `-Version`, `-Folder`, `-Results` and `-Fail` are the same. It works with Windows PowerShell 5.1 and with PowerShell 7.

GitLab, with a runner of Windows, in `.gitlab-ci.yml`:

```yaml
tests:
  tags: [windows]
  script:
    - powershell -ExecutionPolicy Bypass -File ci.ps1 -Suite Tests\Shop.pjs -Version 0.4.1
  artifacts:
    when: always
    paths: [openguitest-results]
    reports:
      junit: openguitest-results/junit.xml
```

Azure Pipelines, in `azure-pipelines.yml`:

```yaml
pool:
  vmImage: windows-latest
steps:
  - powershell: .\ci.ps1 -Suite Tests\Shop.pjs -Version 0.4.1
  - task: PublishTestResults@2
    condition: always()
    inputs:
      testResultsFormat: JUnit
      testResultsFiles: openguitest-results/junit.xml
```

Bamboo: a "Script" task with that same order, and a "JUnit Parser" task among the final ones, with `openguitest-results/junit.xml`.

The script and the action are tested in each version with the suite of the example. The examples of GitLab, Azure Pipelines and Bamboo have not been tried in those systems.

### Following a run

A read-only API, at `http://localhost:11437`, or in another port when some program has that one (the run says which, in its first lines: `status port: 54321`): it only answers while the run lasts.

| | What it gives |
|---|---|
| `/status` | Test, action in progress and how long it has taken, results, errors and warnings so far, last messages, process of the application (`app_pid`) and folder of the results (`results`), where everything is after the run |
| `/log` | The messages of the log, each one with its number, test, level, detail and, in the errors, the steps where it was. `?after=120` gives only those after that number: with the `last` of each answer, nothing is lost nor read twice. `?level=error` gives the errors, and `?level=warning`, the warnings too. The last 10,000 are kept: `first` says from which one |
| `/windows` | Open windows of the application |
| `/picture` | Screenshot of them, in PNG |

```powershell
Invoke-RestMethod "http://localhost:11437/log?level=error" | % messages      # what has failed so far, and where
```

### Data, PDF and keys

- `Log.File` copies a file to the results and returns where it is; `Log.Link` only writes an address or a path. Both are in the report, and in the log of TestComplete.
- **Data-Driven Loop** does its steps with each row of a variable of the test: `DB Table`, with a CSV file, a sheet of an Excel file, or a table or a query of a database, or `Table`. A step can take a column as any of its values (*Table Data* in TestComplete). Excel files are read without Excel nor any
  provider; databases, through ADO, with the connection string of the variable and a provider of 64 bits that is installed. The first and the last row are counted from 1. In code, a column is `KeywordTests.Test.Variables.Name.Value("Column")`. The file is read again when the loop begins.
- **Go to Label** goes to any label of the test, also inside of a loop or of a condition: what is left of those steps is done once, and the test goes on after them. It leaves a `Try` without its `Finally`, as in TestComplete.
- **Load from File** and **Save to File** use the encoding that the step says: a file in UTF-8 that is read as ANSI comes out broken. The folder has to exist.
- **Compare Files** and `Files.Compare` accept paths, or names of `Files`. A difference is a warning, unless the step says another thing, and a file that is missing is an error. Its `HashValue` is the one of TestComplete, that the warning says: with it, that difference is allowed.
- **Send Request** leaves the answer as the last result, with `StatusCode`, `StatusText`, `Text`, `AllHeaders`, `GetHeader` and `SaveToFile`; "Save to File" writes its text. In the status code, 0 accepts those from 200 to 206, -1 any, and another number only that one.
- **Excel - Write Value**, **Excel - Add Row** and the other two do not need Excel. Only `.xlsx` files are written, and what is not changed stays as it was. The results of the formulas are calculated by Excel when it opens the file: until then, a step
  reads the old ones. **Excel Checkpoint** compares the values of all the cells.
- When a file or a cell that has to be read is not there, the test ends, unless a `Try` catches it. What goes wrong in the others is an error in the log, and the test goes on.
- What was measured in TestComplete, and what is different here, is in [internals/testcomplete.md](internals/testcomplete.md).
- **XML Checkpoint** and `XML.Name.Check` compare a stored document with a file, an address or an object with its `xml`. It follows the options of the stored one, except the longer log. The order of the attributes, the comments and the declaration count, as in TestComplete; the spaces between the
  nodes do not. While they are not the same the file is looked at again, until the longest wait is over.
- **Database Table Checkpoint** and `DBTables.Name.Check` read a table or a query again, through ADO, and compare it with the stored rows: by the key columns or, without them, in their order. Numbers are compared as such. A row that is only in the database is said by the number of rows. The provider has to be of
  64 bits: that of Access of Windows (`Microsoft.Jet.OLEDB.4.0`) is only of 32, and also fails in the 64-bit TestComplete. `OpenGUITestRunner rows` reads the data of one that comes through its input, and is what Studio uses.
- `DDT.ExcelDriver` and `DDT.CSVDriver` go through the rows of a sheet or of a `.csv`, whose first row has the names of the columns. In a `.csv`, the separator is the most frequent one in that row: comma, semicolon or tab. A
  project variable created with the type `Table` is filled from the script.
- Variables of type `Password` only give their value to `SetText`, to `Keys` and with `DecryptedValue`; in the log and everywhere else their name appears. The value is read from the project, where it is as TestComplete 15 writes it;
  if it cannot be read, the test fails and says so.
- `Project.Variables` and `ProjectSuite.Variables` can be gone through with `VariableCount`, `GetVariableName`, from 0, `GetVariableType`, `GetVariableDefaultValue`, `GetVariableDescription` and `GetVariableCategory`; the variables of a test, `KeywordTests.X.Variables`, only have `GetVariableDefaultValue`. `AddVariable` is an error when there is already one with that name, as in
  TestComplete.
- What goes wrong in a `Try` is done with its `Catch`, and there the last result says what it was; the test goes on. `Finally` is always done, and without a `Catch` the error goes on after it.
- `ProjectSuite.Variables` are shared by the projects of a run: what one leaves in them, the next one finds. They are not written to the file. A project that is run without its suite has none.
- `aqString`, `aqConvert`, `aqDateTime`, `aqFile`, `aqFileSystem`, `aqObject`, `aqUtils`, `aqEnvironment`, `aqPerformance` and `aqTestCase` work as the documentation of TestComplete says. Those that change the computer (time,
  language, network drives, restarting) are left out on purpose; `check` lists what a script uses and is not there, under **Not implemented**.
- Copying and moving files does not overwrite, as in TestComplete: if there is one already, the new one is called `Copy of …`, unless the third value is `False`.
- `MainMenu.Click('File|Open')` chooses in the menu of a window, without opening it. It understands those of Windows and those of Delphi; those of Delphi have not been tested.
- **Compare Pictures** and `Regions.Compare(one, other, transparent, mouse, report, pixels, message)` accept `.png` files, names of `Regions`, controls and pictures of a script. `pixels` is how many may be different. When they are not the same, the log has both and where they differ.
- `Utils.Picture` is an empty picture, with `LoadFromFile`, `SaveToFile`, `Size`, `Pixels`, `Compare` and `Difference`. `SaveToFile` writes PNG, JPEG, BMP, TIFF, GIF or ICO, by the ending of the file or as `CreatePictureConfiguration` says; a BMP of 8 bits or fewer is an error. The pictures of the log are always PNG, and `Log.SetDefaultPictureConfiguration` with another format says it in the log. `Utils.Point`, `Utils.Rect` and `Utils.Size` only have their numbers.
- `Sys` also says `HostName`, `UserName`, `DomainName`, `CPUUsage`, `MemUsage` and `OSInfo`, with its name, version, folders and versions of .NET; and `Sys.Desktop`, its `Width`, its `Height` and where the mouse is.
- **`Storages`** keeps values in an INI file, in one of XML, in a binary one or in the registry, in sections one inside of another. The files are the same, byte by byte, as those of TestComplete. With `--away`, the registry is only read.
- **`TestedApps`** can be changed by a script: `Add`, `Delete`, `Clear`, `Find`, `Items(i)` and, in each program, its path, its parameters, its folder, `Launch` and `Count`, that `RunAll` uses. It lasts until the end of the run: the file of the project stays as it is, while TestComplete saves it. `RunAs` is not implemented.
- **`ADO.CreateADODataSet`, `CreateADOTable`, `CreateADOQuery` and `CreateADOStoredProc`** go through their rows and change them: `Locate`, `Sort`, `Filter`, `Edit`, `Append`, `Post`, `Delete`, `LoadFromFile`, `SaveToFile`… A connection never opens the window of the user and the password: they go in its text or in `Open`. `Lookup` gives what the row has without going to it; `FindFirst`, `FindNext`, `FindPrior` and `FindLast` go through the rows of `Filter`, also when it is not in use.
- **`WMI`** starts a process and writes in the log the variables, the disks, the processors, the programs or the last events of this computer.
- **`aqObject.SaveObjectSnapshotToFile`** saves a program, a window or a control in the XML of TestComplete, with what it has inside if it is asked for. Their methods and the level of the last value are not used.
- **`Win32API`** has the constants, the functions and the structures of Windows, and **`DLL`** calls any other library: `DefineDLL`, `DefineProc`, `DefineAlias`, `DefineType`, `Load` and `New`, also by what `DefineEnvironment` gives. Those of Windows that end the program or the session are refused.
- **What a library takes and gives**, besides numbers and texts: `vt_bstr`, `vt_variant`, `vt_cy` and the number that `DefineType` gives, and any of them with `vt_byref`, as `vt_byref or vt_i4`. What a function leaves by reference comes back to the variable in DelphiScript and VBScript; in the other languages, only in something of `DLL.New`, as in TestComplete. A variant can have a list, but not an object, and a structure cannot have a `vt_bstr` or a
  `vt_variant` inside. `vt_dispatch` and `vt_clsid` are not implemented.
- **A function that calls back can call a routine of the script**, that TestComplete does not have. A function of Windows is given its name: `Win32API.EnumWindows('Unit1.EachWindow', 0)`. In JavaScript, JScript and VBScript it can also be a function. For a library it is said what the routine takes and, at the end, what it gives, as in `DefineProc`: `Lib.EnumWindows(DLL.Callback('Unit1.EachWindow', vt_ptr, vt_ptr, vt_b4), 0)`. In 32 bits it has to be `stdcall`, as the functions
  are. A routine that fails is not called again, and its error is that of the function. It is only run while a function of its library is running and from the same thread: otherwise it is not, and the next function that is called writes an error in the log. The functions of Windows that keep the routine for later, as `SetTimer`, do not take one.
- **The libraries of `DLL` can be of 32 or of 64 bits:** it is seen when they are loaded, and the script is the same. Each kind is loaded in a program of its own, without a window: `library32.exe`, next to the runner, and another `OpenGUITestRunner.exe`. If one fails, the test has an error and goes on, and the library is loaded again when it is
  needed, without what it had. Of those of Windows, that are in both kinds, the one of 64 is loaded, unless the script says `DLL.DefineEnvironment(True)`. A structure is given with its texts and with the other ones that it says where they are, and what the function leaves in them comes back when it ends; a place that a library
  gives as a number is only good for that library, and not for `Win32API`.
- **`dotNET`** has the types of .NET Framework 4, that comes with Windows: `dotNET.System_IO.Path.Combine('a', 'b').OleValue`. As in TestComplete, the points of a namespace are `_`, the constructors are `zctor`, and several methods with the same name end in `_2`, `_3`… A text, a date or a decimal is
  given as an object, with its value in `OleValue`. The libraries that the project adds in `CLR Bridge` are there too, by their name or their file; one that cannot be read is a warning. They are loaded in 64 bits, whatever `Preferred architecture` says. What TestComplete does wrong is not copied: there, a whole
  number is not taken by a method that asks for a decimal.
- **`JavaClasses`** has the classes that the project adds in its page `Java Bridge`, with their folders and their `.jar` files: `JavaClasses.java_util.ArrayList.newInstance()`. The points of a package are `_`, the constructors are `newInstance`, and several methods with the same name end in `_2`, `_3`…: first those with less parameters and, with the same number, by the names of their types. Numbers and yes or no are given as they are; the rest are objects, also a text, with their value
  in `OleValue`, and an array has `Items(i)` and `Length`. An exception of Java is an error of the script, with its class and what it says. They are in a Java of its own, 8 or later, that is opened the first time and lasts as long as the run: the one that `--java` says or, without it, that of `JAVA_HOME`, the one that is installed or that of the `PATH`. Without Java it is an error, except for the text of a PDF with PDFBox. A class that cannot be
  found is a warning. TestComplete says that it does not read `.jar` files that are signed; here they are read.
- **`slPacker`** makes `.zip` files, and `SaveDumpToFile` of a process saves its memory for a debugger.
- **`Regions`** is changed by a script as `Files` is, with `AddPicture`; `Find` and `FindRegion` say where a picture is inside of another one, and nothing when it is not there. `Compare`, `Difference` and `Find` of a picture, and `Check` of one of `Regions`, take a mask as their last value: what is black in it is not looked at. It has to measure the same. A picture has also `GetRect`, `Stretch` and `SaveToClipboard`.
- `FindAll`, `FindAllChildren`, `FindEx`, `FindChildEx` and `WaitChild` work with `Sys` and with any process, window or control; `Sys.WindowFromHandle` and `Handle` go from one to the other. `Sys.Desktop` gives the active window, the one with the focus and the one in a point. Its `MouseDown`, `MouseUp`, `KeyDown` and `KeyUp` always use the real mouse and keyboard, also without `--input physical`: whoever uses the computer sees the mouse move. What a test leaves pressed is released when it ends.
- **`Runner.CallObjectMethodAsync(object, method, …)`** and **`SetObjectPropertyAsync(object, property, value)`** go on while the program does it, so that the script can close the window that a method opens. `WaitForCompletion(milliseconds)` waits, with -1 for as long as it takes; `Completed` says whether it has ended, and `ReturnValue` what it gave, but for an object. They are for the methods of the
  program: what TestComplete adds, as `ClickButton`, already does not wait for the window that it opens. What goes wrong is an error when the script asks how it ended or, if it does not, at the end of the test.
- `ChildCount` and `Child(i)` give what is directly inside of any process, window or control.
- `aqHttpStatusCode` has the codes of HTTP by their name, as `aqHttpStatusCode.NotFound`.
- **Push Indicator Text**, **Pop Indicator Text** and `Indicator` write in the status window, instead of the action in progress. The text lasts until it is taken out, also in the next tests.
- **`Objects.X.Check(control)`** compares a control with one that the project keeps, with its properties and what it has inside. It is looked at again until it is the same or "Auto-wait timeout" is over; then it is an error of the test, that says each property with what it has and what
  it should have. A property that cannot be read, and a control that is not there, are never the same. `Objects.Compare(control, "X")` says it at once, and when it is not the same it is only a warning.
  - `Objects.Save(control, "X", those that are wanted, those that are not, with what is inside)` keeps one, and `Objects.Update(control, "X")` puts in it the values of now. Only one of the two lists of names, separated by `;`, can be given. Without any, everything is kept, as in TestComplete: also `Handle`
    and what changes each time, so it is better to say which ones. They go to the project at once, as what is added to `Files`, unless `--away` says another folder. A new one never takes the file of another: its own has a number.
  - A stored one has `Name`, `ChildCount`, `Children(i)`, `ChildByName`, `PropertyCount`, `Properties(i)` and `PropertyByName`, with their `Name` and their `Value`.
  - Of WPF, what the accessibility shows is kept: the panels that only arrange others are not there, and an object that TestComplete stored with them is not the same.
- `Files.X.Check(file)` compares with a file stored in the project: a difference is an error of the test. `Files.Compare(one, other)` compares any two files, byte by byte: a difference is a warning, unless its last value says another thing.
- `Log.Picture(picture, text, details)` keeps the picture in the log, whatever `--pictures` says, and returns the path of its file. It accepts a control, `Sys.Desktop` (everything on the screens, of any program) or the result of
  their `Picture(x, y, width, height)`. With the session locked there may be no desktop to capture: an error is logged and the script goes on.
- **Two copies of the same program:** `Sys.Process('App')` is the one that was opened first, and `Sys.Process('App', 2)` the next one; `Sys.WaitProcess('App', 1000, 2)` waits for it. When the first one ends, the other one takes its place. What `TestedApps.App.Run` gives is always the one that it has opened.
- **The step `Run Test` with tags**, one or an expression such as `@fast and not @web`, runs the tests and the routines of the project that fit, each one in its own folder of the log: first the tests or first the scripts, as the project has them. A routine that needs a value is left out. `not @slow` takes also what has no tags. If none fits, it is an error; without an expression, everything runs.
- **An entry of the plan that chooses by tags** does the same, with a folder of the log for each test, and each one counts in the summary of TestComplete. Without any test that fits, or with a wrong expression, it is an error, and `OpenGUITestRunner check` says it before.
- The `Process Action` step does what it says on a process: `Close`, `Terminate`, `WaitProperty`, `Exists`…, or gives what it asks for: `Path`, `CommandLine`, `FileVersionInfo`, `MemUsage`, `CPUUsage`, `Priority`, `ProcessType`, `UserName`… `SaveDumpToLog` leaves its memory with the log, and `IsOpen` says whether what it has inside is seen: Delphi of 32 bits, Java and .NET. Anything not implemented is an error of the test and does not touch the program; `check` says so without running.
- **Find Object** looks inside an object, at any depth, for the first one with all the values that it is given, with wildcards, and does something with it. When it is not there after the longest wait, the test ends, unless a `Try` catches it. `Find` and `FindChild` accept the same in a script: a name and a value, or an
  array of each.
- **Post Screenshot** is `Log.Picture` as a step. **Log Attributes** gives the colours and the letters that the steps of the log take in `Attrib`, as `Log.CreateNewAttributes`.
- **Catch** leaves as the last result what went wrong, its code or both, as the step says. The code is always -2147418113, that TestComplete gives to what fails in a script.
- **`ImageRepository.Set.Image`** finds a control by its picture: `Click(x, y, shift, area)` and the others of the mouse, `Drag`, `HoverMouse`, `Exists(area)` and `FindPosition(area)`; the step is **Image Based Action**. `area` is a control or a window; without it, the windows of the application are looked at first, even with something over them, and then the screen. What is only on the screen, out of the application, can be found, but clicked only with `--input physical`.
  When it is not in a window as it was taken, it is looked for **as it would be with another scale of Windows**, 100, 125, 150, 175 or 200 %, and the log says so. TestComplete does not do it: `--same-scale`, or `any_scale=no`, leaves it as there.
- **`OCR.Recognize(control or picture)`** reads what is only drawn. `FullText` is all of it and `CheckText("*Total: 5*")` compares it; `BlockByText("Save")` is a text and where it is, `Bounds`, and with it `Click`, `DblClick`, `ClickNextTo(toRight, 10)` and `SendKeys("Ana", toRight, 10)`. With several texts alike, its second value says which one: `spLeftMost`, `spLargest`… Windows reads it, with the languages that it has installed and without sending anything out of the computer. As any reading of this kind, it can mistake a letter: `*` and `?` help. A control that is seen from the inside is better used by its name.
- **OCR Action** and **OCR Checkpoint** are the same as steps. The first one looks for a text in what is seen of an object, `Selected Text`, with `*` and `?`, and `Selected Preferences` says which one of several; then it does something there: `Click`, `ClickR`, `ClickM`, `DblClick`, `DblClickR`, `HoverMouse`, `Drag`, or `ClickNextTo` and `SendKeys`, that click at a side of it, or gives its `Text` or its `Bounds`. The point of a click is that of the text, and its middle without one.
  It leaves `True` as the last result, or what was asked for. When the text is not read, it is an error, the last result is `False` and the test goes on. `DblClickM`, `DragM`, `DragR` and those of phones are not done: they are an error too, and `check` says so before. The second one compares all that is read in `SearchArea` with `Text`, and leaves nothing; when nothing has been read, `*` and an empty text are right, as in TestComplete, and a warning says it. Capitals do not count in any of them, whatever *Use case-sensitive parameters* says in the project.
- **`OCR.Recognize(…).AsTable(header)`** gives those texts in rows and columns, with `RowCount`, `ColumnCount`, `Cell(row, column)`, from 0, `Column(i)`, that is its header, and `Bounds`; a cell is a text as the others, to read it or to click it. `header` says whether the first row is not one of them; without it, it is one when it has words over numbers. With several tables, one below the
  other, `DetectTable(which, header)` chooses, `spLargest` or `spBottomMost`; two of them side by side are taken as one. They are deduced from where each text is, and not from the lines that are drawn: two rows and two columns at least, and a cell with two lines of text is two rows. Without a table, `AsTable` is empty, and `DetectTable` also an error.
- `PDF.ConvertToText(file)` returns the text of a PDF, each part of it in its own line, and `PDF.GetTextContent(file)` a JSON that says also where each one is. The steps "PDF to Text" and "PDF Checkpoint" are done here, without sending the file anywhere.
- In `Keys`, `^` is Ctrl, `~` is Alt and `!` is Shift, with whatever follows: `^a`, `![End]`, `^![F4]`.
- The names of the keys are case-sensitive, as in TestComplete: `[Tab]` is sent; `[TAB]` and `[tab]` are not, and a warning is logged. `check` and the problems of Studio also say so, without running.

### Persistent variables

A variable of a project or of a suite that is **persistent** begins each run with the value that the last one left, as in TestComplete. They are in `Shop.mds.tcLS` and `Shop.pjs.tcLS`, next to the project and the suite: the same files as TestComplete, that
are of each computer and are usually not in the repository. Without the file, or without the variable in it, it begins with its initial value, that is also what to do for starting again: delete the file. They are written when each project ends, however it ends, and only if something has changed.
What TestComplete keeps of a password is encrypted and is not read.

### Scenarios

The scenarios written in Gherkin run as in TestComplete: the entries of the plan with a feature or with one of its scenarios, those with tags, and `Features` in the scripts.

- **Each step is done by a function** of the scripts of the project, in JavaScript, JScript, VBScript or Python; TestComplete does not have them in DelphiScript. `Given("I buy {arg} of {arg}", function (n, what) { ... })` and, with the same text, `@given("...")` in Python and `'[Given ...]` above a routine of VBScript. There is `Step` too, for any word.
- **All the text has to fit**, with its capital letters. `{arg}` is something between quotes, that arrives without them, or a number, that arrives as a number: `12`, `-3.5`, `1e5`, `0x10`. A word without quotes is not one. Without `{arg}`, the text is a regular expression, and its groups are the values. A table or a long text is the last value: `RowCount`, `ColumnCount` and `Value(row, column)`, from 0 and with the names in the row 0.
- **`And` and `But` are what the step before them is**, and `*` is any of them. A step without a function, or with several, is an error, and the next one runs, unless the project stops with an error. An example that stops does not stop the other ones, if the project does not ask for it. `OpenGUITestRunner check` says these steps before, with their lines, as the problems of Studio do: it only sees the functions whose text is written where they are.
- `Background`, `Scenario Outline` with its `Examples`, comments, and the words of English, Spanish, Catalan, Galician, French, German, Italian, Portuguese, Dutch, Swedish, Danish and Polish, with `# language: es`. As in TestComplete, `Rule` is only a line of the description, and what follows a step in its line belongs to it, also a `#`.
- **`BeforeFeature`, `AfterFeature`, `BeforeScenario` and `AfterScenario`** run around them, the last ones also when an error stops the test. Those of the feature are not called when only one scenario of the plan runs, but they are when it is chosen by its tags.
- **In the summary of TestComplete** (`--export-summary`, `/ExportSummary` and the log in its format), each scenario is a test, and not the entry of the plan. With `Treat each example in Scenario Outline as a separate test case` in the project, each example is. With tags, each test that they choose, and what `aqTestCase` begins and ends, is one too: whoever has it inside says *The child test X failed*. The `junit.xml` and the page of this program still go by the entries of the plan.
- A breakpoint in the function of a step stops there, as in any other script.
- **With tags**, a scenario has its own ones, those of its feature and those of its examples. When it is chosen, only the tables of examples whose tags fit run.

### Stopping and going step by step

With `--debug`, the runner reads orders from the standard input, one per line and with tabs between their parts, and waits for the first one before starting. `/status` says in `paused` where it is stopped, the call stack and the
values. This is what Studio uses. The orders are in [debug.rs](../runner/src/debug.rs). If the input is closed, it does not stop again, and a run that was stopped ends.

### Events

The routines and keyword tests that `Events` gives to each event are called when it happens:

| Event | When | What it receives, after `Sender` |
|---|---|---|
| `OnStartTest`, `OnStopTest` | Before and after each entry of the plan, also when it fails | |
| `OnStartTestCase`, `OnStopTestCase` | The same, for the entries that are test cases, and in `aqTestCase.Begin` and `End` | `Name` and, at the end, `Status`, `StatusAsText`, `Duration`, `FirstErrorMessage` and `FirstWarningMessage` |
| `OnLogMessage`, `OnLogEvent`, `OnLogWarning`, `OnLogError`, `OnLogCheckpoint`, `OnLogPicture` | Before writing it in the log | `LogParams` |
| `OnLogFile` | Before copying a file to the results. The handler can choose another one in `SourceFileName` | `LogParams`, `LogFileParams` |
| `OnLogLink` | Before writing a link in the log | `LogParams`, `LogLink` |
| `OnTimeout` | When an entry of the plan, or a project, goes over its longest time, after the error. The test goes on, unless it does `Break := True` | `Params`, with `Source`, `Name` and `Break` |
| `OnValidate` | When a script calls `Validate` of an object. By itself it looks at nothing: without anybody to answer, a warning says so | `Obj`, the object, and `VParams`, what `Validate` was given |
| `OnLogCreateNode`, `OnLogCloseNode` | Before opening or closing a folder of the log | `LogParams` |
| `OnUnexpectedWindow` | Before the error. If the handler closes the window, there is no error | `Window`, `LogParams` |
| `OnOverlappingWindow` | Before the error. If the handler closes the window or sets `Locked`, the action is done | `Window`, `OverlappingWindow`, `LogParams` |

- `LogParams` has `MessageText` (or `Str`) and `AdditionalText` (or `StrEx`), that can be changed, and `Locked`, that keeps the entry out of the log. `Priority`, `Color`, `FontColor` and `FontStyle` are accepted and change nothing.
- A routine can have fewer parameters. A keyword test receives those that it has with those names.
- What a handler does can call it again. After ten times, one inside of another, the run ends. If it goes wrong, it is an error of the test, that goes on. `Runner.Stop` ends the test, or the run.
- `OnLogError` is not called for an exception of a script, as in TestComplete, nor for the runner's own notices.
- `OpenGUITestRunner check` says which handlers are missing, and which events of a suite are not called.

### Debugging a test

With the application open:

```powershell
.\OpenGUITestRunner.exe tree <process>                            # visible controls
.\OpenGUITestRunner.exe inspect <process>                         # the same and their properties, in JSON (runner/src/inspect.rs)
.\OpenGUITestRunner.exe try  <project.mds> <process> 'Aliases.MyProgram.MainForm.OkButton.Click'
```

## Applications with JavaFX

Nothing has to be prepared, nor changed in how the application is opened: the first time that a test needs one of its controls, `agent.jar`, that is in `libs`, gets in it. From then on they are seen as TestComplete sees them.

- **In the name mapping:** `JavaFXObjectName` (the `id` of the control), `JavaFXObjectText`, `JavaFXObjectIndex`, `JavaFullClassName` and `JavaClassName`. The containers and the drawings are not in it, as in TestComplete: what they have inside is directly in the control or the scene that contains them.
- **In scripts:** `Sys.Process('java').JavaFXObject('Stage', 'Title').JavaFXObject('Scene', '').JavaFXObject('id')`, or by class, text and position: `JavaFXObject('Button', 'Save', 2)`; `WaitJavaFXObject`, `FindChild`, `Child`, `ChildCount` and `Parent`. When several programs are called alike, as all those that are opened with `java.exe`, the one with windows of JavaFX is used.
- **What can be done:** `Click`, `DblClick`, `ClickR`, `HoverMouse`, `Drag`, `Keys`, `SetText`, `wText`, `ClickButton`, `wState`, `ClickItem`, `wItemCount`, `wItemList`, `wSelectedItem`, `ClickTab`, `wFocusedTab`, `ExpandItem`, `ClickCell`, `wValue`, `wRowCount` and `wColumnCount`. `wItem(row, column)` is for a table: in a list without columns, any other than the first one is an error. Besides, any public method of Java (`button.getStyleClass()`) and any property by its name (`button.prefWidth`, that can be changed too).
- **Without moving the mouse.** `--input physical` uses the real one.
- **In Studio,** the inspector shows their controls and what Java says of them, and a test can be recorded. When several programs are called alike, it looks at the one with windows.
- **Menus:** `bar.JavaFXMenu.Click('_File|_New')` for a menu bar and `control.JavaFXPopupMenu.Click('Copy')` for the one of the other button of the mouse, or for the one that is open. As in TestComplete, each text is as the program has it, with its `_`; a position does too, `[0]|[1]`. They have `Count`, `Items`, `SubMenu`, `Caption`, `Enabled`, `Checked` and `Check`. The menu is not unfolded on the screen, also with `--input physical`. The step *Menu Action* works with both.
- It has been tested with the JavaFX of Java 8, 11 and 17, of 32 and 64 bits, and with JavaFX 25 of 64. From Java 21 on, the application writes in its error output that an agent has been loaded: it is this one. One that is opened with `-XX:+DisableAttachMechanism` does not let it in.

## Applications with Swing and AWT

The same agent, with the names that TestComplete gives to these controls. All that is said of JavaFX does here too, but for this:

- **In the name mapping:** `AWTComponentName` (what the program gives with `setName`), `AWTComponentAccessibleName` (its text or its title), `AWTComponentIndex` (its position among those of its class), `JavaFullClassName` and `JavaClassName`. The containers are all there, `JRootPane`, `null.layeredPane` and `JViewport` too.
- **In scripts:** `Sys.Process('java').SwingObject('MainFrame').FindChild('AWTComponentName', 'save', 20)`, `SwingObject('JButton', 'Add', 2)`, and `AWTObject` for those of AWT; `WaitSwingObject` and `WaitAWTObject`.
- **What can be done** is the same, and `wPosition`, `wMin` and `wMax` of a slider. What is chosen in a list, a table or a tree is clicked in its place, once it is in view.
- **Menus:** `bar.SwingMenu.Click('File|New')` of a `JMenuBar`, and `control.SwingPopupMenu.Click('Copy')`. That of a window of AWT is `MainMenu`, and there its entries are chosen by their position, `[0]|[1]`: Windows does not know what they say.
- **The buttons of AWT** look at where the real mouse is: without it, they are told that they were pressed.
- It has been tested with Java 8, 11, 17 and 25, of 32 and 64 bits.

## Applications with SWT

The same agent, for the programs made with SWT, as those that come from Eclipse. Their controls are those of Windows, and TestComplete uses them so. All that is said of JavaFX does here too, but for this:

- **In the name mapping:** `JavaFullClassName` or `JavaClassName`, `WndCaption` (the text of its window: the title of a `Shell`, what a button, a label or a group says, with its `&`; that of a box where somebody writes, or of a list, is empty) and `Index`, its position, from 1, among the windows of the same class that are by its side. SWT does not give names to its controls.
- **In scripts:** `Sys.Process('javaw').SWTObject('Shell', 'Orders').SWTObject('Button', 'Add', 5)`, with `*` and `?`, and the position only when it is needed; `WaitSWTObject`. Its message boxes and its dialogs of files are of Windows: `Window('#32770', 'Question')`.
- **What can be done** is the same, and `wPosition`, `wMin` and `wMax` of a slider, `wDate` of a `DateTime`, and `ClickItem` in a `ToolBar`. A `Button` is a button, a check box, a radio button or a toggle, as its style says. In a table, `ClickItem('Fuel', 1)` is the item and the column. A `Spinner` has `wValue` too, that TestComplete does not have.
- **Menus** are called as those of Windows: `shell.MainMenu.Click('File|New')` and `control.PopupMenu.Click('Copy')`, with or without the `&`. TestComplete does not have the second one in these controls.
- **The other windows of the program**, as its message boxes and its dialogs of files, are next to the shells: `FindChild`, `FindAll`, `Child` and `ChildCount` of the process have them, and those that are hidden too.
- The items of a table, a tree, a tab or a bar are not controls. Any method of Java does with them: `table.getItem(1).getText(0)`.
- **A program with SWT and Swing** has the controls of both, each one with its names: the windows of Swing and AWT, and what `SWT_AWT` puts inside of one of SWT, go after those of SWT, directly in the process. One of Swing that only has something of SWT in its windows is seen as one of Swing. With several `Display`, only the windows of one are seen.
- It has been tested with the SWT 3.115 of Eclipse in Java 8 and 17, and with 3.136 in Java 25, of 64 bits.

## Applications that are not made with Delphi

Nothing has to be chosen: when a program is opened, the runner looks at its `.exe`. If it is 32-bit and has the mark that Delphi leaves (`DVCLAL`), it uses the agent; otherwise, UI Automation, except for the controls of JavaFX, Swing, AWT and SWT. The same test can use programs of both
kinds. It has been tested with programs of Windows, WinForms and WPF; others will work depending on what they say of their controls.

- **In the name mapping**, as TestComplete stores them: classic Windows controls, by their window (`WndClass` and `WndCaption`), those of WinForms and WPF, by the name that the program gives them (`WinFormsControlName`, `WPFControlName`) or, in WPF, by `ClrClassName` and `WPFControlText`, and both also by their type alone, `ClrFullClassName` or `ClrClassName`, with `WndCaption` and `Index` if the map has them;
  and the others, by `FrameworkId`, `ClassName`, `LocalizedControlType` and `ObjectIdentifier`, which is their text or, if they have none, that name. The maps that Studio made before with these last ones for WinForms and WPF work as they are. `LocalizedControlType` is in the language of Windows, and is only used to choose
  among several.
- **In scripts:** `Sys.Process('x').UIAObject('Save')`, `WinFormsObject`, `WPFObject` and `FindChild`; with `Wait` before (`WaitWinFormsObject('Save', 5000)`, `WaitWindow`), until it is there. What is used before it is there is waited for as long as the auto-wait says, and what is not found then is absent for ever: it has to be asked for again. `Exists` of what was found or not answers at once; that of an alias, in a script, waits too.
- **What only its program knows of a control of WinForms or WPF** is reached by its own name, as in TestComplete: `Orders.BackColor.Name`, `Lines.Columns.Item(0).HeaderText := 'x'`, `Save.PerformClick()`. A text or an enumerated value is an object, whose value is `OleValue`. The first time that something so is asked for, the runner loads `net.dll` in the application, that is not changed on disk. A method that opens a window waiting for its answer does not stop the test. With .NET Framework 4 or later and the modern .NET, but not in one that carries its .NET inside of a single file.
- **Menus:** `StripMainMenu.Click('File|New')` of a form of WinForms, `WPFMenu.Click` of a `Menu` of WPF, and `MainMenu.Click` of those that Windows draws.
- **A double click in a list of WinForms with columns** takes the real mouse over the row for an instant, and back: the list looks at where it is, and not at what it is told. Nothing else moves it.
- **What can be done:** `Click`, `DblClick`, `ClickR`, `Keys`, `SetText`, `wText`, `ClickButton`, `wState`, `wValue` of a counter, `wDate` and `wTime` of a calendar box, `ClickItem`, `wItemCount`, `wItemList`, `wSelectedItem`, `ClickTab`, `ClickCell`, `wValue`, `wRowCount`, `wColumnCount`,
  `Enabled`, `Visible` and the properties that the inspector shows. A grid or a list can also be compared with a stored table. In menus and trees, give the path: `File.ClickItem('Open|Recent')`.
- **Without moving the mouse**, a button is used by asking the control itself. What does not support it is clicked with messages, which some programs do not attend to: those need `--input physical`.
- **Internal properties and methods** are only seen in WinForms and WPF. `--hold-documents` and `--printers` have no effect on any of these programs.

## Limitations

- Without Java, or without its `.jar`, of PDFBox only what reads the text of a PDF is understood (`PDDocument` and `PDFTextStripper`); the paragraphs are in the order of the document, which may not be identical to that of PDFBox.
- Encrypted PDF files are not read.
- Without Excel installed, workbooks are read with their last results: formulas are not recalculated.
