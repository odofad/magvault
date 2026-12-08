# Magvault file formats

Rulebook §17: every format has a version line, a round-trip test, and control characters
escaped. This is the wave 0 inventory (docs/compliance-rework-plan.md) at `4212e84`.
Wave 6 adds the missing version lines in two steps, readers first.

The behaviour recording (`tests/contract/run.sh`) keeps a reference copy of every format
marked **recorded**, so any change to them shows up as a difference.

## Inventory

**Columns:**
- **Crosses machines:** written on one machine and read on another (server ↔ client, or
  a field drive moved between machines). These need the two-step rollout.
- **Version line:** the first line names the format and its version. *Q2* means wave 6
  adds one. *exempt* means an ephemeral marker (decision Q2).
- **Round trip:** a unit test that writes and reads the format back.

### Server

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init` | `config` | no | `format: magvault-path/1` | partial (`textfile::config_parsing`) | yes |
| `<config>/magvault.conf` | `init`, admin | `config` | no | `format: magvault/1` | partial (`textfile::config_parsing`) | yes |
| `<config>/cameras/*.cam` | shipped, admin | `profiles` | copied to clients by hand | **Q2** (comment line only) | `profiles::parses_plan_example` | yes |
| `<config>/encoders/*.enc` | shipped, admin | `profiles`, `encoder` | no | **Q2** (comment line only; `hevc-hq.enc` has none) | `profiles::parses_encoder_example` | yes |
| `<mag>/magcard.txt` | `ingest`, `reconcile`, `pullback` | `magcard`, `reconcile`, `sync`, `serve` | yes (client → server, field drives) | `format: magvault-magcard/1` | `magcard::roundtrip` | yes |
| `<mag>/.magvault/magcard.<date>-<time>.backup` | `reconcile`, `pullback` | people | no | (copy of a magcard) | — | yes |
| `<mag>/.magvault/magcard.lock` | `reconcile` | — | no | exempt (empty lock file) | — | yes |
| `<mag>/ascmhl/*.mhl`, `ascmhl_chain.xml` | `mhl` | ASC MHL tools | yes | ASC MHL v2.0 (XML namespace; not ours) | `mhl::names_and_xml` (writer only) | yes |
| `<incoming>/.<folder>.files` | `ingest` | rsync `--files-from` | no | exempt (transient, rsync's format) | — | no |
| `<incoming>/.<folder>.lock` | `ingest` | `ingest` | no | exempt (lock file) | — | no |
| `.results/projects.txt` | `serve` | gate → client (`projects.cache`) | **yes** | **Q2** | partial (`client::project_resolution…` reads it) | yes |
| `.results/requirements.txt` | `serve` | gate → client (`requirements.cache`) | **yes** | **Q2** | — | yes |
| `.results/cameras.txt` | `serve` | gate → client (`cameras.cache`) | **yes** | **Q2** | `client::server_camera_list_roundtrip_and_check` | yes |
| `.results/assignments.txt` | `serve` | gate → client (`assignments.cache`) | **yes** | **Q2** | `pullback::parse_lines` (reader only) | yes |
| `.results/producers.txt` | `serve` | gate | no (server only) | **Q2** | — | yes |
| `.results/<label>/<folder>.result` | `serve` | gate → client | **yes** | **Q2** (one word: `committed` or the error) | — | yes |
| `.results/<label>/jobcard-<id>.result` | `serve` | gate → client | **yes** | **Q2** | `projects::outcome_roundtrip` | yes |
| `.results/serve.alive`, `.producer-results/serve.alive` | `serve` (every 2 s) | gate, `projects` | via the gate | exempt (ephemeral heartbeat) | `gate::serve_state_from_heartbeat` (reader) | yes |
| `.producer/<id>.req` | `projects` CLI / server TUI | `serve` | no (same machine, other account) | `format: magvault-request/1` | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `.producer-results/<id>.result` | `serve` | CLI / server TUI | no | **Q2** | `projects::outcome_roundtrip` | yes |
| `.clients/<label>/jobcard/<id>.req` | gate (for the client) | `serve` | yes (client → gate) | `format: magvault-request/1` | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `.clients/<label>/.<folder>.ready` | gate | `serve` | yes | exempt (empty marker) | — | no |
| `.clients/<label>/.client-log` | gate (client lines) | `serve` (drained every 2 s) | yes | exempt (transient queue: `<epoch> <LEVEL> <message>` per line) | `serve::client_lines_rate_limited_and_debug_filtered`, `gate::client_lines_…` | no |
| `logs/<date>.log` | `log` | people, the e2e | no | none: a line format (`<time>  <LEVEL>  <module>  <message>`); log wording is a contract (§9) | — | yes (wording) |

### Client

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init --mode client` | `config` | no | `format: magvault-client-path/1` | partial | yes |
| `<config>/magvault.conf` | `init --mode client` | `config` | no | `format: magvault/1` | partial | yes |
| `<config>/temp-projects.txt` | `temps` | `temps` | no | **Q2** (a `#` header comment only) | `temps::file_roundtrip` | yes |
| `<config>/projects.cache` | `client` (from the gate) | `client` | copy of a server export | **Q2** | — | yes |
| `<config>/requirements.cache` | `client` | `client` | copy of a server export | **Q2** | — | yes |
| `<config>/cameras.cache` | `client` | `client` | copy of a server export | **Q2** | `client::server_camera_list_roundtrip_and_check` | yes |
| `<config>/assignments.cache` | `client` | `pullback` | copy of a server export | **Q2** | `pullback::parse_lines` (reader) | yes |
| `<config>/role.cache` | `client` | `client`, TUI | copy of a gate answer | **Q2** (one word) | — | yes |
| `<config>/dumps.txt` | `staging` | `staging`, `cards` | no | **Q2** | `staging::dump_colours` (partial) | yes |
| `<logs>/issues.pending` | `client` | `client` (sent through the gate) | yes (sent) | **Q2** (`<LEVEL> [<time>] <message>` per line) | — | no |
| `<staging>/.magvault/synced` | `staging` | `staging` | no | **Q2** | `staging::synced_list_and_pending` | yes |
| `<drive>/magvault-backup.txt` | `fieldset`, root helper | `fieldset`, root helper | yes (drives move) | `format: magvault-backup/1` | `fieldset::backup_file_roundtrip_and_validation` | yes |
| magcard / MHL in staging and on drives | as on the server | | yes | as on the server | | yes |

## Wave 6 step 1: readers accept the version line

Every reader below reads a file with or without its version line
(`textfile::versioned`). A first line naming another format or version is not read as data
(the reader's own "unreadable" case, given per row). No writer adds the lines yet: step 2
does, after this step runs on both elever and rafiki.

| File | Version line | Reader | Another version | Round-trip test |
|---|---|---|---|---|
| `.results/projects.txt`, `projects.cache` | `magvault-projects/1` | `client::parse_projects` (client), gate Job card name lookup | empty list | `serve::exports_read_back_…`, `caches::client_caches_roundtrip_…` |
| `.results/requirements.txt`, `requirements.cache` | `magvault-requirements/1` | `client::parse_requirements` | empty list | same two |
| `.results/cameras.txt`, `cameras.cache` | `magvault-cameras/1` | `client::parse_cameras` | empty list | same two |
| `.results/assignments.txt`, `assignments.cache` | `magvault-assignments/1` | `pullback::parse` | empty list | `serve::exports_read_back_…`, `pullback::parse_lines` |
| `.results/producers.txt` | `magvault-producers/1` | `projects::parse_producers` (gate) | no producer | `jobcard::producers_list_roundtrip_…` |
| `.results/<label>/<folder>.result` | `magvault-commit-result/1` | gate `status` (answers the line alone) | `error: unknown format …` | `gate::commit_result_read_…` |
| `<id>.result`, `jobcard-<id>.result` | `magvault-outcome/1` | `request::parse_outcome` | a refusal naming the format | `request::outcome_roundtrip` |
| `role.cache` | `magvault-role/1` | `caches::parse_role` | role unknown | `caches::client_caches_roundtrip_…` |
| `*.cam` | `magvault-camera/1` | `profiles::parse_camera` | invalid profile | `profiles::shipped_profiles_read_…` |
| `*.enc` | `magvault-encoder/1` | `profiles::parse_encoder` | invalid profile | same |
| `dumps.txt` | `magvault-dumps/1` | `staging::parse_dumps` | empty ledger | `staging::dumps_ledger_roundtrip_…` |
| `temp-projects.txt` | `magvault-temp-projects/1` (above the `#` header) | `temps::parse` | no temps | `temps::file_roundtrip` |
| `.req` (requests) | `seq: <n>` line (D2); the version line is already there | `Request::parse` (`Request::seq`) | a non-number is refused | `request::request_seq_line_is_read_when_present` |

Not in this step: `<staging>/.magvault/synced` and `issues.pending` (both **Q2** above).

## Summary

- **With a version line (6):** `path.conf` (server, client), `magvault.conf`, magcard,
  request (`.req`), field backup file. ASC MHL carries the standard's own version.
- **Need one (Q2, wave 6), 19:**
  - camera profiles;
  - encoder profiles;
  - the four serve exports and `producers.txt`;
  - commit results;
  - Job card and producer results;
  - temp projects;
  - the four client caches and `role.cache`;
  - `dumps.txt`;
  - `synced`;
  - `issues.pending`.
- **Exempt (ephemeral):** heartbeats, `.ready` markers, lock files, `.files` lists, the
  client log queue. The daily log is a line format whose wording is the contract, so it gets
  no version line.
- **Round-trip tests missing (wave 6):**
  - the serve exports `projects.txt` and `requirements.txt`, with their caches;
  - `producers.txt`;
  - commit results;
  - `role.cache`;
  - `issues.pending`;
  - `dumps.txt` (full);
  - `assignments.txt` (writer side);
  - encoder profiles (writer: none; only shipped files).
- **Crossing machines, so readers must accept both forms first (wave 6, step 1):** the serve
  exports, commit and Job card results, `issues.pending`, and the field backup file (it
  already has a version line).
