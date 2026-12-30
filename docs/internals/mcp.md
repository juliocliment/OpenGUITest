# The agents of AI, from the inside

```text
 agent ──JSON-RPC, by the standard input and output──> OpenGUITestMcp.exe ──named pipe──> OpenGUITestStudio.exe ──> runner
```

`OpenGUITestMcp.exe` knows the protocol and nothing else. The tools, and what is said of them, are in Studio: a new one does not change the bridge.

| File | What it does |
|---|---|
| `mcp/src/main.rs` | The protocol: `initialize`, `ping`, `tools/list` and `tools/call`. One message after another |
| `mcp/src/studio.rs` | Finds Studio or opens it, and takes each question to it |
| `studio/src/agents/pipe.rs` | The pipe: `\\.\pipe\openguitest-studio-<user>`. A question in each line, and a thread for each agent |
| `studio/src/agents/mod.rs` | What is allowed (`Allowed`), what the tools ask of the window (`Host`), and the answers |
| `studio/src/agents/tools.rs` | How a tool is told (`Tool`), what it takes, what it needs (`Level`), and how what it says is cut (`page`) |
| `studio/src/agents/suites.rs`, `runs.rs`, `app.rs`, `edits.rs` | What they do: read the suite, run and go step by step, look at the programs, and change things |
| `studio/src/ui_agents.rs` | `Host`, done in the window |

A question is `{"tool": "read_test", "arguments": {"test": "Pay"}}`, and its answer the result of the protocol, `{"content": [...], "isError": false}`. `{"about": true}` gives the instructions and the tools; `OpenGUITestStudio.exe --agents` writes the same and ends, without a window.

## Decisions

- **The tools work in what is open**, and not in the files: there is only one suite, that of the person, with what is not saved. That is why `open_suite` does not leave anything unsaved behind.
- **A change is a function on the session** (`Job`), that the window does with `as_one`: all or nothing, and only one step to undo. It is the same `Session` as that of the boxes of the window, so what is written is the same.
- **What is of an agent is known** (`touched` and `made`, in `ui_agents.rs`): `undo` and `save` do not touch what the person has done.
- **The values of a step go by their type:** a text, a number or `true` are written as such, and what comes from another place says from which one, `{"variable": "x"}`. The names of the comparisons are those of `describe.rs`, because a checkpoint and a condition number them in another way.
- **The agents look at the programs with an inspector of their own** (`app.rs`), that is kept for two minutes, because the numbers of the controls are of that connection. Only one can look inside of a Delphi program: a run and the inspector of the window make it let go, and it makes that of the window.
- **Everything of the window is done in its thread.** The one of an agent leaves a job (`Wire`), wakes the window up and waits. They are done in `App::logic`, that is called also with the window minimized.
- **Asking for the tools does not open Studio.** The programs of the agents begin all their servers each time, and most of the times this one is not used.
- **A pipe and not a port.** Only this user can open it (its description of security has no one else), nobody of another computer, and a web page cannot reach it. The name is of the first Studio that takes it: another copy of the program, in its folder, tries again until it is closed.
- **Studio is opened without what the bridge has from the agent**, and out of its job when Windows allows it: if not, the agent would wait for Studio to be closed, or would close it with what is not saved.
- **What is allowed is looked at in each call**, in Studio. The bridge has no settings.
- **Text and not JSON.** The answers are for a model: a sentence for each step takes much less than its fields. What is long goes in parts, and says at the end with which `skip` it goes on.
- **What is not understood is an error**, also a parameter that a tool does not have. If not, the agent believes that it was followed.
- **`run` waits as much as 50 seconds** and then says how it goes: many programs do not wait more for a tool.
- **`--keep-map` and `--no-retry` in the runs of an agent:** to be able to run is not to be able to change the files of the suite, and it decides by itself what to run again.

The tools are tested with a `Host` without a window (`agents/tests.rs`); the window, with one that paints in memory (`an_agent_works_in_the_window`); and the bridge, with a false Studio.
