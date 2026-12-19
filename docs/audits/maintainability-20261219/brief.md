# Maintainability audit of Magvault — brief for each auditor

Repo: /home/claude/magvault (Rust, one crate plus a helper binary), branch main at 4608680. 56,753 lines in src/.
READ ONLY. Do not edit, build into the repo's target dir, commit or push. Do not run tests/run.sh or e2e scripts.
You may run read-only commands (grep, rg, wc, git log/blame/show, cargo metadata). If you must compile, use
`CARGO_TARGET_DIR=/tmp/audit/target cargo check` — but prefer reading.

Read first (quickly): docs/coding-rulebook.md (the house rules), docs/architecture.md (intended layout),
docs/audits/phase2-code-audit.md (the last maintainability audit, 3 Dec: see what it asked for and whether it held).

What is ALREADY measured mechanically, so do not report raw counts of these (tests/compliance.sh, baseline in
tests/compliance-baseline.txt): functions over 60/100 lines (29 over 60), files over 800 lines, bool parameters (32),
global statics (9), unwrap calls, positional row reads, SQL outside the store modules, state/kind/action literals,
prints in core, commands outside src/cmd.rs, unsafe outside sys/db, modules without docs or tests, fixed sleeps in e2e.
You MAY say that one of these measures is being gamed or misses the real problem, with evidence.

Look for what the measures miss — things that make the code hard or risky to change:
- duplication and near-duplication (copied logic between server and client, between TUI and CLI, between modules);
- module boundaries and coupling: who reaches into whom, layering broken (UI doing domain work, core knowing UI),
  god structs/enums, circular knowledge, re-exports that hide where things live;
- types: stringly-typed data that should be enums/newtypes, Option/tuple soup, parameters that travel in packs;
- error handling shape: lost context, errors turned into wrong answers (we just fixed several "unwrap_or_default
  on a read" cases that hid permission errors — look for more of that pattern), inconsistent messages;
- dead code, half-finished abstractions, leftovers of old designs, comments that no longer match the code;
- tests: what is hard to test and why, brittle tests (screen text, timing), fixtures copied around, gaps in
  areas that change often;
- naming and readability for a newcomer: where would a new developer get lost;
- anything that will hurt the next phases (Phase 7: a ratatui logging workflow and Library growth; Phase 8:
  catalogue copy for clients, claims, inbox requests v2; Phase 9: packaging).

For EVERY finding give: an id (your area letter + number), a one-line title, severity (high = will cause bugs or
block the next phases / medium = slows change / low = tidy), the evidence as file:line (several if it is a
pattern), and a concrete fix in a sentence or two, with a rough size (S < 1 h, M < 1 day, L more). Verify every
finding by reading the code: no guesses, no findings from names alone. Prefer 8–20 strong findings over 50 weak
ones. Also list up to 5 things that are done well and should be kept (short).

Write your report in plain, short sentences to /tmp/audit/<AREA>.md (the file name you are given), then reply
with a 5-line summary. Markdown, no preamble.
