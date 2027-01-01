# AGENTS.md

If there is an `AGENTS.local.md` next to this file, read it too before doing anything: it has the preferences of who works here, that go first and are not published.

Guide for coding agents, and for anybody who changes this code. What the programs do is in [README.md](README.md) and in [docs](docs).

## What this is

OpenGUITest edits and runs TestComplete projects without TestComplete. Windows only, written in Rust.

| Folder | What it is |
|---|---|
| `formats` | Library that both programs share: reads and changes the files of TestComplete, and parses DelphiScript |
| `runner` | `OpenGUITestRunner.exe`, 64-bit: runs suites from the command line |
| `studio` | `OpenGUITestStudio.exe`, 64-bit: the editor, made with `egui`. It runs tests by calling `OpenGUITestRunner.exe` |
| `mcp` | `OpenGUITestMcp.exe`, 64-bit: a bridge between an agent of AI and Studio, by the Model Context Protocol. The tools are in `studio/src/agents` |
| `agent` | `agent.dll`, 32-bit, `no_std`: it is loaded in Delphi applications to see them from the inside. It is a separate workspace. In `agent/java`, the same for applications with JavaFX, Swing and AWT: `agent.jar`. In `agent/net`, what `dotNET` of the scripts reaches and what gets into the applications of .NET, in C#: `net.dll`, that `runner/build.rs` compiles |
| `library` | `library32.exe`, 32-bit, `no_std`: it loads the 32-bit libraries that a script calls with `DLL`. Its `host.rs` is also in the runner, that does the same for those of 64. It is a separate workspace |
| `tools` | `icons` draws the icons, `resources.rs` puts them in the programs with their properties, `window.ps1` takes pictures of the window, `version.ps1` says the version, `notes.ps1` what is new in it, `toolchain.ps1` installs the version of Rust, `installer.ps1` makes the installer from `dist` with `installer.iss`, `notices.ps1` gathers the licenses of the libraries, `ci.ps1` runs a suite in a system of continuous integration (`action.yml`, the action for GitHub, uses it), and `site.ps1` makes the web site |
| `lang` | Languages of the editor, one file each |
| `examples` | Suites to begin with, each one with its applications, that `build.ps1` compiles and puts in the zip and in the installer |
| `docs` | Guides of both programs, the comparison with TestComplete and, in `internals`, how all this is made |

## Commands

```powershell
cargo fetch                                      # once: the scripts work offline
.\build.ps1                                      # everything, in dist\
.\build.ps1 -Installer                           # and the installer, in target\installer\, with Inno Setup 6
cargo test --profile testing                     # all the tests; some minutes the first time
cargo test --profile testing -p openguitest-runner
.\dist\OpenGUITestRunner.exe check <suite.pjs>              # reads a suite and says what is not supported, without running it
```

- `windres`, from MinGW-w64, has to be in the `PATH`. The toolchain, that of `rust-toolchain.toml`, is installed as the README says.
- The agent is built before the rest, and only by `build.ps1`. Without it the programs compile, but Delphi applications cannot be tested.
- Tests with `#[ignore]` say what they need: the sample applications of `runner/sample/sample.ps1`, `fx.ps1` and `swing.ps1`, or a program that is open.
- A new library needs a license that goes with the GPL 3. `build.ps1` stops when it does not know it (`tools/notices.ps1`), and puts all of them in `dist\docs\THIRD-PARTY.txt`.
- The version is only in `[workspace.package]` of the root `Cargo.toml`.

## Rules

- **Never write an XML file from a tree.** Every change is a list of `Edit`: pieces of the original text that are replaced. What is not touched stays the same, byte by byte. Only `convert.rs` does, because it makes new files from those of another format, and says what it leaves out.
- **What is written has to be as TestComplete writes it.** Look at real files before writing something new. New steps come from `formats/src/templates.xml`.
- **What is not understood is shown and kept,** never dropped. If the runner cannot do something, it says so: a test must never look right when a step did nothing.
- **The programs only do what the tests say.** They do not open, close, reset or simulate anything by themselves. What protects the computer is an option, off by default.
- **No workarounds for one test or one application.** When a test fails, find out what TestComplete does in general and do the same. The code does not name any tested application.
- **Nothing depends on the speed of the computer.** Wait for the application while it works; do not add fixed pauses.
- **One run at a time** in each computer (`runner/src/turn.rs`). The tests of the editor use a false runner.
- **Do not run other people's suites without asking.** They close programs, change files and reach databases.

## Conventions

