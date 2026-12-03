# TUI actions and their CLI commands

Rework wave 0 inventory for rulebook §20 ("every TUI action has a CLI equivalent") and
decision Q7 (docs/compliance-rework-plan.md). Read from the key handlers at `4212e84`:
`src/tui/app.rs` (client TUI) and `src/tui/server.rs` (server TUI).

**Status key:**
- **same**: the CLI does the same thing through the same code;
- **partial**: the CLI covers it with less, or only as part of another command;
- **gap**: no CLI command;
- **n/a**: not an action (cursor movement, display toggles, screens of later phases).

Gaps become new CLI commands in wave 5. They are additions and change no existing
behaviour.

## Client TUI (`magvault ui`, client config)

### Dashboard

| Key | Action | CLI | Status |
|---|---|---|---|
| `i` / Enter | open Ingest | `magvault ingest` | same (see Ingest) |
| `j` | open Job card | `magvault jobcard` | same |
| `y` | sync pending mags | `magvault sync` | same |
| `r` | refresh (cards, sets, server state) | `magvault cards`, `magvault usb status`, `magvault staging` | partial: no single view of the server's state (see gap G1) |
| — | dashboard view: server reachable, committer up or down, this key's role, pending count | — | **gap G1** |
| `d` | technical details on / off | — | n/a (display) |
| `g` `l` `h` `s` | Logging, Library, Server dashboard, Settings | — | n/a (later phases, stub screens) |
| F1, `q` | help, quit | `--help` | n/a |

### Ingest screen

| Key / pane | Action | CLI | Status |
|---|---|---|---|
| 1 Detected, Enter | pick a detected card (probe) | `magvault ingest [<card>]`, `--scan-root` | same |
| 1 Detected, manual path | ingest a folder that is not detected | `magvault ingest <path>` | same |
| 2 Card | card summary: clips, fps, resolution, GOP, dump state | `magvault cards` (layout, camera, size, dump state); `ingest` prints the full summary before it asks | **partial (gap G2):** no summary without starting an ingest |
| 3 Project, Enter | choose a project | `--project`, `--project-id` | same |
| `n` | new temp project | `magvault projects new` | same |
| `e` (3 Project) | edit a local temp | `magvault projects edit` | same |
| Delete (3 Project) | delete a local temp (asks) | `magvault projects delete [--yes]` | same |
| 4 Details | camera, format, gamma, gamut, shoot date, notes, model | `--camera --format --gamma --gamut --shoot-date --notes --model` | same |
| 5 Targets | staging / server direct / field set (+ mirror) | `--via staging\|set\|direct`, `--set`, `--mirror-set` | same |
| `p` | pull (start the ingest) | `magvault ingest … --yes` | same |
| `p` on a dumped card, confirm | ingest again as a new mag | `--force` | same |
| `p` on a mixed card, confirm | accept a card that names several cameras | `--mixed-ok` | same |
| `o` | Prepare a field set (master, then slave; sudo) | `magvault usb prepare`, `usb prepare-master`, `usb prepare-slave` | same |
| `c` | Clean a synced field set (sudo) | `magvault usb clean [--set] [--yes]` | same |
| `x` / Ctrl+C while a step runs | cancel the step | Ctrl+C | same |
| password popup | sudo password for Prepare / Clean | sudo's own prompt | same |
| `l` | the screen's log of this session | the CLI prints the same lines to the terminal; the daily log file | same |
| `r` | rescan | re-run the command | n/a |
| Tab / arrows / Space | move, select | — | n/a |

### Job card screen

| Key | Action | CLI | Status |
|---|---|---|---|
| — | every open project's Job card, this key's role | `magvault jobcard` | same |
| `e` | change a project's requirements (producer key) | `magvault jobcard <project> --require-…` | same |
| `e` (normal key, local temp, sending) | refusals, logged | the same refusals and log lines | same |
| `r` | refresh | re-run | n/a |

## Server TUI (`magvault ui`, server config)

### Dashboard

| Key | Action | CLI | Status |
|---|---|---|---|
| `m` | open the Project manager | `magvault projects` | same (see below) |
| `t` | open the Encoder (admin) | `magvault encoder` | same (see below) |
| `t` (producer) | refused, logged by serve (`encoder-open`) | `magvault encoder pause` as the producer: refused, logged | same |
| — | dashboard view: serve alive or not, counts (open real, temps, temp mags, closed, queued jobs), encoder line, recent log lines | `projects --all`, `encoder status`; serve's state is not shown by any command | **gap G3** |
| `r`, `d`, F1, `q` | refresh, details, help, quit | — | n/a |

### Project manager screen

| Key | Action | CLI | Status |
|---|---|---|---|
| — | open (and closed) projects, (T) for temps | `magvault projects [--all]` | same |
| — | details pane: requirements, notes, mags, project log | `magvault projects`, `magvault project-log <project>` | partial: no per-project detail view (mags of a project, notes) (**gap G4**) |
| `n` | create a real project | `magvault projects create` | same |
| `e` | rename and/or change requirements | `projects rename`, `projects requirements` | same (the form sends one or both requests) |
| `a` | approve a temp (optionally renamed) | `projects approve [--name]` | same |
| `m` | merge a temp into a real project | `projects merge --into` | same |
| `c` | close / reopen (confirm) | `projects close`, `projects reopen` | same |

### Encoder screen (admin)

| Key | Action | CLI | Status |
|---|---|---|---|
| — | queue: active with progress, waiting, failed with reason, latest done; backend; default profiles | `magvault encoder status` | same |
| — | selected job details: output folder, runs, UUID, not-a-proxy note | `encoder status` (one line per job) | **gap G5:** no per-job detail |
| `p` | pause / resume | `encoder pause`, `encoder resume` | same |
| `r` | retry | `encoder retry <job>` | same |
| `c` | cancel (confirm) | `encoder cancel <job>` | same |
| `u` | re-queue (confirm) | `encoder requeue <job>` | same |
| `+` / `-` | priority | `encoder priority <job> <n>` | same |
| `n` | new ad-hoc job: mag → whole or files → profile | `encoder new <mag> --profile <id> [--file <rel>]…` | partial: the CLI cannot list a mag's clips to choose from (**gap G6**) |
| `e` | Profile Editor | — | n/a (Phase 5) |

## Gaps (new CLI commands for wave 5)

| Gap | TUI | Proposed command (name to settle in wave 5) |
|---|---|---|
| G1 | client dashboard's server state | `magvault status` on a client: gate reachable, serve alive / committer down, this key's role, pending mags |
| G2 | Ingest card summary without ingesting | `magvault cards --details` (fps, resolution, GOP, clips, dump state per card) |
| G3 | server dashboard | `magvault status` on the server: serve alive, project and job counts, encoder line |
| G4 | Project manager details pane | `magvault projects show <project>` (requirements, notes, mags, state) |
| G5 | Encoder job details | `magvault encoder show <job>` |
| G6 | the ad-hoc job's clip list | `magvault encoder clips <mag>` (or `projects show` listing mags and clips) |

G1 and G3 may be one `status` command that adapts to the config's mode. These are the only
actions without a CLI path. Every write action already has one.
