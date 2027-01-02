# Magvault file formats

Every format Magvault writes has a version line, a test that reads back what was written, and
control characters escaped. This is the list. A program that reads or writes one of these files
goes by the version line: a file with a version it does not know is not read as data.

## Inventory

`inbox/`, `answers/`, `events/`, `readers/` and `library/` are in the event folder (`event_folder:` in path.conf).
An install without one has them under the incoming root as `.producer/`, `.admin/`,
`.clients/<label>/jobcard/` (answered `jobcard-<id>.result`), `.producer-results/` and `.results/`.

**Columns:**
- **Crosses machines:** written on one machine and read on another (server ↔ client, or
  a field drive moved between machines). These need the two-step rollout.
- **Version line:** the first line names the format and its version (every reader also
  accepts a file without it, as older versions wrote it). *exempt* means an ephemeral
  marker.
- **Round trip:** a unit test that writes and reads the format back.

### Server

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init` | `config` | no | `format: magvault-path/1` | partial (`textfile::config_parsing`) | yes |
| `<config>/magvault.conf` | `init`, admin | `config` (`Settings`, checked whole at load and by `read_settings`) | no | `format: magvault/1` | partial (`textfile::config_parsing`); checks `config::settings::a_bad_server_value_names_the_file_line_and_key` | yes |
| `<config>/cameras/*.cam` | shipped, admin | `profiles` | copied to clients by hand | `format: magvault-camera/1` (shipped files) | `profiles::shipped_profiles_read_…` | yes |
| `<config>/encoders/*.enc` | shipped, admin | `profiles`, `encoder` | no | `format: magvault-encoder/1` (shipped files) | `profiles::shipped_profiles_read_…` | yes |
| `<mag>/magcard.txt` | `ingest`, `reconcile`, `pullback` | `magcard`, `reconcile`, `sync`, `serve` | yes (client → server, field drives) | `format: magvault-magcard/3` (`# projects`: `project_uuid \| project_name \| mag_number \| display_name`; `# logging` and `# notes`: below; from schema 10 the header has `location:`, `kind:`, `camera_operator:` (a person's id) and `primary_project:`, empty or missing on older cards); `/2` and `/1` still read, without their logging lines (`/1`: one project from `project_uuid:` / `project_name:`, no number); a newer version is never rewritten (D3 guard) | `magcard::roundtrip`, `reconcile::a_newer_card_is_said_and_never_replaced_or_rewritten` | yes |
| `<mag>/.magvault/magcard.<date>-<time>.backup` | `reconcile`, `pullback` | people | no | (copy of a magcard) | — | yes |
| `<mag>/.magvault/magcard.lock` | `reconcile` | — | no | exempt (empty lock file) | — | yes |
| `<bins>/<export>/exportcard.txt` (in `<bins>/.exporting-<export>/` until every mag on it is copied) | `serve` (Library requests, the export worker) | `library`, the server TUI, people | no | `format: magvault-exportcard/2`: the header (`name`, `project_uuid`, `project_name`, `created`, `created_by`, `updated`, `notes`), then `# mags` and one `mag folder \| copy state` line each (`queued`, `pulling`, `checking` (there already, being checked; schema 12), `copying`, `done`, `failed`; D35). `/1` listed clips and is not read (its exports went with schema 11). A newer version is never written over (D3 guard) | `card::the_card_reads_back_…`, `card::a_write_keeps_the_card_before_as_the_one_backup` | no |
| `<bins>/<export>/exportcard.txt.backup` | `serve` | people | no | (copy of the export card before the last change) | `card::a_write_keeps_…` | no |
| `<bins>/<export>/<mag folder>/` | `serve` (the export worker) | people (over Samba) | no | the mag as ingested, every file (its `magcard.txt` and ASC MHL too, not `.magvault/`), checked against the stored SHA-256: built inside the hidden export (`<bins>/.exporting-<export>/`, renamed into place when every mag checks out), or for an export already shown in `.exporting-<mag folder>/` and renamed into place; files 0640, folders 0770 | `export::a_new_export_is_built_…`, `export::a_mag_added_later_…` | no |
| `<mag>/ascmhl/*.mhl`, `ascmhl_chain.xml` | `mhl` | ASC MHL tools | yes | ASC MHL v2.0 (XML namespace; not ours) | `mhl::names_and_xml` (writer only) | yes |
| `<incoming>/.<folder>.files` | `ingest` | rsync `--files-from` | no | exempt (transient, rsync's format) | — | no |
| `<incoming>/.<folder>.lock` | `ingest` | `ingest` | no | exempt (lock file) | — | no |
| `<db>/backups/magvault-<date>-<time>-<day\|schemaN>.sqlite` | `serve` (every day, 14 kept; before a schema upgrade, 5 kept) | `magvault database restore` | no | the database's own schema version | `db::backups::a_copy_is_made_every_day_…` | no |
| `<zmag>/magvault-db/magvault-<date>-<time>-day.sqlite` | `serve` (the zmag worker; 3 kept) | `magvault database restore` | **yes** (the drives) | the same | `zmag::dbcopy::a_zmag_gets_the_newest_copy_…` | no |
| `<db>/magvault-<date>-<time>-before-restore.sqlite` | `magvault database restore` (the database it replaced, with its journal) | people | no | the same | `restore::with_no_copy_…` | no |
| `<db>/exports.lock` | `serve` (the export worker, Library requests) | `serve` | no | exempt (empty lock file, held while an export card is written or an export folder renamed) | — | no |
| `readers/catalogue-1.sqlite`, `library/catalogue-1.sqlite` | `serve` (its catalogue thread) | programs outside Magvault | **yes** | `meta.format`: `magvault-catalogue/1` | `catalogue::build::version_1_keeps_every_table_and_column_…` | no |
| `readers/share.txt`, `library/share.txt`, `/run/magvault/share.txt` | `serve`, at start | programs outside Magvault | **yes** | `format: magvault-share/1` | `catalogue::share::share_txt_names_…` | no |
| `answers/projects.txt` | `serve` | gate → client (`projects.cache`) | **yes** | `format: magvault-projects/1` | `serve::exports_read_back_…` | yes |
| `answers/requirements.txt` | `serve` | gate → client (`requirements.cache`) | **yes** | `format: magvault-requirements/1` | `serve::exports_read_back_…` | yes |
| `answers/cameras.txt` | `serve` | gate → client (`cameras.cache`) | **yes** | `format: magvault-cameras/2` | `serve::exports_read_back_…` | yes |
| `answers/assignments.txt` | `serve` | gate → client (`assignments.cache`) | **yes** | `format: magvault-assignments/2` | `serve::exports_read_back_…` | yes |
| `<config>/locations.txt` | `serve` (`location-add`, `location-retire`, `location-confirm`, `location-merge` from admins and producers; a place from the field with its mag's commit) | `lists`, `magvault locations` | no | `format: magvault-locations/2` | `lists::the_list_is_added_to_retired_from_and_published` | no |
| `answers/locations.txt` | `serve` | gate → client (`locations.cache`) | **yes** | `format: magvault-locations/2` | `lists::the_list_is_added_to_retired_from_and_published` | no |
| `<config>/people.txt` | `serve` (`person-add`, `person-rename` from admins and producers) | `lists::people`, `magvault people` | no | `format: magvault-people/1` | `people::people_are_added_once_renamed_by_id_and_published` | no |
| `answers/people.txt` | `serve` | gate → client (`people.cache`) | **yes** | `format: magvault-people/1` | `people::people_are_added_once_renamed_by_id_and_published` | no |
| `answers/producers.txt` | `serve` | gate | no (server only) | `format: magvault-producers/1` | `jobcard::producers_list_roundtrip_…`, `published::every_list_reads_back_what_it_wrote` | yes |
| `answers/<label>/<folder>.result` | `serve` | gate → client | **yes** | `format: magvault-commit-result/1`, then the answer line | `gate::commit_result_read_…` | yes |
| `answers/<label>/<id>.result` | `serve` | gate → client | **yes** | `format: magvault-outcome/1` | `projects::outcome_roundtrip` | yes |
| `answers/serve.alive`, `answers/producer/serve.alive` | `serve` (every 2 s) | gate, `projects` | via the gate | exempt (ephemeral heartbeat) | `gate::serve_state_from_heartbeat` (reader) | yes |
| `inbox/producer/<id>.req` | `projects` CLI / server TUI (any account but serve's) | `serve` | no (same machine, other account) | `format: magvault-request/1`, or `/2` for Logging's own actions | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `inbox/admin/<id>.req` | server TUI / CLI as the account serve runs as (the admin) | `serve` | no (same account; the folder is 0700) | `format: magvault-request/1`, or `/2` for Logging's own actions; the only place admin-only actions (encoder, settings, keys, zmag) are taken from | `project_manager::admin_only_requests_come_only_from_the_admins_spool…` | no (applied and removed) |
| `answers/producer/<id>.result`, `answers/admin/<id>.result` | `serve` | CLI / server TUI | no | `format: magvault-outcome/1` | `projects::outcome_roundtrip` | yes |
| `inbox/<label>/<id>.req` | gate (for the client) | `serve` | yes (client → gate) | `format: magvault-request/1` | `projects::request_roundtrip_and_validation` | no (applied and removed) |
| `inbox/<account>/<id>.req` | a program on the server that may ask for cold mags | `serve` | **yes** | `format: magvault-request/1`, `action: mag-pull` only; answered in `answers/<account>/<id>.result`, which stays 7 days | `askers::a_programs_folder_is_its_own_…` | no (applied and removed) |
| `inbox/.reader-keys/<label>/<id>.req` | gate (for a reader key: `pull`) | `serve` | yes (gate → serve) | the same; answered beside it, `<id>.result` | `askers::a_reader_key_asks_…` | no (applied and removed) |
| `claims/<mag folder>.claim` (`claims/expired/` once it has run out, 30 days) | the gate (`log-claim`), `serve` (a Logging request) | the gate, `serve`, programs outside Magvault | **yes** | `format: magvault-claim/1`: `mag:`, `holder:` (`key:<label>` or `uid:<n>`), `name:`, `since:`, `until:`, and `released: yes` when it was let go; another version holds the mag for nobody | `claims::the_first_logger_wins_and_a_lease_that_ran_out_is_taken_o` | no |
| `inbox/<sender>/seq` | the request writer (`projects::next_request_seq`) | the request writer | no | `format: magvault-seq/1`, then the last number given out | `request::a_spools_sequence_numbers_grow_…` | yes |
| `.clients/<label>/.<folder>.ready` | gate | `serve` | yes | exempt (empty marker) | — | no |
| `.clients/<label>/.client-log` | gate (client lines) | `serve` (drained every 2 s) | yes | exempt (transient queue: `<epoch> <LEVEL> <message>` per line) | `serve::client_lines_rate_limited_and_debug_filtered`, `gate::client_lines_…` | no |
| `<config>/client-keys.txt` | `serve` (requests of the Access screen and `magvault keys`) | `keys`, `magvault authorized-keys` (sshd) | no (sshd reads it on the server) | `format: magvault-client-keys/1`, then `<label> <type> <base64>` per key, and the account of the person whose computer it is (a key of before has none); mode 0640 | `keys::keys_are_added_once_and_revoked_…` | no |
| `<config>/users.txt` | `serve` (`access::keep`) | `access::read`; the root helper, when a pool came from another server | travels with the pool | `format: magvault-users/1`, then a line per account: `account`, `number`, `person` or `shared`, `producer,admin` or `-`, `active` or `gone`, `since`, `name`, with a bar between two; one wrong line refuses the file. Never a password or a key | `access_rules::the_file_reads_back_and_one_wrong_line_refuses_it_whole` | no |
| `<config>/server.txt` | `serve` (`setup/record.rs`: at its start, every hour, when it stops) | the root helper and the setup, when the pool is in another computer (D69) | travels with the pool | `format: magvault-server/1`: the computer, when serve last ran, the version, the counts, and the numbers of Magvault's accounts and groups | tests in `shared/server_record.rs` | yes |
| `/etc/magvault/door-shut` | the root helper (`sshd.rs`); gone when sshd lets Magvault's accounts in | `access::door_shut` (the setup, the dashboard) | no | exempt (one line for people: what is in the way) | `sshd::a_server_that_limits_who_may_log_in_…` | yes |
| `/run/magvault/join/key` | the administrator's screen that made a code (`join::door`); gone once somebody has knocked | sshd, as `magvault-join` | no | sshd's: one `authorized_keys` line, with `expiry-time` | `door::a_code_lets_one_computer_in_…` | no |
| `inbox/.join/<id>.knock`, `answers/.join/<id>.answer` | the join gate; the administrator's screen | the other one | **yes** (gate → the new computer) | `format: magvault-join/1` (below); there while the computer is connected | `letter::the_letters_read_back_…` | no |
| `<client config>/server-known-hosts` (`server_known` in `path.conf`) | the client, when it was let in (`join::keep`) | ssh | no | OpenSSH's `known_hosts`: the server's own key | `keep::a_computer_that_was_let_in_…` | no |
| `/run/magvault/health` (`MAGVAULT_HEALTH_FILE`) | `serve` (`health`), every 60 s | `magvault status --check`, the gate's `health`, the dashboard, Vitalstatistix | yes (the gate's `health`; stix's collector) | `format: app-health/1` (Vitalstatistix's, not a `magvault-*` format); mode 0644 | `health::the_file_lists_at_most_five_problems_…` | through `status --check` and the gate (the file itself changes with time) |
| `<zmag>/magvault-zmag.txt` | `serve` (zmag worker: when it is missing, after each copy) | people | travels with the zmag | `format: magvault-zmag/1`, then `id:`, `role:`, `created:`, `# mags`, `mag: <uuid>` lines | `zmag::copy::a_queued_copy_runs_…` | no |
| `<incoming>/.zmag-copy-<job>.list` | serve (zmag copy) | rsync `--files-from` | no | exempt (transient, rsync's format) | — | no |
| `<mags>/.clearing-<folder>/` | serve (`mag-purge`: the cleared mag's folder, renamed whole) | the root helper (`zmag-clear` deletes it) | no | exempt (a mag folder awaiting deletion) | `zmag::apply::evict_needs_two_copies_…` | no |
| `<incoming>/.pull-<folder>/`, `.pull-<folder>.list` | serve (cold pull: the copy before its check and rename into `mags/`) | serve | no | exempt (transient: a mag folder, rsync's list) | — | no |
| `<event folder>/imports/<source>--<mag folder>.txt` | an outside tool in the folder's group | `serve` (every pass; removed when applied, else after 30 days) | no | `format: magvault-import/1` (below); a refused file ends in `.refused` | `imports::a_checked_file_is_held_while_it_is_there`, `imports::a_wrong_file_is_put_aside_…` | no |
| `<events>/<time>-<seq>-<event>.txt` | `serve` (from `event_outbox`, every 2 s; deleted after 30 days) | outside scripts, never Magvault | no | `format: magvault-event/1`, then `seq:`, `event:`, `at:` and the event's fields (below); mode 0640 | `events::an_event_file_reads_back_…` | no |
| `share/species/painteddog-species-southern-africa.txt` (source tree; built into the program) | the Painted Dog species list's own repository; its `release/` folder is copied in | `lists::species` | no | `format: painteddog-species/1`; then `key: value` lines (`build`, `credit`, `not-picked: <id>`, once for each animal that is no longer picked; a key it does not know is skipped); then `<id> \| <name> \| <scientific name> \| <other names> \| <other ids>`, the last two separated by `; ` | `species::the_shipped_list_reads_and_every_id_and_name_is_there_once` | no |
| `share/third-party.txt` (source tree; built into the program) | `tests/third-party.sh --update`, from Cargo.lock | `about` (`magvault about`, the TUI About page); `tests/run.sh` checks it is current | no | `format: magvault-third-party/1`; then `<crate> <version> <licence>`, one a line, `#` comments | `about::tests::the_page_names_…` | through `magvault about` |
| `logs/<date>.log` | `log` | people, the e2e | no | none: a line format (`<time>  <LEVEL>  <module>  <message>`); log wording is a contract (§9) | — | yes (wording) |

### Client

| File | Written by | Read by | Crosses machines | Version line | Round trip | Recorded |
|---|---|---|---|---|---|---|
| `<config>/path.conf` | `init --mode client` | `config` | no | `format: magvault-client-path/1` | partial | yes |
| `<config>/magvault.conf` | `init --mode client` | `config` (`ClientSettings`, checked whole at load) | no | `format: magvault/1` | partial; checks `config::settings::a_bad_client_value_names_its_line` | yes |
| `<config>/temp-projects.txt` | `temps` | `temps` | no | `format: magvault-temp-projects/1`, above the `#` header | `temps::file_roundtrip` | yes |
| `<config>/projects.cache` | `client` (from the gate) | `client` | copy of a server export | `format: magvault-projects/1` | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/requirements.cache` | `client` | `client` | copy of a server export | `format: magvault-requirements/1` | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/cameras.cache` | `client` | `client` | copy of a server export | `format: magvault-cameras/2` (`/1` from an older server) | `published::every_list_reads_back_what_it_wrote` | yes |
| `<config>/assignments.cache` | `client` | `pullback` | copy of a server export | `format: magvault-assignments/2` (`/1` from an older server) | `published::every_list_reads_back_what_it_wrote`, `pullback::the_cache_keeps_the_answer_…` | yes |
| `<config>/locations.cache` | `client` (on sync and `magvault locations`; a new place typed at ingest stays in it until the server knows it) | `client`; its time is the last sync | copy of a server export | `format: magvault-locations/2` | `caches::locations_offline_are_the_copy_kept_and_a_bad_copy_is_said` | no |
| `<config>/people.cache` | `client` (on sync and `magvault people`) | `client`; its time is the last sync | copy of a server export | `format: magvault-people/1` | `caches::locations_offline_are_the_copy_kept_and_a_bad_copy_is_said` | no |
| `<config>/outbox/<number>.change` | `client::outbox` (Logging) | `client::outbox` | no (the request in it is sent) | `format: magvault-outbox/1`: `seq:`, `mag:`, `folder:`, `state:` (`waiting`, `applied <epoch>` or `refused <reason>`), an empty line, then the request file as it is sent | `outbox::changes_are_kept_in_order_…` | no |
| `<config>/outbox/logger.txt` | `client::outbox`, when the server has said it | the client's Logging screen | no | `format: magvault-logger/1`, then `label:`: this client's name as a logger | `outbox::changes_are_kept_in_order_…` | no |
| `<config>/recent-animals.txt` (a client); `~/.config/magvault/recent-animals.txt` (each account on the server) | the Logging screen | the Logging screen | no | `format: magvault-recent-animals/1`, then up to 8 ids of the species list, the last one picked first | `recent::the_last_ones_picked_are_kept_…` | no |
| `<config>/logging-closed.txt` (a client); `~/.config/magvault/logging-closed.txt` (each account on the server) | the Logging screen, when the window is closed while a description is typed | the Logging screen, once | no | `format: magvault-logging-closed/1`, then the mag's id, then `<clip id> | <the description before>` for each clip | `closed::what_was_there_before_…` | no |
| `<config>/lately.txt` | `client::lately`, as mags are dumped and sent | the client's dashboard | no | `format: magvault-lately/1`, then `<time> \| <what> \| <mag folder or card> \| <detail>`, the last 30 | `lately::the_last_things_are_kept_…` | no |
| `<config>/sent.txt` | `client::field_sets`, when a mag was sent from a set this login cannot write | `client::field_sets` | no | `format: magvault-sent/1`, then `<set id> \| <mag folder> \| <time>` | `field_sets::a_mag_sent_from_another_login_…` | no |
| `<config>/role.cache` | `client` | `client`, TUI | copy of a gate answer | `format: magvault-role/1`, then `operator`, `producer` or `admin` | `caches::the_role_cache_reads_with_and_without_a_version_line` | yes |
| `<config>/dumps.txt` | `staging` | `staging`, `cards` | no | `format: magvault-dumps/1` | `staging::dumps_ledger_roundtrip_…` | yes |
| `<logs>/issues.pending` | `client` | `client` (sent through the gate) | yes (sent) | `format: magvault-issues/1`, then `<LEVEL> [<time>] <message>` per line (the gate gets the lines only) | `issues::the_gate_gets_the_queued_lines_…` | no |
| `<staging>/.magvault/synced` | `staging` | `staging` | no | `format: magvault-synced/1` | `staging::synced_list_and_pending` | yes |
| `<staging>/.magvault/sync.lock` | `client::sync::turn` (empty; locked while mags are sent) | `client::sync::turn` | no | none | `client::sync::one_program_sends_at_a_time` | yes |
| `<drive>/magvault-backup.txt` | `fieldset`, root helper | `fieldset`, root helper | yes (drives move) | `format: magvault-backup/1` | `fieldset::backup_file_roundtrip_and_validation` | yes |
| magcard / MHL in staging and on drives | as on the server | | yes | as on the server | | yes |

### Gate answers

Not files: what the gate prints to a client key (`magvault gate`, read by
`client::Transport`). They cross machines, so they carry a version line like the files.
Fields are separated by ` | `; the free-text field (a name, a path) is last.

The Logging verbs (`cliplog::gate`; the reader is beside the writer). The client refuses an answer of another version:

| Gate verb | Version line | Lines | Reader |
|---|---|---|---|
| `log-claim <mag folder>` | `magvault-log-claim/1` | `claimed \| name \| until` (the key's own label), or `held \| name \| until` | `parse_claim` |
| `log-send`, request files on stdin (one after the other, 200 at most) | `magvault-log-sent/1` | `queued <n>`: one that waits or was answered already is not queued again | — |
| `log-answers <request id>…` (200 at most) | `magvault-log-answers/1` | `id \| waiting`, `id \| unknown`, or `id \| ok, refused or failed \| epoch \| message` | `parse_answers` |

An export request through the gate (`export-create`, `export-add`, `export-check`) is refused: exports are
the server admin's. The refusal is queued for the server log.

## Version lines

Every reader below reads a file with or without its version line (older files have none), and
every writer puts the line first. A first line that names another format or version is not read
as data (the reader's own "unreadable" case, given per row).

| File | Version line | Reader | Another version | Round-trip test |
|---|---|---|---|---|
| `answers/projects.txt`, `projects.cache` | `magvault-projects/1` | `published::parse_projects` (client, and the gate's Job card name lookup) | empty list | `serve::exports_read_back_…`, `published::every_list_reads_back_what_it_wrote` |
| `answers/requirements.txt`, `requirements.cache` | `magvault-requirements/1` | `published::parse_requirements` | empty list | same two |
| `answers/cameras.txt`, `cameras.cache` | `magvault-cameras/2`: `id \| formats \| gammas \| gamuts \| short_name` (the profile's `short_name:`, or its id when it has none; a client names mags with it); `/1` (no short name) and a list with no version line are read as `/1`, the id standing in | `published::parse_cameras` | empty list | same two |
| `answers/assignments.txt`, `assignments.cache` | `magvault-assignments/2`: `mag_uuid \| project_uuid \| mag_number \| project_name \| kind`, a line for each project of each mag, in the order it joined them; `/1` (one line a mag, no number: `mag_uuid \| project_uuid \| project_name \| kind`) and a list with no version line are read as `/1` | `published::parse_assignments` | empty list | `serve::exports_read_back_…`, `published::every_list_reads_back_what_it_wrote` |
| `<config>/locations.txt`, `answers/locations.txt`, `locations.cache` | `magvault-locations/2`: `name \| state \| added_at \| added_by`, state `in use`, `retired`, `from the field` (typed on a client, offered, waiting for a producer) or `merged into <name>`; `/1` had the first two and is still read; the name in folder form (letters, digits, `-`; at most 24) | `lists::parse_locations` | refused: the line or format is named, never an empty list (a client would offer no location) | `lists::the_list_is_added_to_retired_from_and_published`, `lists::a_bad_list_is_said_not_skipped` |
| `<config>/people.txt`, `answers/people.txt`, `people.cache` | `magvault-people/1`: `id \| name \| added_at \| added_by`; the id a UUID, fixed for good (a camera operator and a clip's people point to it); the name one spelling (letters, digits, spaces and `-` `'` `.`; at most 48) | `people::parse_people` | refused: the line or format is named, never an empty list | `people::people_are_added_once_renamed_by_id_and_published`, `people::a_bad_people_list_is_said_not_skipped` |
| `answers/producers.txt` | `magvault-producers/1` | `published::parse_producers` (gate) | no producer | `jobcard::producers_list_roundtrip_…` |
| `answers/<label>/<folder>.result` | `magvault-commit-result/1` | gate `status` (answers the line alone) | `error: unknown format …` | `gate::commit_result_read_…` |
| `<id>.result` | `magvault-outcome/1` (`status: ok`, `refused` or `failed`; any other word is not done) | `request::parse_outcome` | a refusal naming the format | `request::outcome_roundtrip`, `request::a_failure_is_its_own_status_and_an_unknown_word_is_not_done` |
| `role.cache` | `magvault-role/1` | `caches::parse_role` | role unknown | `caches::client_caches_roundtrip_…` |
| `*.cam` | `magvault-camera/1` | `profiles::parse_camera` | invalid profile | `profiles::shipped_profiles_read_…` |
| `*.enc` | `magvault-encoder/1` | `profiles::parse_encoder` | invalid profile | same |
| `dumps.txt` | `magvault-dumps/1` | `staging::parse_dumps` | empty ledger; never written over | `staging::dumps_ledger_roundtrip_…` |
| `lately.txt` | `magvault-lately/1` | `lately::read` | nothing shown, a line in the log; never written over | `lately::a_newer_builds_file_…` |
| `sent.txt` | `magvault-sent/1` | `field_sets::parse` | no mag counts as sent from here (the server is asked); never written over | `field_sets::a_mag_sent_from_another_login_…` |
| `temp-projects.txt` | `magvault-temp-projects/1` (above the `#` header) | `temps::parse` | no temps shown; a change is refused | `temps::file_roundtrip`, `temps::a_temps_file_from_a_newer_build_…` |
| `<staging>/.magvault/synced` | `magvault-synced/1` | `staging::synced` | no mag counts as synced; a change is refused | `staging::synced_list_and_pending` |
| `issues.pending` | `magvault-issues/1` | `issues::queued` (the gate gets the lines only) | sent whole; the gate drops what it cannot read | `issues::the_gate_gets_the_queued_lines_…` |
| `.req` (requests) | `seq: <n>` after the version line | `Request::parse` (`Request::seq`) | a non-number is refused | `request::request_seq_line_is_read_when_present` |

The client's state files that are read and written back whole (`temp-projects.txt`, `dumps.txt`, `synced`) are changed only through `textfile::rewrite`. It holds an exclusive lock on an empty `.<name>.lock` beside the file, so the TUI and a command never write over each other's change. It never writes over a file it cannot read, or one in another version (a newer build's); the change is refused, or skipped for the best-effort ledger (maintainability audit 2026-12-19, B2).

`synced` and `issues.pending` never leave the client, so their reader and writer changed
together in step 2.

**The mag card's logging.** `# logging` has a line for each clip with anything logged:
`relative_path | name | type | size | movements | people | animals | location | rating | slow_motion | description`.
Lists are separated by `; `. A person or an animal is `Name (id)`. `slow_motion` is `yes` or
`no`, as it comes to. `# notes` has `at | by | relative_path | text`; an empty path is a note
on the mag.

**Logging requests.** `log-items`, `note-add`, `log-mag`, `log-release`, `proxy-fault` and `log-import` are `format: magvault-request/2`;
every other action stays `/1`, and serve refuses an action in the other's version.
- `log-items`: `item:` (a clip's id, one or more, all of one mag) and only the fields that
  change: `type`, `size`, `movement`, `person`, `animal`, `location`, `description`, `rating`
  (1–5), `slow_motion` (`auto` / `yes` / `no`). `movement`, `person` and `animal` take a line
  per value and replace the whole list; an empty line clears a field. People and animals are ids.
- `note-add`: one `item:` or a `mag:`, and `text:`.
- `log-mag`: `mag:` and `operator:` (a person's id, empty for none).
- `log-card`, `log-complete`, `log-reopen`: `mag:`.
- `log-release` (`/2`): `mag:`; the sender lets the mag go.
- `proxy-fault` (`/2`): one `item:`, and `text:` (what the player said). The clip's proxy does not
  play, also after it was fetched again. serve writes a `problem` event; the logging stays as it is.
- `log-import` (`/2`, server only): `mag:`, `item:` (the clips it is for) and `import: <source> <sha256> <0.80>`:
  the file as it was shown, and the least confidence. Refused when the file is another one by now.
- `log-items` and `log-mag` are refused while another logger has the mag; on a free one they
  claim it for the sender, for `claim_hours` of `magvault.conf` (4 when it is not set).

**Library requests** (admin only). `export-create` carries `export:` (the new
export's UUID), `name:` (its folder in the bins) and `project:`; `export-add` carries
`export:` and `mag:` (a whole mag; serve queues its copy, a cold mag's pull first; several
`mag:` lines are several mags, all added or none).
`export-start` and `export-add`'s `clip:` went with the clip lists (schema 11). The
Library's sorting (admin only): `mag-move` carries `mag:`, `project:` (the project it
leaves) and `target:` (the one it joins); `mag-copy` `mag:` and `target:`; `mag-remove`
`mag:` and `project:`. serve rewrites the mag card's `# projects` after each. These three,
`export-add`, `zmag-copy` and `zmag-check` may carry several `mag:` lines (D7): all are applied, or none; any other
action with a second `mag:` is refused. `export-check` carries `export:`: serve reads every
copied file of the export and checks its hash (D38). `export-create` with the name of an
export whose folder was deleted brings that one back, under its own id.

**Key requests.** `key-add` and `key-revoke` (admin only, from the Access screen or `magvault keys`) carry the
client label in `name:`; `key-add` also carries `public_key: <type> <base64> [comment]`,
never a private key. serve writes `<config>/client-keys.txt`: the version line
`format: magvault-client-keys/1`, then `<label> <type> <base64>` per key (the comment is not
kept), mode 0640. sshd reads it through `magvault authorized-keys <user>`, which prints one
`restrict,command="… gate … --client <label>" <type> <base64> magvault:<label>` line per key
for `magvaultclient` and nothing for any other user. A private key made on the Access screen
is written only where the admin chooses (`magvault-client.key` by default, a new file, 0600).

**Access** (PLAN.md D72; admin only). `access-keep` carries `user:`, a line of `users.txt`: somebody
new, or what they may do changed. `computer-add` carries `name:` (the computer's label), `account:`
and `public_key:`; a computer of the same account that was let in before gets the new key in place
of the old. `access-end` carries `account:`: every key of theirs goes, and their line is marked
`gone`. The accounts themselves are the root helper's. For `mg_<name>`, `magvault authorized-keys`
prints the lines of that account's own computers, and none once it is gone.

**Joining** (`magvault-join/1`; the reasons: `docs/audits/phase10-design-review.md` §3). A new computer
logs in as `magvault-join` with the key that the code makes, and sends `computer:` (what it calls
itself) and `public_key:`. It gets `answer: wait` with `proof:`, then one of `answer: in` with
`account:` and `label:`, `answer: used` (another computer had the code first) or `answer: refused`.
An empty line ends each. The connection stays open until the last one; its end means the computer left.

**Reader keys** (`docs/sop/reader-keys.md`). `reader-key-add` carries `name:`,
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
`mag:` and the zmag in `name:` (`zmag-NN`). serve answers the copy as queued (the copy
itself runs in serve's zmag worker and is logged when it starts and ends). `mag-evict`,
`mag-unevict` and `mag-purge` carry the mag in `mag:` (evict to cold, back online while
still on disk, clear its working copy from the server); `zmag-forget` carries the zmag in
`name:` (its copies stop counting). `zmag-check` carries the zmag in `name:` and the mags in
`mag:` (none: every complete copy on it): serve reads each copy again, one mag at a time when
no copy or pull waits, and compares every file with its stored SHA-256; a wrong or unreadable
copy is marked suspect. `zmag-check-stop` carries the zmag in `name:`: the checks still to
come are dropped. `drive-failing` carries a drive's serial in `name:`
(letters, digits, `-`, `_`, `.`; at most 40) and what the root helper said in `notes:` (one
line, at most 300 bytes): serve remembers the drive as SMART failing (`failing_drives`,
schema 4). `pull-cancel` carries a waiting cold pull in `pull:` (its id). `mag-look` carries a
damaged mag in `mag:`: its files and every copy at hand are compared again. `mag-mend` carries
the mag in `mag:` and in `name:` the copy its good files are put back from, a zmag or one of
the snapshots the last look found good files in (D66).

`mag-pull` asks for a cold mag: the mag's folder name or id in `mag:`, and if
a program wants a `reason:` (at most 200 bytes). The answer names the zmag to dock. It is
refused for a mag that is online or not known, one no zmag holds whole, one the server has no
room for, and when 20 of a program's requests wait. Asking again for the same mag is answered
ok and changes nothing. A program's request that waited 7
days expires; a person's (the Library's `u`, D66) waits until the mag is back or it is cancelled.

**Profile requests**. `profile-save` and `profile-delete` (admin only, from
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
the new roots`. The client's Settings write the client's own files directly, the same way (only
the changed lines): `path.conf` (`proxy_cache`, `server_host`, `server_user`) and
`magvault.conf`, for the proxies played in Logging:
- `proxy_fetch`: `as-you-play` (the default: the selected clip's and the next three),
  `whole-mag` (all of a mag's once it is opened) or `mirror` (every one of `mirror_projects`).
- `proxy_cache_gb`: what the cache may hold (10^9 bytes); not there, Magvault goes by the room on the disk (PLAN.md D73).
- `mirror_projects`: project names, with commas.
- `logging_autoplay_seconds`: a clip plays by itself once it has been selected this long
  (0, the default: never).
- `magplay`: the player's program, when it is not `magplay` on `PATH` (in the file only).

**The proxy cache of a client** is `<proxy_cache>/db/<mag folder>/<clip path>.<ext>`, the same
tree as the server's `proxies/db`. An empty file `.magvault-cache` marks a mag's folder that
Magvault made; its time is when the mag was last opened. A folder without the mark is never
counted or deleted.

**The health file.** An outside format, `app-health/1`, owned by Vitalstatistix (`docs/app-health.md` in `odofad/Vitalstatistix`, locked at `7e05177`). serve rewrites it every 60 s, atomically, even when nothing changed: its age is how a reader knows serve is alive. The lines, in order:

```text
format: app-health/1
at: 2026-12-18T20:00:00Z
state: problem                     (or ok, with no problem lines)
problem: zmag-02 pool DEGRADED     (at most 5, most serious first; plain ASCII, at most 120 characters)
```

Problems, most serious first:
- `database not read: <why>` (serve cannot read its database: never "ok");
- `root <key> missing`;
- `integrity problem in mag <folder>` (from reconcile's `problem` events; until the mag is mended (D66) or a later `reconcile --verify-hashes` finds every file right, or the mag is no longer on the server);
- `<mags|proxies|db|config> dataset shared over <Samba|NFS>` (ZFS roots only);
- `<zmag> pool <state>` (a zmag pool not ONLINE);
- `drive <serial> failing`;
- `database not copied for 3 days`: serve copies it every day (a full disk, a folder it cannot write);
- `copy of <mag> on <zmag> suspect`;
- `copy of <mag> to <zmag> failed`: until it is tried again (auto-backup does so after a day), the mag leaves the server or the zmag is forgotten;
- `mags without two zmag copies`: at least one mag is still without two complete copies 7 days after its ingest;
- `encode of <mag> failed`: the last 7 days, until tried again;
- `catalogue not updating`: the catalogue for other programs could not be built for 10 minutes.
- `inbox of <account> closed to serve`: a program changed the mode of its folder in the inbox; `magvault readers setup` mends it.

A reader treats a file missing or older than 5 minutes as `serve not running`. The gate's `health` answers that case in the same format, so a reader on another machine needs one parser. With the unit below, systemd removes `/run/magvault` when serve stops, so the file is gone at once and readers say `serve not running` from the first second; the 5 minutes are for a serve that hangs while its file stays.

Setup on the server (there is no package yet that does it):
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

**The import file (`magvault-import/1`).** What an outside tool offers for one mag's logging. The
name is `<source>--<mag folder>.txt`. Write it under a name that starts with a dot, then rename it.

```
format: magvault-import/1
source: speciesnet
mag: <mag folder>
created: 2026-12-26T10:00:00Z
<path in the mag><TAB>animal<TAB><id or name><TAB>0.97
```

- The four header lines are in this order. `source` is 1 to 32 of `a-z`, `0-9` and `-`, without `--`;
  `source` and `mag` are the same as in the file's name.
- Each line after them is one value: a clip's path as in the catalogue, `animal`, an animal of the
  species list, and how sure the tool is (`0.00` to `1.00`, or `-`).
- At most 1 MiB, 1 KiB a line and 20 values for a clip. A plain file, no link.
- One wrong line refuses the whole file. An animal that is not on the species list is only passed over.
- A newer file with the same name takes the older one's place.

**The catalogue (`magvault-catalogue/1`).** A SQLite file for programs outside
Magvault, made by `src/catalogue/` and replaced whole. `docs/app-access.md` §5 says how to open
and follow it, and what each table holds; `src/catalogue/tables.sql` is the schema.

- `readers/catalogue-1.sqlite` is the general one. `library/catalogue-1.sqlite` also has the table
  `people` and each mag's `camera_operator` (a person's id; empty in the general one), who is in
  each clip (`clip_people`), who is logging a mag (`claims`), what outside tools offer (`imports`, `import_values`), the `notes` with who wrote them, and persons in the clips' names.
- `answers/catalogue-1.sqlite` is the fuller one again, for clients: the gate lets a client key copy
  that one file, and the client keeps it as `catalogue-1.sqlite` in its config folder.
- `meta`: `format`, `generation` (one higher with each file), `built_at`, `magvault_version`, and
  `content`, the SHA-256 by which serve knows that nothing changed. A reader needs only the first
  three.
- A value that is not known is empty text, or NULL for a number.
- A photo is a row of `clips` too (`kind` photo), with its own columns; its preview is a row of `proxies` (`kind` preview).
- Within `/1` tables, columns, rows of `meta` and words may be added. Nothing is removed or renamed,
  and nothing changes its meaning.

**`share.txt` (`magvault-share/1`).** `key: value` lines: `catalogue` (the one beside it), `mags`,
`proxies`, `bins`, `events`, `inbox` and `answers` (a program that may ask for cold mags has
`<account>/` in each), `health`. Absolute paths. A reader ignores keys it does not know.

**Event files.** One file per event, for scripts outside Magvault. The name is
`<UTC time YYYYMMDDTHHMMSSZ>-<seq, 8 digits>-<event>.txt`, so names sort in order; `seq`
only grows (a script keeps the last one it handled). Every line is `key: value`, the value
on one line with control characters escaped. The first four lines are always `format:
magvault-event/1`, `seq:`, `event:` and `at:`; a reader ignores keys it does not know
(fields may be added within version 1). Fields by event:

| Event | Fields |
|---|---|
| `mag-committed` | `mag`, `mag_id`, `mag_path`, `project`, `project_id`, `project_kind`, `camera`, `clips` (videos), `photos`, `files`, `bytes`, `by` (what the client said of itself, `login@computer`), and for a mag that a client sent `taken_in_by` (the person whose account it arrived under; empty for a computer of several) and `taken_in_on` (the computer) |
| `proxies-done` | `mag`, `mag_id`, `mag_path`, `job`, `job_kind` (320p or custom), `profile`, `proxies_path`, `clips`, `photos` (their previews), `seconds`, `decoded_on_cpu`, `on_cpu_profile` |
| `mag-logged` | `mag`, `mag_id`, `mag_path`, `by` |
| `mag-claimed`, `mag-released`, `claim-expired`, `claim-cleared` | `mag`, `holder` (`key:<label>` or `uid:<n>`), `by` (the name people see); cleared: its file was deleted by hand |
| `zmag-copy-done` | `mag`, `mag_id`, `zmag`, `zmag_path`, `copies` |
| `mag-pulled` | `mag`, `mag_id`, `mag_path`, `zmag` (empty: it was on the server still), `asked_by` (everyone who waited for it: `program <account>`, `reader key <label>`, `export <name>`, a person's account) |
| `export-started` | `export`, `export_id`, `export_path`, `mag` (its folder), `clips` (that mag's), `cold_pulls` (`1` for a cold mag), `by`; one per mag added the first time (a mag added again is checked: no event) |
| `export-removed` | `export`, `export_id`, `export_path`, `mags` (how many it had); its folder was deleted from the bins (D38), once |
| `export-done` | `export`, `export_id`, `export_path`, `mags` (how many); when the last mag on the export is copied and checked (again after mags were added or copied again; a mag only checked, nothing copied, writes none unless it shows the export) |
| `mag-mended` | `mag`, `mag_id`, `mag_path`, `files` (how many were put back), `records` (how many files had a wrong record that was put right), `from` (a snapshot or a zmag), `asked_by` (`docking`: a zmag that was docked mended it by itself); once the whole mag matches its card |
| `problem` | `kind` (`encode-failed`, `copy-failed`, `integrity`, `drive-failing`, `path-down`, `proxy-broken`), `what`, and where it applies `mag`, `clip`, `zmag`, `drive`, `serial` |

**Request order.** Every request writer takes the next number of its spool
(`projects::next_request_seq`: `<spool>/seq`, changed under a file lock, kept across restarts) and
writes it as `seq:`. The spools are the Project manager's (`inbox/producer/`, one counter for
every producer account; `inbox/admin/`) and each client key's `inbox/<label>/`. serve applies a spool's
requests by `seq:`, lowest first; requests without one (from an older version, or unreadable)
come after, in the spool's old order: oldest first for the Project manager, by file name
for Job cards. The old order also breaks ties.
