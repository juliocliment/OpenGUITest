# OpenGUITest

<img src="images/studio.png" width="96" alt="OpenGUITest Studio"> <img src="images/runner.png" width="96" alt="OpenGUITest Runner">

A free, open source alternative to TestComplete for Windows desktop applications. It opens, edits, records and runs your existing
TestComplete projects (`.pjs`, `.mds`, keyword tests, DelphiScript, name mapping, tables), without TestComplete or TestExecute.

![OpenGUITest Studio with a keyword test open](images/screenshot-studio.png)

- **OpenGUITest Studio** (`OpenGUITestStudio.exe`) edits suites: tests, scripts, tables, name mapping and tested applications. It records and debugs
  tests, inspects the controls of a program and shows the logs. When it saves, only what you changed changes in the file.
- **OpenGUITest Runner** (`runner.exe`) runs them from the editor, from the command line or in CI. It leaves JUnit, HTML and TestComplete logs, and
  understands the command line of TestExecute.

> **Status:** version 0.1, a personal project, used with a large set of real suites. Not affiliated with, endorsed by or related to SmartBear
> Software. TestComplete and TestExecute are trademarks of SmartBear Software.

## Screenshots

| | |
|---|---|
| ![A script in the editor](images/screenshot-script.png) | ![The log of a run, at a test that fails](images/screenshot-log.png) |
| Scripts, with their colours, their errors and who uses them | The log of a run: from an error to its step |
| ![The summary of a run, with the dark colours](images/screenshot-summary.png) | ![The window of the runner, with the test in progress](images/screenshot-runner.png) |
| The summary of a run, with the dark colours | The runner, while it runs |

## What it can test

| Applications | |
|---|---|
| Delphi (VCL), 32-bit | Yes, with their internal properties and methods |
| WinForms, WPF, Win32 and other Windows applications | Through UI Automation: controls, texts and values, without what is internal |
| Dialogs of Windows | Yes |
| Java: JavaFX, Swing and AWT | Yes, of 32 and 64 bits, from the inside, with the properties and methods of Java |
| Web, mobile and the rest of Java | No |

Scripts are in **DelphiScript**, JavaScript, JScript, VBScript or Python. [A comparison with TestComplete](docs/comparison.md) goes feature by feature.

The windows of the editor are in **English** and **Spanish**: that of Windows, unless another one is chosen in its settings. Everything else is in English: the runner and its logs, the options, the settings files and the documentation.

## Download

| Version | |
|---|---|
| [**Stable**](https://github.com/juliocliment/OpenGUITest/releases/latest) | The usual one |
| [**Development**](https://github.com/juliocliment/OpenGUITest/releases?q=prerelease%3Atrue) | The last changes of `develop`, less tested. The first of the list is the newest |

Get the zip and extract it anywhere: there is nothing to install. A new version can go over the old one: your settings, in the `conf` folder, stay. [What is new in each one](CHANGELOG.md). The programs are not signed, so Windows may warn the first time.

```powershell
.\OpenGUITestStudio.exe
.\runner.exe run C:\path\to\Suite.pjs
```

## Build

On Windows, with [Rust](https://rustup.rs) and [MinGW-w64](https://www.mingw-w64.org) in the `PATH`, for its `windres`. Visual Studio is not needed; the
toolchain, the one of `rust-toolchain.toml`, is installed once with the first line. The script builds the agents and the two programs, and leaves everything in `dist`. The agent for JavaFX
needs any JDK, from the 8 on; without one, only that is missing.

```powershell
.\tools\toolchain.ps1
cargo fetch
.\build.ps1
cargo test --profile testing
```

## Good to know

- **Tests do what they say:** close programs, write files, change the default printer. There are [options](docs/runner.md) to keep them away from your computer.
- **An antivirus may complain.** To see inside a Delphi application, the runner loads a small library in it, `agent.dll`, as other testing tools do.
- **Logs** are kept in the `Log` folder of the suite, or of the project when only one runs, in the format of TestComplete.

## Documentation

- [Comparison with TestComplete](docs/comparison.md): what is supported and what is not.
- [Runner guide](docs/runner.md): commands, reports, Jenkins and slow computers.
- [Studio guide](docs/studio.md): the editor, window by window.
- [How it is made](docs/internals/README.md): technical documentation, with the files of TestComplete and what was measured in it.

## Contributing

Issues and pull requests are welcome: [how to do it](CONTRIBUTING.md). Please, nothing of your company in them.

## License

[GNU General Public License, version 3](LICENSE.txt). The libraries that go inside the programs have their own licenses, that come in the zip, in `docs\THIRD-PARTY.txt`.