- Code, comments, options, settings files, messages, documentation and commits are in English. The texts of the editor go through `t!`, `tf!` or `n!` (`formats/src/lang.rs`), with their Spanish in `lang/es.tsv`: a test fails when one is missing.
- Comments say why, or what cannot be seen in the code.
- Commits: `Type - Description`, with `Feat`, `Fix`, `Doc`, `Test`, `Refactor` or `Chore`.
- The work goes to `develop`; what arrives to `main` is published. Each change of `develop` that builds and passes its tests is a pre-release, and only the last 5 are kept (`KEEP`, in `build.yml`). The web site, https://juliocliment.github.io/OpenGUITest, is made by `tools/site.ps1` in `target\site`, from `site` and from the `.md` files, and `site.yml` publishes that of `main`: a guide is written only once, and its pages ask GitHub for the versions. The downloads of the README go there. Versions come from the tags of Git and from the commits (`tools/version.ps1`). The next one of `main` raises the third number when all its commits are `Fix`, `Doc`, `Test`, `Refactor` or `Chore`, and the second one when any is `Feat`: that is why their type matters. Those of the other branches are on their way to it, with the number of commits: `0.2.1-dev.3.1a2b3c4`.
- What somebody who uses the programs would notice goes in [CHANGELOG.md](CHANGELOG.md) with the change, below the number of the next version, that `tools/version.ps1 -Next` says. One line for each change, two at most, in `Check when you update`, `Added`, `Changed` or `Fixed`: what can be done now, or what is different. What can make a test fail that passed before goes first and is never left out. How it was made or found, and the rare cases, go in the guides and in `docs/internals`. It may go up with a later commit. Before going to `main` it gets the date. `tools/notes.ps1` puts that part in the page of the version; in one of `develop`, first only what the one before it did not have, and the whole part folded.
- Add a test with each change. The tests of the window (`studio/src/ui_tests.rs`) click and type without a screen.

## Common changes

**A setting.** The command line goes first, then `conf\<program>.ini`, then the default; without the file everything has to work.

The zip only has an example of each file, `conf\<program>.example.ini`, and the real one begins as a copy of it: a new version never touches what somebody has chosen.

1. Read it in `runner/src/settings.rs`, or in `studio/src/settings.rs` when it is only of the editor. How tests run belongs to the runner.
2. Explain it, commented out and with its default, in `runner/runner.ini` or `studio/OpenGUITestStudio.ini`.
3. Add it to `PAGES` in `studio/src/ui_options.rs`. A test fails if it is missing.

**A kind of step.** Recognise it in `formats/src/keyword.rs`, say it in `describe.rs`, turn it into an operation in `runner/src/project.rs` and run it in `runner/src/keyword.rs`. To create it from the editor, `steps.rs` and `templates.xml`.

**A tool for the agents.** A `Tool` in the list of its part, in `studio/src/agents`, with its function. What it needs of the window goes in `Host`, and is done in `ui_agents.rs`. What it needs to be allowed is its `Level`. One that changes something does it with `Host::change`, on the session. Put it in the table of `docs/mcp.md`, and its title in `lang/es.tsv`.

**A script function.** The `aq…` objects are in `runner/src/aq.rs`, with their members in `formats/src/members.rs`, which `check` and the code completion of the editor use. The other objects are in `host.rs`.

**Something for the log.** With `rt.note`, `rt.action` and `rt.open_folder` (`runner/src/events.rs`) when TestComplete would write it too: the project may answer it. The runner's own notices use `rt.log.add`.

**The protocol of the agent.** `agent/src/protocol.rs`, the end of `agent/java/Agent.java` and the beginning of `runner/src/agent.rs` have to match.

**The comment of something public**, or a new one. The reference of `docs/internals` is made from them, and a test fails until it is written again: `$env:OPENGUITEST_REFERENCE = 1; cargo test -p openguitest-formats --test reference`. What changes how a part
works goes also in its document there.

**Something supported or no longer supported.** Update [docs/comparison.md](docs/comparison.md), also its summary: numbers, percentages and bars.

## Good to know

- Applications that are not 32-bit Delphi go through UI Automation (`runner/src/uia.rs` and `runner/src/app/seen.rs`). The runner decides by looking at the `.exe`. The controls of JavaFX, Swing and AWT have their agent (`runner/src/app/fx.rs`), and what only a program of .NET knows is asked from inside (`runner/src/clr.rs`).
- By default, clicks and keys are sent as messages and the real mouse does not move, but for an instant in a double click on a list of WinForms. `--input physical` uses the real one, and nobody can touch the computer meanwhile.
- `.ini` files are changed with `formats/src/ini.rs`, which respects their comments.
- `formats/tests/fixture` must keep its line endings: the tests compare every byte.
- When the session of Windows is locked, OpenGL does not draw. For pictures of the editor, open it with `--graphics=directx`.
