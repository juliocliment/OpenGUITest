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

## What it can test

| Applications | |
|---|---|
| Delphi (VCL), 32-bit | Yes, with their internal properties and methods |
| WinForms, WPF, Win32 and other Windows applications | Through UI Automation: controls, texts and values, without what is internal |
| Dialogs of Windows | Yes |
| Java, web and mobile | No |

Scripts are in **DelphiScript** only. [A comparison with TestComplete](docs/comparison.md) goes feature by feature.

The windows of the editor are in **English** and **Spanish**: that of Windows, unless another one is chosen in its settings. Everything else is in English: the runner and its logs, the options, the settings files and the documentation.

## Download

Get the zip from [Releases](https://github.com/juliocliment/OpenGUITest/releases) and extract it anywhere: there is nothing to install. Those marked as pre-release are the last changes of `develop`. The settings are in
the `conf` folder. The programs are not signed, so Windows may warn the first time.

```powershell
.\OpenGUITestStudio.exe
.\runner.exe run C:\path\to\Suite.pjs
```

## Build

On Windows, with [Rust](https://rustup.rs) and [MinGW-w64](https://www.mingw-w64.org) in the `PATH`, for its `windres`. Visual Studio is not needed; the
toolchain, the one of `rust-toolchain.toml`, is installed once with the first line. The script builds the 32-bit agent and the two programs, and leaves everything in `dist`.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --target i686-pc-windows-msvc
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

## License

[GNU General Public License, version 3](LICENSE.txt).
