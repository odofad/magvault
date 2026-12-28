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
- `action-letters.md` — the one letter for each kind of action, on every screen (D63)
- `app-access.md` — read access for other programs: the catalogue, archives and proxies, read-only (D36, Phase 8a)
- `magplay-answers.md` — Magvault's answers to MagPlay's questions (18 December 2026)
- `sop/` — standard operating procedures that ship with the program (`manual.md`: the operating manual, where to find what; `troubleshooting.md`: what you see and what to do; `cards.md`, `logging.md`, `producer.md`: the books by person; `library.md`: exports, cold and damaged mags; `updating.md`; `set-up-a-server.md`: a new server, and bringing an older one up to date, and drives moved to another server; `set-up-a-client.md`: a client, and letting it in with a code; `accounts.md`: who has access, administrators, taking access away; `server-health.md`: the dashboard's health lines and what to do; `zmags.md`: cold storage, from making a zmag to replacing a drive; `field-shoot.md`: before, during and after a field shoot; `samba-exports.md`: the export drop folder on Samba, for the server admin; `event-folder.md`: the event folder, for a new server and for moving an older one; `read-access.md`: read access for another program on the server; `reader-keys.md`: keys for programs on another machine; `snapshots.md`: the nightly snapshots of mags and proxies, and freeing their space; `client-gate.md`: what the client gate's account reads, and sshd's keys from the Key module only)
- `test-checklist.md` — hardware and test checklist
- `screen-tour.md` — the screens and states a hardware test captures at a phase gate
- `phase0.md`, `phase1.md`, `phase2.md` — phase implementation notes

## Subfolders

- `audits/` — code audits, plan audits, technical reviews, readiness notes
- `tests/plans/` — the plans of the hardware tests up to 26 December 2026; newer plans, and all reports, are in `odofad/test-evidence`
- `mockups/` — TUI mockups for each module (the design as drawn; the program and its F1 help say how a screen works now)
- `benchmark/` — the encoder benchmark scripts and their results (12 December 2026)

The family's shared documents (server layout, event folder, design principles, the project list) are in `odofad/MagStudio`.

`sop/`, `app-access.md`, `design-philosophy.md`, `formats.md` and `glossary.md` are public: they are on `main` too (`scripts/publish-main.sh`, PLAN.md D59). Everything else here is on `dev` only.

`STATUS.md` at the repo root says where the work stands, on one page. PLAN.md beside it remains the behaviour and threat-model source of truth.
