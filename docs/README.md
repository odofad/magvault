# Magvault docs

Living documents stay in this folder. Historical reviews, test reports and mockups live in subfolders.

## Root (current reference)

- `design-philosophy.md` — the core principles Magvault is built around
- `glossary.md` — definitions of every term used in the project
- `architecture.md` — module map, data flow, config and state
- `coding-rulebook.md` — coding rules for all new and changed code
- `commit-rulebook.md` — how commits are written and what they contain
- `testing-guidelines.md` — how tests are written and run, how a hardware test is run and reported
- `compliance-rework-plan.md` — plan to bring the existing codebase in line with the rulebook
- `formats.md` — every file format Magvault writes (owner, version line, round-trip test)
- `tui-cli-parity.md` — every TUI action and its CLI command
- `app-access.md` — read access for other apps: the catalogue, archives and proxies, read-only (D36, proposed)
- `sop/` — standard operating procedures that ship with the program (`field-shoot.md`: before, during and after a field shoot; `samba-exports.md`: the export drop folder on Samba, for the server admin)
- `test-checklist.md` — hardware and test checklist
- `screen-tour.md` — the screens and states a hardware test captures at a phase gate
- `phase0.md`, `phase1.md`, `phase2.md` — phase implementation notes

## Subfolders

- `audits/` — code audits, plan audits, technical reviews, readiness notes
- `tests/` — hardware test reports and phase closure reports
- `mockups/` — TUI mockups for each module

PLAN.md at the repo root remains the behaviour and threat-model source of truth.
