# OpenGUITest

<img src="images/studio.png" width="96" alt="OpenGUITest Studio"> <img src="images/runner.png" width="96" alt="OpenGUITest Runner"> <img src="images/mcp.png" width="96" alt="OpenGUITest MCP">

**Run, edit and record your existing TestComplete projects without a TestComplete license.** A free, open source alternative for testing
Windows desktop applications: Java, .NET, Win32 and Delphi.

It works with the same files (`.pjs`, `.mds`): keyword tests, Gherkin scenarios, name mapping, tables, and scripts in JavaScript, Python, VBScript,
JScript, C#Script, C++Script and DelphiScript. Neither TestComplete nor TestExecute has to be installed.

## ⬇️ Download

<table>
<tr>
<td align="center" width="50%">
<h3><a href="https://juliocliment.github.io/OpenGUITest/download/">Download the latest release</a></h3>
The usual one, for Windows of 64 bits
</td>
<td align="center" width="50%">
<h3><a href="https://juliocliment.github.io/OpenGUITest/download/?dev">Download the development version</a></h3>
With the latest changes, less tested
</td>
</tr>
</table>

Both are installers. Another version, or a zip that does not need to be installed: [**all the versions**](https://juliocliment.github.io/OpenGUITest/versions/).

![A project run from OpenGUITest Studio: the tests use a small application, one of them fails, and a click on its error goes to the step](images/demo.gif)

*[The example that comes in the zip](examples/CoffeeShop/README.md), with a test that fails on purpose. The tests are shown at their speed.*

- **OpenGUITest Studio** (`OpenGUITestStudio.exe`) edits suites: tests, scripts, tables, name mapping and tested applications. It records and debugs
  tests, inspects the controls of a program and shows the logs. When it saves, only what you changed changes in the file.
- **OpenGUITest Runner** (`OpenGUITestRunner.exe`) runs them from the editor, from the command line or in CI. It leaves JUnit, HTML and TestComplete logs, and
  understands the command line of TestExecute.
- **OpenGUITest MCP** (`OpenGUITestMcp.exe`) is a bridge for agents of AI: they use Studio to run the tests, find out why one fails, and write and change them. [How to set it up](docs/mcp.md).

> Not affiliated with, endorsed by or related to SmartBear Software. TestComplete and TestExecute are trademarks of SmartBear Software.

## Screenshots

![OpenGUITest Studio with a keyword test open](images/screenshot-studio.png)

| | |
|---|---|
| ![A script in the editor](images/screenshot-script.png) | ![The log of a run, at a test that fails](images/screenshot-log.png) |
| Scripts, with their colours, their errors and who uses them | The log of a run: from an error to its step |
| ![The summary of a run, with the dark colours](images/screenshot-summary.png) | ![The window of the runner, with the test in progress](images/screenshot-runner.png) |
| The summary of a run, with the dark colours | The runner, while it runs |

## What it can test

| Applications | |
|---|---|
| Java: JavaFX, Swing, AWT and SWT | Yes, of 32 and 64 bits (SWT, of 64), from the inside, with the properties and methods of Java |
| Delphi (VCL), 32-bit | Yes, from the inside, with their internal properties and methods |
| .NET (WinForms and WPF), Win32 and other Windows applications | Through UI Automation: controls, texts and values. Those of .NET, also from inside: any of their properties and methods |
| Dialogs of Windows | Yes |
| Web and mobile | No |

[A comparison with TestComplete](docs/comparison.md) goes feature by feature.

The windows of the editor are in **English** and **Spanish**: that of Windows, unless another one is chosen in its settings. Everything else is in English: the runner and its logs, the options, the settings files and the documentation.

## Install

- **The installer** does it for your user, without an administrator, in `%LocalAppData%\Programs\OpenGUITest`, with Studio in the Start menu and, unless it is unchecked, on the desktop.
- **The zip** is extracted anywhere.

With both, a new version can go over the old one: your settings, in the `conf` folder, stay. [What is new in each one](CHANGELOG.md). The programs are not signed, so Windows may warn the first time.

```powershell
.\OpenGUITestStudio.exe
.\OpenGUITestRunner.exe run C:\path\to\Suite.pjs
```

**No suite at hand?** The zip has [a small one with its two applications](examples/CoffeeShop/README.md), of WinForms and Java, that runs in less than two minutes:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs
```

## Build

On Windows, with [Rust](https://rustup.rs) and [MinGW-w64](https://www.mingw-w64.org) in the `PATH`, for its `windres`. Visual Studio is not needed; the
toolchain, the one of `rust-toolchain.toml`, is installed once with the first line. The script builds the agents and the programs, and leaves everything in `dist`. The agent for Java, and `JavaClasses`,
need any JDK, from the 8 on; without one, only that is missing.

```powershell
.\tools\toolchain.ps1
cargo fetch
.\build.ps1
cargo test --profile testing
```

## Documentation

Also [in the web site](https://juliocliment.github.io/OpenGUITest/docs/), with its screenshots.

- [Coffee Shop](examples/CoffeeShop/README.md): a first suite, to try the programs.
- [Comparison with TestComplete](docs/comparison.md): what is supported and what is not.
- [Runner guide](docs/runner.md): commands, reports, Jenkins and slow computers.
- [Studio guide](docs/studio.md): the editor, window by window.
- [For agents of AI](docs/mcp.md): how to join one with Studio, its tools and what it is allowed to do.
- [How it is made](docs/internals/README.md): technical documentation, with the files of TestComplete and what was measured in it.

## Contributing

Issues and pull requests are welcome: [how to do it](CONTRIBUTING.md). Please, nothing of your company in them.

## License

[GNU General Public License, version 3](LICENSE.txt). The libraries that go inside the programs have their own licenses, that come in the zip, in `docs\THIRD-PARTY.txt`.
