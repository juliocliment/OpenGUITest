# How OpenGUITest is made

Technical documentation, for whoever changes the code. How the programs are used is in the [runner](../runner.md) and [Studio](../studio.md) guides, and the rules to follow, in [AGENTS.md](../../AGENTS.md).

| Document | What it has |
|---|---|
| [runner.md](runner.md) | The runner: how a suite becomes a run, the interpreter, the controls, the log |
| [studio.md](studio.md) | The editor: the session, the window, and how it uses the runner |
| [mcp.md](mcp.md) | The agents of AI: the bridge, their tools and what they are allowed |
| [files.md](files.md) | The files of TestComplete, one by one, and how they are changed |
| [testcomplete.md](testcomplete.md) | What TestComplete does and its documentation does not say, measured |
| [reference](reference) | Functions and types of [formats](reference/formats.md), [runner](reference/runner.md), [studio](reference/studio.md), [mcp](reference/mcp.md) [library](reference/library.md) and the agents, one for each kind of program: [Delphi](reference/agent-delphi.md) and [Java](reference/agent-java.md), taken from the comments of the code |

## The parts

```text
 OpenGUITestStudio.exe ──starts──> OpenGUITestRunner.exe ──named pipe──> agent.dll, inside a Delphi program (32 bits)
   (studio, 64 bits)   <──HTTP───  (runner, 64 bits)
            │                           │      ──named pipe──> agent.jar, inside a program with JavaFX, Swing, AWT or SWT
            │                           │      ──named pipe──> net.dll, inside a program of .NET
            │                           │      ──UI Automation──> any other Windows program
            └────────── formats ────────┘
                 files of TestComplete, DelphiScript
```

- **`formats`** knows neither of the programs. It reads the files, says where each value is, and gives the changes as a list of `Edit`.
- **`runner`** turns what `formats` reads into something that can be run (`project.rs`), and runs it.
- **`studio`** has two halves: a library without a window (`session*.rs`, `health.rs`, `search.rs`…), and the window (`ui*.rs`), made with `egui`.
- **`mcp`** is `OpenGUITestMcp.exe`, a bridge from the agents of AI to Studio, that has their tools (`studio/src/agents`).
- **`agent`** is a DLL of 32 bits without the standard library. It goes in `libs`, next to `OpenGUITestRunner.exe`. It is another workspace because it is built for another architecture.
- **`library`** is `library32.exe`, also of 32 bits and without the standard library: the runner opens it to load the libraries of 32 bits that a script calls. The runner opens itself, with `--library`, for those of 64. `library/src/host.rs` is the same code in both.
- **`agent/java/Classes.java`** goes in `agent.jar` too, but it is not loaded in any program: the runner opens a Java with it, for `JavaClasses` in the scripts.
- **`agent/net`** is `net.dll`, in C#: `Bridge.cs`, for `dotNET` in the scripts, and `Door.cs`, that answers from inside of the programs of .NET. `runner/build.rs` compiles it with the compiler of the .NET Framework of Windows, and the runner loads it in itself the first time that a script asks for it (`runner/src/net.rs`).

## What goes from one to another

| From | To | How |
|---|---|---|
| Studio | Runner, to run tests | Its command line. Meanwhile, `GET /status` of the local API (port 11437, or the free one that the runner says when it is taken; only this computer), that also gives the open windows and their picture. An answer that does not say `openguitest` is not of a runner |
| Studio | Runner, to stop between two steps | Orders through the standard input with `--debug`, described in `runner/src/debug.rs` |
| Studio | Runner, to look at a program | `OpenGUITestRunner inspect <process>`: JSON objects, one per line, described in `runner/src/inspect.rs`. Recording goes the same way |
| Studio | Runner, after a run | `junit.xml` and its attachments, or the log of TestComplete in the `Log` folder |
| An agent of AI | MCP bridge | JSON-RPC, a message in each line of its standard input and output |
| MCP bridge | Studio | A named pipe, only for the same user: a JSON object in each line ([mcp.md](mcp.md)) |
| Runner | Agent | A named pipe. A message is its length and a list of values (`agent/src/protocol.rs`), whose first one is the name of the request |
| Runner | Java, for `JavaClasses` | Its standard input and output, with the encoding of the agent (`runner/src/classes.rs`) |
| Runner | `library32.exe`, or another runner | Its standard input and output. Each question and each answer goes with its length before (`library/src/host.rs`). Before the answer there may be routines of the script that the library calls |

## Building and testing

`build.ps1` builds what is of 32 bits first, `agent` and `library`, then the programs, and leaves everything in `dist`. All the scripts work without a network, once `cargo fetch` has been done.

| Tests | Where | What they are |
|---|---|---|
| `formats` | In each file | Reading and writing pieces of files. The invented suite of `formats/tests/fixture` is used by the three parts |
| `formats/tests/reference.rs` | | That the reference is up to date with the code |
| `runner` | `runner/src/tests.rs`, and in each file | Scripts, steps, results. The ones that need a program open are ignored, and say which one |
| `studio` | `studio/src/ui_tests.rs` | The window without a screen: it paints in memory, clicks where a text is and looks at the files |
| `studio/tests` | `session.rs` | What the window does, without the window |
| `studio/src/agents` | `tests.rs` | What each tool of the agents says, without a window and with a false runner |
| `mcp` | `main.rs` | The protocol, with a false Studio |

The profile `testing` optimises the libraries and not the code of here, so that building is quick and the tests too. Every test uses its own folder in the temporary one, with its name and the number of the process: they run at the same time.

## Texts

The code speaks English. What the window says goes through `t!` (a text), `tf!` (one with values) or `n!` (one that is in a constant), of `formats/src/lang.rs`; the Spanish is in `lang/es.tsv`. A test fails when a text has no translation, and also when a
translation is not used any more. When the same English text needs two translations, what goes after `¦` tells them apart and is never seen. The runner and its log do not go through it.
