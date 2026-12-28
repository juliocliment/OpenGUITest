# Contributing

Thank you for your interest. This is a personal project, kept in spare time: answers may take a while.

## Before anything else

- **Do not send anything of your company.** Suites, logs, pictures, scripts, name maps and names of servers or people are often confidential, and everything here is public, also what is removed later. Make a small example instead, with invented names.
- **Do not send anything of TestComplete:** neither its files nor its code, its icons or its texts. How it behaves can be told in your own words.
- **A security problem is not an issue:** use *Report a vulnerability*, in the *Security* tab of the repository, that is private.

## Something does not work, or is missing

Open an [issue](https://github.com/juliocliment/OpenGUITest/issues). In a bug, what helps most is the smallest suite that has it, and what TestComplete does with the same one. First look at the [comparison](docs/comparison.md): it may be known.

Web and mobile testing are out of scope.

## Changes

1. For something big, open an issue before writing it, so that nobody works in vain.
2. Fork the repository and start from `develop`. The pull request goes **to `develop`**, not to `main`: what arrives to `main` is published.
3. One thing in each pull request, with its test.
4. Everything has to pass:

   ```powershell
   .\build.ps1
   cargo test --profile testing
   ```

What has to be installed is in the [README](README.md#build). How all this is made is in [docs/internals](docs/internals/README.md), and the rules of the code, with the steps of the most common changes, in [AGENTS.md](AGENTS.md). They are also for people. The ones that matter most:

- What is written in a file has to be as TestComplete writes it, and what is not touched stays the same, byte by byte.
- What is not understood is shown and kept. A test must never look right when a step did nothing.
- No workarounds for one test or one application: find out what TestComplete does in general.
- Code, comments, documentation and commits are in English. The commits, as `Type - Description`: `Feat`, `Fix`, `Doc`, `Test`, `Refactor` or `Chore`.
- When something becomes supported, or stops being so, the [comparison](docs/comparison.md) says it, also in its summary.

Code made with the help of an AI is welcome, if you have read it, understand it and have tried it.

## Another language for the editor

Copy `lang/es.tsv` with the code of the language, such as `fr.tsv`. In each line, the English text, a tab and its translation. What is missing is seen in English.

## License

What you contribute is under the license of the project, [GPL 3](LICENSE.txt), and you have to be allowed to give it: check your contract if you do it at work.
