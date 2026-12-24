# Magvault file formats

Rulebook §17: every format has a version line, a round-trip test, and control characters
escaped. This is the wave 0 inventory (docs/compliance-rework-plan.md) at `4212e84`.
Wave 6 adds the missing version lines in two steps, readers first.

The behaviour recording (`tests/contract/run.sh`) keeps a reference copy of every format
marked **recorded**, so any change to them shows up as a difference.

## Inventory

`inbox/`, `answers/`, `events/`, `readers/` and `library/` are in the event folder (`event_folder:` in path.conf, PLAN.md
D42). An install without one has them under the incoming root as `.producer/`, `.admin/`,
`.clients/<label>/jobcard/` (answered `jobcard-<id>.result`), `.producer-results/` and `.results/`.

**Columns:**
- **Crosses machines:** written on one machine and read on another (server ↔ client, or
  a field drive moved between machines). These need the two-step rollout.
- **Version line:** the first line names the format and its version (every reader also
  accepts a file without it, as written before Wave 6). *exempt* means an ephemeral
  marker (decision Q2).
- **Round trip:** a unit test that writes and reads the format back.

### Server

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init` | `config` | no | `format: magvault-path/1` | partial (`textfile::config_parsing`) | yes |
| `<config>/magvault.conf` | `init`, admin | `config` (`Settings`, checked whole at load and by `read_settings`, D50) | no | `format: magvault/1` | partial (`textfile::config_parsing`); checks `config::settings::a_bad_server_value_names_the_file_line_and_key` | yes |
| `<config>/cameras/*.cam` | shipped, admin | `profiles` | copied to clients by hand | `format: magvault-camera/1` (shipped files) | `profiles::shipped_profiles_read_…` | yes |
| `<config>/encoders/*.enc` | shipped, admin | `profiles`, `encoder` | no | `format: magvault-encoder/1` (shipped files) | `profiles::shipped_profiles_read_…` | yes |
| `<mag>/magcard.txt` | `ingest`, `reconcile`, `pullback` | `magcard`, `reconcile`, `sync`, `serve` | yes (client → server, field drives) | `format: magvault-magcard/2` (`# projects`: `project_uuid \| project_name \| mag_number \| display_name`, PLAN.md D3; from schema 10 the header has `location:`, `kind:`, `camera_operator:` (a person's id) and `primary_project:`, D37, D39, D40, empty or missing on older cards); `/1` still read (one project from `project_uuid:` / `project_name:`, no number); a newer version is never rewritten (D3 guard) | `magcard::roundtrip`, `reconcile::a_newer_card_is_said_and_never_replaced_or_rewritten` | yes |
| `<mag>/.magvault/magcard.<date>-<time>.backup` | `reconcile`, `pullback` | people | no | (copy of a magcard) | — | yes |
| `<mag>/.magvault/magcard.lock` | `reconcile` | — | no | exempt (empty lock file) | — | yes |
| `<bins>/<export>/exportcard.txt` (in `<bins>/.exporting-<export>/` until every mag on it is copied) | `serve` (Library requests, the export worker) | `library`, the server TUI, the gate (`library-export`), people | no (the client gets the gate's answer) | `format: magvault-exportcard/2`: the header (`name`, `project_uuid`, `project_name`, `created`, `created_by`, `updated`, `notes`), then `# mags` and one `mag folder \| copy state` line each (`queued`, `pulling`, `checking` (there already, being checked; schema 12), `copying`, `done`, `failed`; D35). `/1` listed clips and is not read (its exports went with schema 11). A newer version is never written over (D3 guard) | `card::the_card_reads_back_…`, `card::a_write_keeps_the_card_before_as_the_one_backup` | no |
| `<bins>/<export>/exportcard.txt.backup` | `serve` | people | no | (copy of the export card before the last change) | `card::a_write_keeps_…` | no |
| `<bins>/<export>/<mag folder>/` | `serve` (the export worker) | people (over Samba, D38) | no | the mag as ingested, every file (its `magcard.txt` and ASC MHL too, not `.magvault/`), checked against the stored SHA-256: built inside the hidden export (`<bins>/.exporting-<export>/`, renamed into place when every mag checks out), or for an export already shown in `.exporting-<mag folder>/` and renamed into place; files 0640, folders 0770 | `export::a_new_export_is_built_…`, `export::a_mag_added_later_…` | no |
| `<mag>/ascmhl/*.mhl`, `ascmhl_chain.xml` | `mhl` | ASC MHL tools | yes | ASC MHL v2.0 (XML namespace; not ours) | `mhl::names_and_xml` (writer only) | yes |
| `<incoming>/.<folder>.files` | `ingest` | rsync `--files-from` | no | exempt (transient, rsync's format) | — | no |
| `<incoming>/.<folder>.lock` | `ingest` | `ingest` | no | exempt (lock file) | — | no |
| `<db>/exports.lock` | `serve` (the export worker, Library requests) | `serve` | no | exempt (empty lock file, held while an export card is written or an export folder renamed) | — | no |
| `readers/catalogue-1.sqlite`, `library/catalogue-1.sqlite` | `serve` (its catalogue thread) | programs outside Magvault | **yes** | `meta.format`: `magvault-catalogue/1` | `catalogue::build::version_1_keeps_every_table_and_column_…` | no |
| `readers/share.txt`, `library/share.txt`, `/run/magvault/share.txt` | `serve`, at start | programs outside Magvault | **yes** | `format: magvault-share/1` | `catalogue::share::share_txt_names_…` | no |
| `answers/projects.txt` | `serve` | gate → client (`projects.cache`) | **yes** | `format: magvault-projects/1` | `serve::exports_read_back_…` | yes |
| `answers/requirements.txt` | `serve` | gate → client (`requirements.cache`) | **yes** | `format: magvault-requirements/1` | `serve::exports_read_back_…` | yes |
| `answers/cameras.txt` | `serve` | gate → client (`cameras.cache`) | **yes** | `format: magvault-cameras/2` | `serve::exports_read_back_…` | yes |
| `answers/assignments.txt` | `serve` | gate → client (`assignments.cache`) | **yes** | `format: magvault-assignments/2` | `serve::exports_read_back_…` | yes |
| `<config>/locations.txt` | `serve` (`location-add`, `location-retire` from admins and producers) | `lists`, `magvault locations` | no | `format: magvault-locations/1` | `lists::the_list_is_added_to_retired_from_and_published` | no |
| `answers/locations.txt` | `serve` | gate → client (`locations.cache`) | **yes** | `format: magvault-locations/1` | `lists::the_list_is_added_to_retired_from_and_published` | no |
| `<config>/people.txt` | `serve` (`person-add`, `person-rename` from admins and producers) | `lists::people`, `magvault people` | no | `format: magvault-people/1` | `people::people_are_added_once_renamed_by_id_and_published` | no |
| `answers/people.txt` | `serve` | gate → client (`people.cache`) | **yes** | `format: magvault-people/1` | `people::people_are_added_once_renamed_by_id_and_published` | no |
| `answers/producers.txt` | `serve` | gate | no (server only) | `format: magvault-producers/1` | `jobcard::producers_list_roundtrip_…`, `published::every_list_reads_back_what_it_wrote` | yes |
| `answers/<label>/<folder>.result` | `serve` | gate → client | **yes** | `format: magvault-commit-result/1`, then the answer line | `gate::commit_result_read_…` | yes |
| `answers/<label>/<id>.result` | `serve` | gate → client | **yes** | `format: magvault-outcome/1` | `projects::outcome_roundtrip` | yes |
| `answers/serve.alive`, `answers/producer/serve.alive` | `serve` (every 2 s) | gate, `projects` | via the gate | exempt (ephemeral heartbeat) | `gate::serve_state_from_heartbeat` (reader) | yes |
| `inbox/producer/<id>.req` | `projects` CLI / server TUI (any account but serve's) | `serve` | no (same machine, other account) | `format: magvault-request/1` | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `inbox/admin/<id>.req` | server TUI / CLI as the account serve runs as (the admin) | `serve` | no (same account; the folder is 0700) | `format: magvault-request/1`; the only place admin-only actions (encoder, settings, keys, zmag) are taken from | `project_manager::admin_only_requests_come_only_from_the_admins_spool…` | no (applied and removed) |
| `answers/producer/<id>.result`, `answers/admin/<id>.result` | `serve` | CLI / server TUI | no | `format: magvault-outcome/1` | `projects::outcome_roundtrip` | yes |
| `inbox/<label>/<id>.req` | gate (for the client) | `serve` | yes (client → gate) | `format: magvault-request/1` | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `inbox/<account>/<id>.req` | a program on the server that may ask for cold mags (D36) | `serve` | **yes** | `format: magvault-request/1`, `action: mag-pull` only; answered in `answers/<account>/<id>.result`, which stays 7 days | `askers::a_programs_folder_is_its_own_…` | no (applied and removed) |
| `inbox/.reader-keys/<label>/<id>.req` | gate (for a reader key: `pull`) | `serve` | yes (gate → serve) | the same; answered beside it, `<id>.result` | `askers::a_reader_key_asks_…` | no (applied and removed) |
| `inbox/<sender>/seq` | the request writer (`projects::next_request_seq`) | the request writer | no | `format: magvault-seq/1`, then the last number given out | `request::a_spools_sequence_numbers_grow_…` | yes |
| `.clients/<label>/.<folder>.ready` | gate | `serve` | yes | exempt (empty marker) | — | no |
| `.clients/<label>/.client-log` | gate (client lines) | `serve` (drained every 2 s) | yes | exempt (transient queue: `<epoch> <LEVEL> <message>` per line) | `serve::client_lines_rate_limited_and_debug_filtered`, `gate::client_lines_…` | no |
| `<config>/client-keys.txt` | `serve` (Key module requests) | `keys`, `magvault authorized-keys` (sshd) | no (sshd reads it on the server) | `format: magvault-client-keys/1`, then `<label> <type> <base64>` per key; mode 0640 | `keys::keys_are_added_once_and_revoked_…` | no |
| `/run/magvault/health` (`MAGVAULT_HEALTH_FILE`) | `serve` (`health`), every 60 s | `magvault status --check`, the gate's `health`, the dashboard, Vitalstatistix | yes (the gate's `health`; stix's collector) | `format: app-health/1` (Vitalstatistix's, not a `magvault-*` format); mode 0644 | `health::the_file_lists_at_most_five_problems_…` | through `status --check` and the gate (the file itself changes with time) |
| `<zmag>/magvault-zmag.txt` | `serve` (zmag worker: when it is missing, after each copy) | people (PLAN.md "On-zmag manifest") | travels with the zmag | `format: magvault-zmag/1`, then `id:`, `role:`, `created:`, `# mags`, `mag: <uuid>` lines | `zmag::copy::a_queued_copy_runs_…` | no |
| `<incoming>/.zmag-copy-<job>.list` | serve (zmag copy) | rsync `--files-from` | no | exempt (transient, rsync's format) | — | no |
| `<mags>/.clearing-<folder>/` | serve (`mag-purge`: the cleared mag's folder, renamed whole) | the root helper (`zmag-clear` deletes it) | no | exempt (a mag folder awaiting deletion) | `zmag::apply::evict_needs_two_copies_…` | no |
| `<incoming>/.pull-<folder>/`, `.pull-<folder>.list` | serve (cold pull: the copy before its check and rename into `mags/`) | serve | no | exempt (transient: a mag folder, rsync's list) | — | no |
| `<events>/<time>-<seq>-<event>.txt` | `serve` (from `event_outbox`, every 2 s; deleted after 30 days) | outside scripts (PLAN.md D29), never Magvault | no | `format: magvault-event/1`, then `seq:`, `event:`, `at:` and the event's fields (below); mode 0640 | `events::an_event_file_reads_back_…` | no |
| `share/third-party.txt` (source tree; built into the program) | `tests/third-party.sh --update`, from Cargo.lock | `about` (`magvault about`, the TUI About page, D44); `tests/run.sh` checks it is current | no | `format: magvault-third-party/1`; then `<crate> <version> <licence>`, one a line, `#` comments | `about::tests::the_page_names_…` | through `magvault about` |
| `logs/<date>.log` | `log` | people, the e2e | no | none: a line format (`<time>  <LEVEL>  <module>  <message>`); log wording is a contract (§9) | — | yes (wording) |

### Client

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init --mode client` | `config` | no | `format: magvault-client-path/1` | partial | yes |
| `<config>/magvault.conf` | `init --mode client` | `config` (`ClientSettings`, checked whole at load, D50) | no | `format: magvault/1` | partial; checks `config::settings::a_bad_client_value_names_its_line` | yes |
| `<config>/temp-projects.txt` | `temps` | `temps` | no | `format: magvault-temp-projects/1`, above the `#` header | `temps::file_roundtrip` | yes |
| `<config>/projects.cache` | `client` (from the gate) | `client` | copy of a server export | `format: magvault-projects/1` | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/requirements.cache` | `client` | `client` | copy of a server export | `format: magvault-requirements/1` | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/cameras.cache` | `client` | `client` | copy of a server export | `format: magvault-cameras/2` (`/1` from an older server) | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/assignments.cache` | `client` | `pullback` | copy of a server export | `format: magvault-assignments/2` (`/1` from an older server) | `published::every_list_reads_back_what_it_wrote`, `pullback::the_cache_keeps_the_answer_…` | yes |
| `<config>/locations.cache` | `client` (on sync and `magvault locations`) | `client`; its time is the last sync | copy of a server export | `format: magvault-locations/1` | `caches::locations_offline_are_the_copy_kept_and_a_bad_copy_is_said` | no |
| `<config>/people.cache` | `client` (on sync and `magvault people`) | `client`; its time is the last sync | copy of a server export | `format: magvault-people/1` | `caches::locations_offline_are_the_copy_kept_and_a_bad_copy_is_said` | no |
| `<config>/role.cache` | `client` | `client`, TUI | copy of a gate answer | `format: magvault-role/1`, then one word | `caches::the_role_cache_reads_with_and_without_a_version_line` | yes |
| `<config>/dumps.txt` | `staging` | `staging`, `cards` | no | `format: magvault-dumps/1` | `staging::dumps_ledger_roundtrip_…` | yes |
| `<logs>/issues.pending` | `client` | `client` (sent through the gate) | yes (sent) | `format: magvault-issues/1`, then `<LEVEL> [<time>] <message>` per line (the gate gets the lines only) | `issues::the_gate_gets_the_queued_lines_…` | no |
| `<staging>/.magvault/synced` | `staging` | `staging` | no | `format: magvault-synced/1` | `staging::synced_list_and_pending` | yes |
| `<drive>/magvault-backup.txt` | `fieldset`, root helper | `fieldset`, root helper | yes (drives move) | `format: magvault-backup/1` | `fieldset::backup_file_roundtrip_and_validation` | yes |
| magcard / MHL in staging and on drives | as on the server | | yes | as on the server | | yes |

### Gate answers (Library)

Not files: what the gate prints to a client key (`magvault gate`, read by
`client::Transport`). They cross machines, so they carry a version line like the files.
Fields are separated by ` | `; the free-text field (a name, a path) is last.

| Gate verb | Version line | Lines | Reader | Another version | Round-trip test |
|---|---|---|---|---|---|
| `library-projects` | `magvault-library-projects/1` | `uuid \| open/closed \| real/temp/unassigned \| name`, every project (Unassigned first, then open, then closed; Unassigned since D35) | `library::gate::parse_projects` | empty list | `library::gate::the_answers_read_back_on_the_client` |
| `library-mags <project>` | `magvault-library-mags/3` | `uuid \| state \| on server \| name \| folder`, newest folder first (state: `online`, `cold`, `pulling`, …; on server: `yes` when the folder is in the mags folder, so a cold one is hot & cold; name: the mag's display name in that project, PLAN.md D2; `/2` had no name and is still read, each mag named by its folder; `/1` had no on-server field) | `parse_mags` | empty list | same |
| `library-clips <mag>` | `magvault-library-clips/2` | `uuid \| proxy state \| extension or - \| frame rate or - \| path`: the proxy's state in the database and the extension of its file in `proxies/db/<folder>/` (`<path>.<ext>`), `-` when there is no file; the clip's frame rate as stored (`25/1i`), `-` when not known. `/1` had no frame rate and is still read | `parse_clips` | empty list | same |
| `library-export <export>` | `magvault-library-export/2` | `id:`, `name:`, `project:`, then `mag: mag uuid \| mag state \| copy state \| mag folder`, after a mag whose copy failed `why: mag uuid \| reason`, `pull: mag uuid \| state` and, where a zmag has the mag, `held: mag uuid \| zmag-02 or zmag-05` lines; nothing after the version line when there is no such export (`/1` listed clips; not read) | `parse_export` | no export | same |
| `library-exports` | `magvault-library-exports/1` | `uuid \| project uuid or - \| name`, every export by name (the name prompt reopens one when its name is typed again) | `parse_exports` | empty list | same |

An export request through the gate (`export-create`, `export-add`) is refused: exports are
the server admin's (PLAN.md D35). The refusal is queued for the server log.

## Wave 6: version lines

Step 1 (`036686d`, deployed on elever and rafiki) made every reader below read a file with
or without its version line (`textfile::versioned`). Step 2 makes every writer put the
line first. A first line naming another format or version is not read as data (the
reader's own "unreadable" case, given per row).

| File | Version line | Reader | Another version | Round-trip test |
|---|---|---|---|---|
| `answers/projects.txt`, `projects.cache` | `magvault-projects/1` | `published::parse_projects` (client, and the gate's Job card name lookup) | empty list | `serve::exports_read_back_…`, `published::every_list_reads_back_what_it_wrote` |
| `answers/requirements.txt`, `requirements.cache` | `magvault-requirements/1` | `published::parse_requirements` | empty list | same two |
| `answers/cameras.txt`, `cameras.cache` | `magvault-cameras/2`: `id \| formats \| gammas \| gamuts \| short_name` (the profile's `short_name:`, or its id when it has none; a client names mags with it, PLAN.md D2); `/1` (no short name) and a list with no version line are read as `/1`, the id standing in | `published::parse_cameras` | empty list | same two |
| `answers/assignments.txt`, `assignments.cache` | `magvault-assignments/2`: `mag_uuid \| project_uuid \| mag_number \| project_name \| kind`, a line for each project of each mag, in the order it joined them (PLAN.md D3); `/1` (one line a mag, no number: `mag_uuid \| project_uuid \| project_name \| kind`) and a list with no version line are read as `/1` | `published::parse_assignments` | empty list | `serve::exports_read_back_…`, `published::every_list_reads_back_what_it_wrote` |
| `<config>/locations.txt`, `answers/locations.txt`, `locations.cache` | `magvault-locations/1`: `name \| state \| added_at \| added_by`, state `in use` or `retired`; the name in folder form (letters, digits, `-`; at most 24; PLAN.md D37) | `lists::parse_locations` | refused: the line or format is named, never an empty list (a client would offer no location) | `lists::the_list_is_added_to_retired_from_and_published`, `lists::a_bad_list_is_said_not_skipped` |
| `<config>/people.txt`, `answers/people.txt`, `people.cache` | `magvault-people/1`: `id \| name \| added_at \| added_by`; the id a UUID, fixed for good (a camera operator and a clip's people point to it); the name one spelling (letters, digits, spaces and `-` `'` `.`; at most 48; PLAN.md D39) | `people::parse_people` | refused: the line or format is named, never an empty list | `people::people_are_added_once_renamed_by_id_and_published`, `people::a_bad_people_list_is_said_not_skipped` |
| `answers/producers.txt` | `magvault-producers/1` | `published::parse_producers` (gate) | no producer | `jobcard::producers_list_roundtrip_…` |
| `answers/<label>/<folder>.result` | `magvault-commit-result/1` | gate `status` (answers the line alone) | `error: unknown format …` | `gate::commit_result_read_…` |
| `<id>.result` | `magvault-outcome/1` (`status: ok`, `refused` or `failed`, PLAN D45; any other word is not done) | `request::parse_outcome` | a refusal naming the format | `request::outcome_roundtrip`, `request::a_failure_is_its_own_status_and_an_unknown_word_is_not_done` |
| `role.cache` | `magvault-role/1` | `caches::parse_role` | role unknown | `caches::client_caches_roundtrip_…` |
| `*.cam` | `magvault-camera/1` | `profiles::parse_camera` | invalid profile | `profiles::shipped_profiles_read_…` |
| `*.enc` | `magvault-encoder/1` | `profiles::parse_encoder` | invalid profile | same |
| `dumps.txt` | `magvault-dumps/1` | `staging::parse_dumps` | empty ledger; never written over | `staging::dumps_ledger_roundtrip_…` |
| `temp-projects.txt` | `magvault-temp-projects/1` (above the `#` header) | `temps::parse` | no temps shown; a change is refused | `temps::file_roundtrip`, `temps::a_temps_file_from_a_newer_build_…` |
| `<staging>/.magvault/synced` | `magvault-synced/1` | `staging::synced` | no mag counts as synced; a change is refused | `staging::synced_list_and_pending` |
| `issues.pending` | `magvault-issues/1` | `issues::queued` (the gate gets the lines only) | sent whole; the gate drops what it cannot read | `issues::the_gate_gets_the_queued_lines_…` |
| `.req` (requests) | `seq: <n>` after the version line (D2) | `Request::parse` (`Request::seq`) | a non-number is refused | `request::request_seq_line_is_read_when_present` |

The client's state files that are read and written back whole (`temp-projects.txt`, `dumps.txt`, `synced`) are changed only through `textfile::rewrite`. It holds an exclusive lock on an empty `.<name>.lock` beside the file, so the TUI and a command never write over each other's change. It never writes over a file it cannot read, or one in another version (a newer build's); the change is refused, or skipped for the best-effort ledger (maintainability audit 2026-12-19, B2).

`synced` and `issues.pending` never leave the client, so their reader and writer changed
together in step 2.

**Logging requests.** `log-clip` carries `clip:` and every logging field, empty ones too:
`description`, `technical_note`, `rating` (1–5 or empty), `slow_motion` (`yes` / `no`),
`shot_type` (`wide`, `medium`, `close`, `aerial` or empty), and one line per `tag`,
`camera_operator` and `director_producer`. `log-card`, `log-complete`, `log-reopen` and
`log-revert` carry `mag:`. The version line stays `magvault-request/1`: an older serve
refuses the new actions as unknown.

**Library requests** (admin only, PLAN.md D35). `export-create` carries `export:` (the new
export's UUID), `name:` (its folder in the bins) and `project:`; `export-add` carries
`export:` and `mag:` (a whole mag; serve queues its copy, a cold mag's pull first).
`export-start` and `export-add`'s `clip:` went with the clip lists (schema 11). The
Library's sorting (admin only, D7): `mag-move` carries `mag:`, `project:` (the project it
leaves) and `target:` (the one it joins); `mag-copy` `mag:` and `target:`; `mag-remove`
`mag:` and `project:`. serve rewrites the mag card's `# projects` after each.

**Key requests.** `key-add` and `key-revoke` (admin only, from the Key module) carry the
client label in `name:`; `key-add` also carries `public_key: <type> <base64> [comment]`,
never a private key. serve writes `<config>/client-keys.txt`: the version line
`format: magvault-client-keys/1`, then `<label> <type> <base64>` per key (the comment is not
kept), mode 0640. sshd reads it through `magvault authorized-keys <user>`, which prints one
`restrict,command="… gate … --client <label>" <type> <base64> magvault:<label>` line per key
for `magvaultclient` and nothing for any other user. A private key the Key module generates
is written only where the admin chooses (`magvault-client.key` by default, a new file, 0600).

**Reader keys** (PLAN.md D36; `docs/sop/reader-keys.md`). `reader-key-add` carries `name:`,
`public_key:`, `folders:` (words with commas: `catalogue`, `catalogue-people`, `mags`,
`proxies`, `exports`, `events`), for a limit `kbps:` (KiB per second), and `pulls: yes` when it
may ask for cold mags; `reader-key-set` the same without the key (what is left out is taken away); `key-revoke` takes a reader key too. Admin only.
serve writes `<config>/reader-keys.txt`: `format: magvault-reader-keys/1`, then
`<label> <type> <base64> folders=<a>,<b> [kbps=<n>] [pulls=yes]` per key, mode 0640. A word or an option
a build does not know gives nothing. No label and no key is in both keys files.
`magvault authorized-keys magvaultreader` prints
`restrict,command="… gate --reader <label> --mailbox <dir> --read <folder>=<path>,… [--kbps <n>] [--pulls yes]" <type> <base64> magvault:<label>`
per key. Through that line a program may run `rsync` from `<folder>/…`, and `folders`, which
answers `format: magvault-reader-folders/1`, a `folder: <word>` line for each (`closed: <word>` for one
the account cannot enter yet), `kbps: <n>`
when there is a limit, and `pulls: yes` when the key may ask for cold mags. `pull <mag folder> [reason]`
asks for one (`mag-pull` below): `ok <what happens next>`, or the reason on stderr. Exit status: rsync's own; 1 failed or busy; 3 refused.

**Zmag requests.** `zmag-copy` (admin only, from the Zmag manager) carries the mag in
`mag:` and the zmag in `name:` (`zmag-NN`); `zmag-auto` carries `on` or `off` in `name:`
and sets `zmag_auto_backup:` in magvault.conf. serve answers the copy as queued (the copy
itself runs in serve's zmag worker and is logged when it starts and ends). `mag-evict`,
`mag-unevict` and `mag-purge` carry the mag in `mag:` (evict to cold, back online while
still on disk, clear its working copy from the server); `zmag-forget` carries the zmag in
`name:` (its copies stop counting); `drive-failing` carries a drive's serial in `name:`
(letters, digits, `-`, `_`, `.`; at most 40) and what the root helper said in `notes:` (one
line, at most 300 bytes): serve remembers the drive as SMART failing (`failing_drives`,
schema 4). `pull-cancel` carries a waiting cold pull in `pull:` (its id).

`mag-pull` asks for a cold mag (PLAN.md D36): the mag's folder name or id in `mag:`, and if
the program wants a `reason:` (at most 200 bytes). The answer names the zmag to dock. It is
refused for a mag that is online or not known, one no zmag holds whole, one the server has no
room for, and when 20 of the asker's requests wait. Asking again for the same mag is answered
ok and changes nothing. A request that waited 7 days expires.

**Profile requests** (PLAN.md D51). `profile-save` and `profile-delete` (admin only, from
the Profile Editor and `magvault profiles`) carry `kind:` (`camera` or `encoder`) and
`profile:` (the id, which is the file name). A save adds `new: yes` for a profile that is
made (never written over one that is there), `from:` the profile a new one copies, and one
`value: <key> <value>` line per field of the type (the value the rest of the line). serve
starts from the file on disk (a new one: from the copied profile, or the template), sets
the fields, checks it as every reader does, writes only the changed lines and answers with
the `profiles` log line.

**Settings requests.** `settings-save` (admin only, from the server's Settings screen)
carries one `setting: <key> <value>` line per changed `path.conf` root (at least one; the
key is one of the eight roots, the value the rest of the line, spaces included). serve
checks every value again, creates what is missing, rewrites only those lines of
`path.conf` and answers `path.conf saved (<key>: <old> → <new>; …); restart serve to use
the new roots`. The client's Settings write the client's own `path.conf` directly
(`proxy_cache`, `server_host`, `server_user`), the same way: only the changed lines.

**The health file (PLAN.md D34).** An outside format, `app-health/1`, owned by Vitalstatistix (`docs/app-health.md` in `odofad/Vitalstatistix`, locked at `7e05177`). serve rewrites it every 60 s, atomically, even when nothing changed: its age is how a reader knows serve is alive. The lines, in order:

```text
format: app-health/1
at: 2026-12-18T20:00:00Z
state: problem                     (or ok, with no problem lines)
problem: zmag-02 pool DEGRADED     (at most 5, most serious first; plain ASCII, at most 120 characters)
```

Problems, most serious first:
- `database not read: <why>` (serve cannot read its database: never "ok");
- `root <key> missing`;
- `integrity problem in mag <folder>` (from reconcile's `problem` events; kept 7 days, forgotten when serve restarts);
- `<mags|proxies|db|config> dataset shared over <Samba|NFS>` (D38: ZFS roots only);
- `<zmag> pool <state>` (a zmag pool not ONLINE);
- `drive <serial> failing`;
- `copy of <mag> on <zmag> suspect`;
- `copy of <mag> to <zmag> failed` and `encode of <mag> failed`: the last 7 days, until tried again;
- `catalogue not updating`: the catalogue for other programs could not be built for 10 minutes (D36).
- `inbox of <account> closed to serve`: a program changed the mode of its folder in the inbox; `magvault readers setup` mends it (D36).

A reader treats a file missing or older than 5 minutes as `serve not running`. The gate's `health` answers that case in the same format, so a reader on another machine needs one parser. With the unit below, systemd removes `/run/magvault` when serve stops, so the file is gone at once and readers say `serve not running` from the first second; the 5 minutes are for a serve that hangs while its file stays.

Setup on the server, until Phase 9's package ships it:
- serve's unit makes the folder (`sudo systemctl edit magvault-serve`):

  ```ini
  [Service]
  RuntimeDirectory=magvault
  RuntimeDirectoryMode=0755
  RestartPreventExitStatus=78
  ```

  Exit status 78 is serve with no database (`magvault init` makes it): systemd then leaves it
  stopped instead of restarting it every few seconds.

  Without it serve logs one WARN, `health file not written: /run/magvault is missing …`, and readers say `serve not running`.
- For Vitalstatistix, `/etc/stix/apps.d/magvault` (root, mode 644):

  ```text
  health=/run/magvault/health
  max_age_minutes=5
  ```

**The catalogue (`magvault-catalogue/1`, PLAN.md D36).** A SQLite file for programs outside
Magvault, made by `src/catalogue/` and replaced whole. `docs/app-access.md` §5 says how to open
and follow it, and what each table holds; `src/catalogue/tables.sql` is the schema.

- `readers/catalogue-1.sqlite` is the general one. `library/catalogue-1.sqlite` also has the table
  `people` and each mag's `camera_operator` (a person's id; empty in the general one).
- `meta`: `format`, `generation` (one higher with each file), `built_at`, `magvault_version`, and
  `content`, the SHA-256 by which serve knows that nothing changed. A reader needs only the first
  three.
- A value that is not known is empty text, or NULL for a number.
- Within `/1` tables, columns, rows of `meta` and words may be added. Nothing is removed or renamed,
  and nothing changes its meaning.

**`share.txt` (`magvault-share/1`).** `key: value` lines: `catalogue` (the one beside it), `mags`,
`proxies`, `bins`, `events`, `inbox` and `answers` (a program that may ask for cold mags has
`<account>/` in each), `health`. Absolute paths. A reader ignores keys it does not know.

**Event files (PLAN.md D29).** One file per event, for scripts outside Magvault. The name is
`<UTC time YYYYMMDDTHHMMSSZ>-<seq, 8 digits>-<event>.txt`, so names sort in order; `seq`
only grows (a script keeps the last one it handled). Every line is `key: value`, the value
on one line with control characters escaped. The first four lines are always `format:
magvault-event/1`, `seq:`, `event:` and `at:`; a reader ignores keys it does not know
(fields may be added within version 1). Fields by event:

| Event | Fields |
|---|---|
| `mag-committed` | `mag`, `mag_id`, `mag_path`, `project`, `project_id`, `project_kind`, `camera`, `clips`, `files`, `bytes`, `by` |
| `proxies-done` | `mag`, `mag_id`, `mag_path`, `job`, `job_kind` (320p or custom), `profile`, `proxies_path`, `clips`, `seconds`, `decoded_on_cpu`, `on_cpu_profile` |
| `mag-logged` | `mag`, `mag_id`, `mag_path`, `by` |
| `zmag-copy-done` | `mag`, `mag_id`, `zmag`, `zmag_path`, `copies` |
| `mag-pulled` | `mag`, `mag_id`, `mag_path`, `zmag` (empty: it was on the server still), `asked_by` (everyone who waited for it: `program <account>`, `reader key <label>`, `export <name>`) |
| `export-started` | `export`, `export_id`, `export_path`, `mag` (its folder), `clips` (that mag's), `cold_pulls` (`1` for a cold mag), `by`; one per mag added the first time (a mag added again is checked: no event, D35) |
| `export-done` | `export`, `export_id`, `export_path`, `mags` (how many); when the last mag on the export is copied and checked (again after mags were added or copied again; a mag only checked, nothing copied, writes none unless it shows the export; D35) |
| `problem` | `kind` (`encode-failed`, `copy-failed`, `integrity`, `drive-failing`, `path-down`), `what`, and where it applies `mag`, `zmag`, `drive`, `serial` |

**Request order (D2).** Every request writer takes the next number of its spool
(`projects::next_request_seq`: `<spool>/seq`, changed under a file lock, kept across restarts) and
writes it as `seq:`. The spools are the Project manager's (`inbox/producer/`, one counter for
every producer account; `inbox/admin/`) and each client key's `inbox/<label>/`. serve applies a spool's
requests by `seq:`, lowest first; requests without one (written before D2, or unreadable)
come after, in the spool's old order: oldest first for the Project manager, by file name
for Job cards. The old order also breaks ties.

## Summary

- **With a version line, 35:** `path.conf` (server, client), `magvault.conf`, magcard,
  request (`.req`), field backup file (before Wave 6), and the 19 Wave 6 added: camera and
  encoder profiles, the four serve exports and `producers.txt`, commit results, Job card
  and producer results, temp projects, the four client caches and `role.cache`,
  `dumps.txt`, `synced`, `issues.pending`, the spools' `seq` counters and the export card;
  the four Library gate answers; and since then `client-keys.txt` (Key module) and the
  on-zmag manifest `magvault-zmag.txt`, the event files (`magvault-event/1`), and the third-party list (`magvault-third-party/1`). ASC MHL carries the standard's own version.
- **Exempt (ephemeral):** heartbeats, `.ready` markers, lock files, `.files` lists, the
  client log queue. The daily log is a line format whose wording is the contract, so it gets
  no version line.
- **Round trip:** every format with a version line has a test that reads it with and
  without the line (table above). `.cam` and `.enc` have no writer but the shipped files,
  which the test reads.
