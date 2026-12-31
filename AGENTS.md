# AGENTS.md: rules for anyone who changes EH3D-PHOENIX-3DP

EH3D-PHOENIX-3DP: the 3D-printing program of the PHOENIX family: it prepares models, slices them, writes safe G-code and talks to printers and to the server. Software licence: GPL-3.0-or-later; every source file starts with its header.

## 1. Before you start

1. Read `docs/STATUS.md`: what exists, what is missing, what the last change decided.
2. Read `docs/SCOPE.md` (what the program is for and what it never decides) and `docs/REQUIREMENTS.md` (the register of requirements and the test that shows each one).
3. Read `docs/NOT_YET.md` before adding an idea: it may be there on purpose.

## 2. Build and test

- The repository builds next to `EH3D-COMMON` (a sibling folder); the versions it needs are in the workflows and in `eh3d.project.json`. It is a workspace of nine crates; outside crates are taken only for the window and for TLS and the secure WebSocket.
- Run before every commit, with the same flags as the CI: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, `python -I tools/ci_validate.py` and `python tools/make_structure.py --check --readmes`.
- A heavy build runs in the CI, not on a machine that is short of memory; a change that adds a file adds it to `docs/structure.json` and regenerates the tree and the picture.

## 3. Code rules

- A reader never panics and never guesses. What it cannot understand is an error that names what and, when it has one, the number of its line.
- Every input file is hostile until it is shown otherwise: sizes, counts, number formats and nesting are checked before use, and everything is bounded.
- No `unwrap` or `expect` in code that handles an external value. No `unsafe` (the crate forbids it).
- A file that exists is never written over by accident, and a file that is read is never written to.
- Every value that is tuned (a limit, a tolerance, a time) is a setting in a configuration file, not a constant in the code; every option of security has a switch with the conservative value as its default.
- A rule of safety only ever makes a program refused or a warning louder. A value over a limit is refused with its key and never lowered in silence.
- Raw G-code and the start of a job are off until a person switches them on or answers the question.
- The number of tests in the READMEs is the real one: `tests/readme.rs` counts them.
- Output carries no date, host name or user name that the person did not give.

## 4. What the program must not do

- It does not control a printer by itself and does not decide that a print is safe.
- It does not lower a temperature or a limit in silence.
- It does not open a connection that the person did not name.
- Its documents and its code do not name anything private: no dates, no internal notes, no names of people or of tools that wrote the change.

## 5. Evidence

- A state in `docs/REQUIREMENTS.md` is `validated` only when a person has run the capability on the real machine it names. Nothing is green that has never run on the real thing.
- A requirement names a test that exists; when a requirement changes state, the row and `docs/STATUS.md` change in the same commit, and `tests/reqs.rs` says whether they agree.

## 6. Documents and languages

- The README exists in eight languages (English, Spanish, German, French, Italian, Japanese, Chinese and Portuguese of Portugal) and every word of the window and of the messages exists in the eight where the program has them.
- The file tree and the pictures are generated from `docs/structure.json` and `docs/architecture.json`; they are not edited by hand. The count of tests in the READMEs is the real one.
- Each change has a line in the `[Unreleased]` part of `CHANGELOG.md`, in English.

## 7. Clean room

- Ideas, flows and behaviours that can be seen from outside may be taken from other programs; their code, their texts, their files and their wording are not copied.
- Formats are learned from public specifications and from files of this project. The files of another program are read, never written.

## 8. Reporting

- A problem with a part of the program is reported with a small file that shows it. Real boards and real machine files are private: do not paste them into a report.
