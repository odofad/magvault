# Magvault architecture

A five-minute map of where things are and how they connect. Behaviour is specified in
`PLAN.md`; file formats in `docs/formats.md`; coding rules in `docs/coding-rulebook.md`;
terms in `docs/glossary.md`; the principles behind it in `docs/design-philosophy.md`.

## The shape of it

Two kinds of machine run the same `magvault` binary, told apart by their config directory
(`mode: client` or not):

- **Server**: owns the mags, the database and every write to them. `magvault serve` runs
  there as the `magvault` account (the *admin*). Other local accounts (a producer) only send
  requests.
- **Client** (a DIT cart, a field laptop): ingests cards, keeps a staging cache and field
  USB backup sets, and talks to the server only over SSH through a forced command (`gate`).

Outside tools (SpeciesNet on a CUDA machine, a script that sends a message when a drive fails)
never run inside Magvault. They read the **event files** serve writes (PLAN.md D29) and, from
Phase 8, offer **import files** that a person applies in Logging (D31). Clients and Connections,
workbees, transcripts and a desktop client are sister projects built the same way
(`docs/project-scope-features.md` in `odofad/MagStudio`).

```mermaid
flowchart LR
  subgraph Client
    CUI["client TUI / CLI"] --> CI["client ingest"]
    CI --> ST["staging cache"]
    CI --> FS["field USB sets"]
    CUI --> CACHE["caches + proxy cache"]
  end

  subgraph Server
    GATE["gate (forced command)"]
    SPOOL[("incoming spool<br/>.clients/label/…")]
    RES[("event_folder/answers/")]
    INBOX[("event_folder/inbox/sender/")]
    SERVE["serve"]
    DB[("SQLite database")]
    MAGS[("mags/ (magcard, ASC MHL)")]
    PROX[("proxies/")]
    BINS[("bins/ (exportcard.txt)")]
    ENC["encoder worker"]
    ZW["zmag worker"]
    EW["export worker"]
    ZM[("zmags (ZFS, 2–12 drives, parity)")]
    STUI["server TUI / CLI"]
    HELP["magvault-helper (root, sudo)"]
    EVF[("event_folder/events/ (D29)")]
  end

  EXT["outside scripts<br/>(group magvault-scripts)"]

  CI -- "rsync over ssh (rrsync -wo)" --> GATE --> SPOOL
  CUI -- "requests, gate verbs" --> GATE
  GATE -- "answers, results" --> CUI
  GATE -. "proxies (rrsync -ro)" .-> PROX
  SPOOL --> SERVE
  STUI -- "request files" --> INBOX --> SERVE
  GATE -- "Job card requests" --> INBOX
  SERVE --> RES --> GATE
  SERVE --> DB
  SERVE --> MAGS
  SERVE --> BINS
  SERVE --- ENC --> PROX
  SERVE --- ZW --> ZM
  SERVE --- EW --> BINS
  STUI -. "read-only" .-> DB
  STUI -- "pool and drive actions" --> HELP --> ZM
  CUI -- "USB format / clean" --> HELP
  SERVE -- "event files" --> EVF -. "read" .-> EXT
```

## Repository layout

| Path | What lives there |
|---|---|
| `src/main.rs`, `src/lib.rs` | The binary is a thin entry into `cli::run`; everything else is the library (`testkit.rs` holds the test fixtures, for unit and integration tests alike, behind the `testkit` feature). |
| `src/bin/magvault-helper/` | The root helper: the only code that runs as root (USB format / clean, zmag create, scrub, replace, SMART, snapshots; the readers' access; the accounts of the people; the daily snapshots of mags and proxies). Checks every argument itself. |
| `src/shared/` | Rules compiled into both binaries (`rules.rs` for USB, `zmag_rules.rs` for zmags), so the helper never refuses what the program offers. |
| `src/cli/` | Argument parsing, help text, one file per command group. |
| `src/tui/` | ratatui front ends: `client/`, `server/` (one folder per screen: `project_manager`, `encoder`, `library`, `bins`, `settings`, `logs`, `clientkeys`, `zmag`, `profiles`; the module table `MODULES` in `app.rs`), shared `logging` (the Logging screen of both), `widgets`, `input`, `library`, `settings`. |
| `tests/` | `run.sh fast` / `run.sh full`, integration tests (`*.rs`), the e2e scripts, `fake-bin/` test doubles (rsync, ssh-keygen), the recorded contract and the compliance measures. |
| `docs/` | `formats.md`, `tui-cli-parity.md`, rulebooks, phase notes, `mockups/` (screen design per module), `tests/` (hardware reports). |
| `PLAN.md` | Locked behaviour for every module; the source of truth when code and docs disagree. |

## Modules and their one job

**Foundations**

| Module | Responsibility |
|---|---|
| `config/` | Find the config directory; read `path.conf` (data roots) and `magvault.conf` (settings); client config. |
| `db/` | SQLite through the C API and the schema. Tables are owned by one *store* module each (below); nothing else writes SQL. |
| `cmd.rs` | The one way to run an external tool: no shell, argument lists, C locale, timeouts. |
| `sys.rs` | The one place for libc calls. |
| `error.rs`, `out.rs`, `ui.rs` | One error type; operator output (`say!`) that the TUI can capture; the `Ui` trait pipelines talk through (CLI and TUI implement it). |
| `log.rs`, `logretention.rs`, `logview.rs` | Daily log files `logs/YYYY-MM-DD.log`, in a folder serve closes to accounts outside its group (`log::close_folder`); their retention; reading them for the Logs viewer. |
| `health.rs` | The health file for outside monitors (PLAN.md D34): serve judges what is wrong now and writes `app-health/1`; readers (`status --check`, the gate's `health`, the dashboard) read it with the 5-minute rule. Also checks that no archive dataset is shared (D38). |
| `event_folder.rs` | serve's folders for messages (PLAN.md D42): made with their modes and groups at every start, and moved once out of the incoming root when path.conf names an event folder. |
| `catalogue/` | The published catalogue for other programs (PLAN.md D36): serve's thread that builds it when something changed (`build.rs`, `tables.sql`, `fill.sql`), and `share.txt` (`share.rs`). `copy.rs` opens a client's copy of it as if it were the live database. |
| `claims.rs` | Who is logging which mag (PLAN.md D41): the claimbox in the event folder, and serve's watch over it. |
| `imports/` | What outside tools offer for Logging (PLAN.md D31): the strict file (`file.rs`), serve's watch over the folder (`mod.rs`), what is held in the database (`store.rs`), and applying a whole mag's (`apply.rs`). |
| `access/` | Who has access to this server: the record of the people and the shared computers (PLAN.md D72), the root helper's part of it (`root.rs`), and the order in which access is given, changed and taken away (`steps.rs`). |
| `join/` | Letting a new computer in with a code that works once (PLAN.md D72): the code and its key (`code.rs`, `scrypt.rs`), the administrator's side (`door.rs`), the new computer's (`ask.rs`, `keep.rs`), and the gate between them that carries letters (`gate.rs`, `letter.rs`). |
| `readers.rs` | Read access for other programs on this server (PLAN.md D36): who has it, whether each folder lets them in or keeps them out, and serve's check of each new mag. The root helper changes it. |
| `db/backups.rs`, `restore/` | The copies of the database (PLAN.md D62: every day, before each upgrade; on the zmags through `zmag/dbcopy.rs`), and `magvault database restore`: the newest good copy, then the newer mag cards (`cards.rs`) and the zmags' manifests (`placements.rs`). |
| `restore/steps.rs` | A lost database brought back from the screen (D76): is it lost, from what it comes back, and the three steps. Drawn by `tui/restore.rs`, which stands before the dashboard. |
| `manual.rs` | The operating manual inside the program (D77): the pages of `docs/sop/` and their blocks without markup. Shown by `tui/manual.rs` (F1, then F3), printed by `magvault manual`. |
| `storage.rs` | What the server keeps everything on (PLAN.md D16, D70), for the Dashboard and the health file: its own pool, the age of the database's newest copy and snapshot, the zmags, and what is still to do on a new server. |
| `snapshots.rs` | The daily snapshots of mags and proxies (PLAN.md D36): what they hold, what is wrong with them, and what each choice of Free snapshot space would free. The root helper takes and destroys them. |
| `shared/` | What the root helper compiles too: names and rules (`rules.rs`), zmag rules (`zmag_rules.rs`), the daily snapshots' names, list and count (`snapshot_rules.rs`), a group's ACL entry (`acl.rs`), who may have an account (`access_rules.rs`), and who may be a reader and the walk that lets them in (`reader_access.rs`). |
| `events.rs` | Event files for scripts outside Magvault (PLAN.md D29): owns `event_outbox`; steps record their event, serve writes them into `event_folder/events/`. |
| `textfile.rs`, `time.rs`, `util.rs`, `hash.rs` (and `hash_consts.rs`), `mhl.rs` | `key: value` files and atomic writes; UTC time; small helpers; SHA-256 and C4 (with their constant tables); ASC MHL. |
| `interrupt.rs` | Ctrl+C, SIGTERM and a closed window (SIGHUP): a flag that long loops (ingest, serve) check, so they stop cleanly and clean up. The last two end the screens too, after the step that runs (PLAN.md D67). |

**Mags and ingest**

| Module | Responsibility |
|---|---|
| `discover.rs`, `probe.rs`, `camera_meta.rs`, `cardinfo.rs`, `profiles.rs` | Find camera cards, walk and ffprobe them, guess the camera and shoot day, summarise against project requirements; camera / encoder profiles (files, no table). |
| `ingest/` | The pipeline stages: check → copy (rsync) → hash / verify → cards (magcard, MHL) → commit (one transaction, staging folder renamed into `mags/`). `seal.rs` closes a mag folder to the upload account (D36). Server-side manual ingest lives here too. |
| `mag/store` | Owns `mags`, `clips`, `files` and clip tags / people. |
| `mag/names.rs`, `mag/rerate.rs` | A mag's display name (D2); serve's one-time re-read of clips stored with a half interlaced frame rate (D57, through `mag/store/rates.rs`). |
| `magcard.rs`, `catalog.rs`, `reconcile.rs` | The `magcard.txt` format; the magcard as the database renders it; reconcile (the database wins for metadata; a finished proxy whose file is gone is queued again; a mag whose every hash is right is recorded for the health file). |
| `awake.rs` | Keeps the computer awake while a step runs (PLAN.md D71). |
| `window.rs` | A client's one window (PLAN.md D67, D71): the screens in a terminal, the player beside them, drawn by sway. |
| `player/` | MagPlay, the player beside the client's Logging screen (PLAN.md D56): started as a child, spoken to in lines. |
| `cliplog/` | Clip logging: the fields and their values (`values`), the lists they come from and a clip's readable name (`names`), serve's side of Logging requests (`apply`: database first, then the magcard's `# logging` and `# notes`), `gate` (the gate's Logging verbs and their readers), and `view`: what the Logging screen and `magvault logging` read. |

**Client side**

| Module | Responsibility |
|---|---|
| `client/` | Transport to the gate, client ingest, sync of pending mags, the staging cache, temp projects, caches of what the server publishes, client issues sent to the server log; Logging's `outbox` and what is read with it over the catalogue's copy (`logging`), and its proxy cache (`proxies`); `state` names every file a client keeps (`TEMPS`, `DUMPS`, the caches, `synced` on a staging disk). |
| `fieldset/` | Field USB backup sets (two drives, the first and the second; `master` and `slave` in `magvault-backup.txt`), drive listing, Prepare and Clean, calling the helper through sudo. |

**Server side**

| Module | Responsibility |
|---|---|
| `published.rs` | The lists serve publishes for clients, one owner per format: a typed row, `render`, `parse` (projects, requirements, cameras, assignments, producers). serve writes them, the gate reads one, the client caches the same text. |
| `lists.rs`, `lists/` | The lists admins and producers keep on the server for pickers: the shoot locations (`locations.txt`, D37), added and retired, with those made in the field (`lists/places.rs`, D75), and the people (`lists/people.rs`, `people.txt`, D39), added and renamed, each through serve and published to clients. |
| `layout.rs` | Every folder and file Magvault exchanges with its senders, with its mode: the inboxes, the answer folders, the client spool, the lists for clients, the heartbeat (`FOLDERS`, `ClientRequests`, `List`), in the event folder or, without one, under the incoming root. |
| `gate.rs` | Forced command of every client SSH key: upload spool (`rrsync -wo`), proxy download (`rrsync -ro`), results, and the small verbs (projects, job card, library). Never writes the database. |
| `serve.rs` | The server daemon: commits uploaded mags, applies every request spool in sequence, publishes results, writes the event files, runs log retention, hosts the encoder, zmag and export workers. |
| `heartbeat.rs` | serve's heartbeat: that it runs, and how much of an upload it has read for its check. The gate reads it. |
| `projects/` | Projects and their log (`store`), the request / outcome files and their checks, one pass over every request queue (`spool`, `Sender`), applying requests (admin-only actions refused for other accounts), producer job cards, client assignment pull-back. |
| `encoder/` | The encoder queue (`queue` owns its tables), settings and backend (CPU / VAAPI), the command line of an encode (`args`: every proxy rule), the ffmpeg runner (`ffmpeg`), the worker thread in serve that makes 320p proxies: on VAAPI each clip is decoded, scaled and encoded on the card, decoded on the CPU only for a format the card cannot decode, and run on the CPU profile only when both fail. The previews of a mag's photos are made in the same job (`photo`, D40). |
| `library/` | Exports (`store`), `exportcard.txt` in `bins/<name>/`, the export worker in serve (`export`: whole mags copied into the bins and checked), cold-pull requests, the Export bins scan, the gate's read-only Library answers (`magvault mags` on a client, the Library sister project), and `source` (where the Library reads from: the database or the gate). |
| `zmag/` | Zmags (ZFS cold storage, 2 to 12 drives in one parity group, D33): read pools / status / snapshots / SMART / raw drives, `store` for `zmags`, `placements`, `copy_jobs`, `failing_drives`; the serve worker (whole-mag rsync, hash check, auto-backup, cold pulls, `check`: copies checked again when the admin asks, `asks`: the programs' pull requests, and `mend`: damaged mags, D66) and the multipath path watch beside it; requests; the helper calls; `view`: what the Zmag manager and `magvault zmags` read. |
| `keys/` | Client SSH keys (`client-keys.txt`, public keys only), what sshd reads through `authorized-keys`, the generate-and-hand-over flow. Reader keys, for programs on other machines (PLAN.md D36): `reader.rs` (`reader-keys.txt`, what each key may read), `reader_gate.rs` (their forced command). |
| `init.rs` | `magvault init`: config directory, data roots, starter profiles, database. |

## How data and control flow

- **Card to server (client ingest).** The client TUI or CLI probes a card, the operator confirms
  the details, rsync copies it into the client's staging (or onto a field set) with hashes
  checked, then rsync uploads it through the gate into `<incoming>/.clients/<label>/<folder>/`
  with a `.ready` marker. `serve` verifies it, commits it in one transaction (rename into
  `mags/`, rows in the database, a 320p encoder job) and writes `answers/<label>/<folder>.result`,
  which the client reads back through the gate and marks the mag synced.
- **Every server-side change is a request.** The server TUIs open the database read-only. An
  action becomes a request file (`format: magvault-request/1`, numbered with `seq:`) in its
  sender's inbox in the event folder (D42): `inbox/admin/` for the admin (the account serve runs
  as; 0700, the only source of admin-only actions), `inbox/producer/` for other local accounts
  (3770: sticky, so no account moves another's file), `inbox/<label>/` for client keys (written
  by the gate). `serve` applies each in order inside a transaction and answers
  `magvault-outcome/1` in `answers/<sender>/`. Admin-only actions (encoder, settings, keys,
  zmags) are taken only from `inbox/admin/`; a request that is a link or has more than one link is refused, in every spool
  (one pass, `projects/spool.rs`). A request the database is too busy for waits in its spool,
  with the ones after it, and is tried again on the next pass (one WARN); after 10 minutes it is
  answered `failed`. An answer is `ok`, `refused` (a rule) or `failed` (not the sender's fault;
  PLAN.md D45). Every outcome is logged, and a failed answer too.
- **Magcard and database.** `magcard.txt` travels with the mag; its manifest is fixed at ingest.
  The database is the authority for metadata: Logging and reconcile rewrite the magcard from
  the database (keeping one `.backup`), never the other way round.
- **Field sets.** On a client, a master and a slave USB drive hold copies of mags until they reach
  the server; `magvault-backup.txt` on each drive lists them. Formatting and cleaning go through
  the root helper.
- **Proxies.** The encoder worker writes 320p proxies under `proxies/db/<mag folder>/`, the
  camera's relative paths kept. Clients will pull them read-only through the gate into their
  proxy cache for Logging (D41).
- **Events (D29).** A step records its event in `event_outbox`, inside its own transaction where
  it has one (a commit, a Logging sign-off, an export start, a drive-failing request) and just
  after it otherwise (a finished encode or zmag copy, a reconcile finding, a lost path). Every
  2 s serve writes the pending ones as `magvault-event/1` files into `event_folder/events/` (0640
  in a 2750 folder) and deletes the rows; files go after 30 days. Nothing reads the folder back.
- **Exports and cold pulls.** The server's Library writes export requests (D35: the admin's
  only); serve keeps the export in the database and rewrites its `exportcard.txt`. The export
  worker copies each queued mag whole into the bins with `std::fs::copy` (a block clone where
  OpenZFS allows), checks every file against its stored SHA-256 and only then renames it into
  place: a new export stays hidden (`bins/.exporting-<name>/`) until every mag on it checks out.
  A mag not online gets a cold-pull request for the Zmag manager and is copied once it is back.
  Every 10 minutes the worker looks at what people did in the bins (D38): a deleted export is
  removed (event `export-removed`), a missing or altered mag is changed. A full check of the
  hashes runs only when asked for.
- **Zmags.** The zmag worker in serve records mounted zmags, writes each zmag's
  `magvault-zmag.txt`, and copies whole mags by rsync into `<zmag>/mags/<folder>/`, then checks
  every file against its stored SHA-256 before the placement counts. Pool and drive actions go
  from the TUI to the root helper with the sudo password, every time.
- **Logs.** Every process appends to the daily log; clients queue their issues and the gate
  hands them to serve to log. The Logs viewer reads the files, never the database.

## Entry points

| What | Where |
|---|---|
| `magvault` / `magvault --help` | `src/main.rs` → `cli::run` → `cli/mod.rs` dispatch, which finds the command in `cli/commands.rs` (`COMMANDS`) and runs its free, server or client side. |
| `magvault serve` | `serve.rs`: the daemon (systemd `magvault-serve` on the server). |
| `magvault gate` | `gate.rs`: run by sshd as each client key's forced command, never by hand. |
| `magvault authorized-keys <user>` | `keys/`: sshd's `AuthorizedKeysCommand`. |
| `magvault ui` (or no command on a client terminal) | `tui/client/run.rs` or `tui/server/run.rs`. |
| `magvault ingest`, `sync`, `usb`, `projects`, `encoder`, `status`, … | `cli/*.rs`, each a thin front end over the library module of the same name. |
| `magvault bins`, `logs`, `settings`, `zmags` | `cli/bins.rs`, `logs.rs`, `settings.rs`, `zmags.rs` (views and requests) and `zmags_root.rs` (the helper through sudo): the screens' commands, sending the same requests and reading the same data (`library::bins`, `logview`, `config::roots`, `zmag::view`, `zmag::helper::run_logged`). |
| `magvault keys`, `logging`, `mags`, `exports`, `profiles` | `cli/keys.rs` (`keys`, `keys::handover`), `cli/logging.rs` (`cliplog::Lists::typed`, `cliplog::view`), `cli/library.rs` (one `Lib` over the server's database and serve, or a client's copy of the catalogue: the same `library::rows`), `cli/profiles.rs` (`profile_edit`). |
| The Profile Editor | `tui/server/profiles/` (the screen) and `cli/profiles.rs` over `profile_edit.rs` (types, drafts, checks). A save or delete is a `profile-save` / `profile-delete` request; serve applies it in `profile_edit::apply_tx` (in-place save and delete, logged under `profiles`; D51), which reuses `profiles::parse_camera` / `parse_encoder` so a saved file is one every reader loads. |
| `magvault-helper <verb>` | `src/bin/magvault-helper/`: only through `sudo -k` (or as root). |
| Tests | `tests/run.sh fast` per commit, `tests/run.sh full` before `dev2`. |

## Configuration, state and secrets

| Kind | Where |
|---|---|
| Which config | `--config <dir>`, else `MAGVAULT_CONFIG`, else `~/.config/magvault/config-dir`, else `/etc/magvault/config-dir`. |
| Paths | `<config>/path.conf`: the data roots (mags, db, proxies, bins, logs, incoming, profiles, …) and `event_folder` (D42; missing on an older install, which may have `events:`); on a client also staging, the proxy cache and the server host / user. |
| Settings | `<config>/magvault.conf` (debug, encoder, log retention, producer keys, …); camera and encoder profiles in `<config>/cameras/`, `<config>/encoders/`. |
| State (server) | The SQLite database in the db root (schema 20; written by serve, server ingest, reconcile and init only); `mags/`, `proxies/`, `bins/`, the uploads under `incoming/`, `event_folder/` (inboxes, answers, events), `logs/`; zmags under `/mnt/zmags/<name>/`. |
| Accounts and groups (server) | `magvault` (the admin; serve; group `render` for VAAPI), `magvault-producer` (Project manager, reads the database), `magvaultclient` (every client key, through the gate), the spool group `magvault-spool` (may write mag files), and `magvault-scripts` for outside scripts (reads `events/`, never in `magvault-spool`), and `magvault-bins` for the people who take exports over Samba (an ACL on `bins`, `magvault bins grant`, D38). From Phase 10 (PLAN.md D32): one system user per key (`mg_<label>`) instead of `magvaultclient` and `magvault-producer`, with the groups `magvault-producers` (projects) and `magvault-admins` (system, zmags and destructive work) as independent flags. |
| State (client) | Staging, the caches of server data (`*.cache`), the proxy cache, `issues.pending`, field sets on their drives. |
| Secrets | A client's SSH private key lives only on that client; the server keeps public keys only (`<config>/client-keys.txt`, `reader-keys.txt`). A key generated on the server is shown once and written to a file or USB drive, never stored. sudo passwords are typed each time and never stored or logged. There are no other secrets. |

## Owners: where each thing lives

Each thing below has one owner. Everyone else goes through what the "Others use" column
names, and never around it. The "Check" column says what fails when someone does: a
compliance measure (`tests/compliance.sh --list <measure>` shows the places), a test, or
"review only" where nothing can count it yet.

A change that adds a thing with one owner (a table, a wire word, a shared screen part) adds
its row here in the same commit, and a measure or test when one can be written. The rule is
in the coding rulebook (§2); `tests/compliance/owners.py` checks that this table and the
compliance baseline name the same measures.

| Thing | Owner | Others use | Check |
|---|---|---|---|
| A database table | Its store module: `mag/store` (with `mag_projects` in `mag/store/links.rs`: a mag's projects and numbers, `link_mag` / `unlink_mag`; a project's next number through `projects::store::take_mag_number`), `projects/store`, `library/store`, `encoder/queue`, `zmag/store`; `events` for `event_outbox`; `imports/store` for `imports` and `import_values`. One reader beside them: `catalogue/` reads every table for the published copy, read-only, in `fill.sql` | The store's functions | measure `sql_in_tui_or_cli`, measure `positional_row_reads`; review only for SQL outside the store |
| A damaged mag: which of its files are wrong, which copies are good, and putting them back (D66) | `zmag/mend/` (`look` compares and changes nothing, `put` alone writes in a mag folder after it was committed, `record` alone changes a file's size and hash in the catalogue, `keep` keeps the snapshots with a file in `mags/` that the root helper goes by, `store` for the `damage` tables) | `store::held` before a mag is exported, copied to a zmag or evicted; `shown` for a screen or the CLI | test `a_copy_is_good_only_when_both_lists_say_so`, test `a_put_that_fails_or_was_cut_off_loses_nothing` |
| The copies of the database: their names, how many stay, when one counts | `db/backups.rs`; the folder on a zmag: `zmag/dbcopy.rs` | `backups::{Daily, list, check}`, `dbcopy::put` | test `a_copy_is_made_every_day_and_two_weeks_are_kept`, test `a_zmag_gets_the_newest_copy_once_and_keeps_three` |
| Transactions | `db::Db::transaction` | `db.transaction(\|tx\| …)` | measure `hand_written_transactions`, measure `ignored_db_writes`, test `transaction_commits_on_success_and_rolls_back_on_error` |
| The command line of an encode, and what it takes from the source | `encoder/args.rs` (`Source`, `ffmpeg_args`); ffprobe's reading in `probe.rs` (`Look`) | `Source::of(&probe::ffprobe(file), …)`, then `ffmpeg_args` | tests `cpu_args_follow_the_proxy_rules`, `vaapi_args_decode_scale_and_encode_on_the_gpu_with_a_computed_width`; `tests/proxies.rs` with `tests/proxy-check.py` |
| Which of a card's files are one photo, which photos are one burst, and what a photo says of itself | `probe/classify.rs` (pairs, sidecars, bursts) over `probe/photos.rs` (one run of exiftool); kept in `clips` as `store::Photo`; those of older mags, and photos kept while exiftool was missing, by `ingest/late_photos.rs` at serve's start | `probe::Clip.photo`, `store::Clip::kind` | test `a_raw_and_its_jpeg_are_one_photo_and_their_sidecar_is_its_own`, test `a_burst_is_what_the_camera_says_or_less_than_a_second_apart` |
| A photo's preview (D40: JPEG, 1024 px, upright) | `encoder/photo.rs`, from the picture `probe/picture.rs` finds (the JPEG of a pair, the largest one inside a RAW, a HEIF's tiles) | The mag's 320p job; `encoder::photo::make` | test `a_preview_is_upright_and_at_most_1024_px`, test `a_pair_is_previewed_from_its_jpeg` |
| Meta keys and the schema | `db/meta.rs`, `db/schema/` (`tables.rs`: the tables; `mod.rs`, `to_15.rs`: the upgrades) | `Db`'s typed meta functions (`encoder_paused`, `pause_encoder`, …) | measure `meta_key_literals`, test `typed_vocabulary_matches_the_schema_checks` |
| Stored words: states, kinds, request actions, an answer's status | The `text_enum!` of each (`JobStatus`, `Kind`, `RequestAction`, `Status`, …) | `as_str()` and `parse()` | measure `state_literals`, measure `kind_literals`, measure `action_literals`, test `text_enum_round_trips_and_refuses_unknown_text` |
| A request action's module (who applies it, its log module, who may send it) and its fields | `RequestAction::group` and `RequestAction::keys` in `projects/action.rs` (exhaustive matches) | `group()`, `module()`, `is_admin_only()`, `keys()`; dispatch is a `match` on `Group`; parse refuses a field the action does not carry | test `every_action_is_in_one_group_with_its_log_module_and_admin_rule`, test `every_action_round_trips_with_its_fields_and_refuses_another` |
| A request's fields in memory, and its file (`/2` for Logging's own actions, `/1` for the rest: `RequestAction::format`) | `Body` in `projects/body.rs`: one struct per group, each field named for what it means (a key `label`, a `zmag`, an `auto` switch, a drive `serial`) | A reader asks its group's accessor (`r.zmag()?`, `r.library()?`, …); `render` and `parse` | test `request_files_stay_byte_for_byte`, test `the_zmag_bodys_one_name_line_is_its_actions_own_meaning` |
| Building a request | One constructor per action in `projects/build.rs` (`Request::zmag_copy`, `Request::on_mag`, …) | Them; a writer never fills a request's fields | measure `requests_built_by_hand`, test `each_constructor_fills_only_its_actions_fields` |
| A folder in the bins: an export's folder (hidden or shown), a mag copied into it, its card; their ACL for `magvault-bins` | `library::grant` (the ACL, `magvault bins grant`; `read_only` for what the worker and the card write later); `library::export`: where an export is (`shown`, `hidden`, `home`), the copy and its check, the folder and file modes, `held` while a card is written or a folder moved; the card through `library::apply::write_card` | Them; nothing else writes under `bins/` (the Export bins scan only reads) | test `a_new_export_is_built_hidden_and_shown_once_every_mag_checks_out`, test `a_copy_that_does_not_match_its_hashes_fails_and_shows_nothing` |
| What people did to an export in the bins (removed, changed), and the full check | `library::watch` (`gone`, `look`, `pass`, `bring_back`, `check_one`); kept in the database by `library::store` | The export worker every 10 minutes, the Export bins scan at every read, `library::apply` when an export is named again | test `a_missing_mag_and_a_file_of_another_size_or_date_are_changed_until_put_right`, test `a_deleted_export_is_removed_once_and_the_same_name_brings_it_back_with_the_new_mags` |
| Server writes | serve, applying spool requests: `projects::apply` dispatches by group to each module's `apply_tx(&ApplyCtx, &Request) -> Result<Applied>` and, after the commit, its `after` (file work) | A `Request`, sent with `projects::submit` | review only (rulebook §13) |
| Reading a spool: the order, the link refusal, who sent it, what each queue may ask, the answer and its logging | `projects/spool.rs` (who sent it: `projects/sender.rs`; what it remembers between passes: `projects/held.rs`): one pass for every queue (`Queue::{Admin, Producer, Client}`, the rules in `allowed`; a client's Library queue went with D35), `Sender` for who sent it (`Display` as the log and `created_by` show it, `id()` to compare), `Held` for the requests that wait for a busy database (serve keeps one) | `apply_spool`, `apply_jobcards` (thin entry points) | test `a_link_or_a_folder_in_a_client_queue_is_refused_with_its_reason_and_answered`, test `a_library_request_a_client_uploads_is_never_read`, test `requests_are_ordered_by_seq_then_age_then_name_reading_each_once`, test `a_busy_database_leaves_the_request_and_those_after_it_in_the_spool`; review only for a second pass |
| Requests from the server TUI | `tui/server/requests.rs`, asked by `tui/server/run.rs` | `Action::Submit`; `App::busy` before a change starts | measure `requests_outside_tracker`, test `a_batch_ends_when_every_answer_is_in_with_the_refusal_before_it` |
| serve's state and its wire words | `gate.rs` (`ServeState`) | `serve_state()`, `is_alive()`, `alive()`, `ServeState::parse` | measure `serve_words_outside_gate`, test `serve_states_are_the_words_clients_already_read` |
| Client verbs and the gate's replies (never from the live database) | `gate.rs`; Logging's in `cliplog/gate.rs` | `client::Transport` on the client | measure `gate_opens_the_database`; test `commit_answers_are_the_words_clients_already_read`; the contract golden files (`tests/contract/`) |
| A file written whole with its mode (answers, lists for clients, the heartbeat, the health file, events, the keys file) | `textfile::atomic_write_mode` (the mode set before the rename), `textfile::publish` for a list (written only when it changed), `textfile::replace_quickly` for the heartbeat | Them; never `std::fs::write` then `set_permissions` | test `a_file_is_replaced_with_its_mode_and_a_list_only_when_it_changed`; review only for a write that goes around them |
| A list serve publishes for clients (its format) | `published.rs`: `ProjectRow`, `ServerCamera`, `Assignment`, and `render_*` / `parse_*` per list | serve's export, the gate, the client's cache; never a list line written or split by hand | test `every_list_reads_back_what_it_wrote`; the contract golden files |
| The shoot locations (D37: a name in folder form, added once, retired and never renamed or taken again) | `lists.rs`: `Location`, `location_name`, `add_location`, `retire_location`, `render_locations` / `parse_locations`; on a client `client::locations` (the cache and its sync time) | serve through `location-add` / `location-retire` (`Request::location_add`, …); readers `lists::locations` and `client::locations`; never a location line written or a name checked by hand ; a place from the field only by `lists::places` (`arrive` with its mag, `confirm`, `merge`) | test `a_place_from_the_field_joins_with_its_mag_and_is_confirmed_or_merged`, test `a_location_is_typed_once_in_folder_form`, test `the_list_is_added_to_retired_from_and_published`, test `a_bad_list_is_said_not_skipped` |
| The animals (D39, D61: the Painted Dog species list; what a picker finds for what is typed) | `lists/species.rs` over the list's current build in `share/species/`, copied from its own repository | `species::{catalogue, credits, find, known_as, near, search}`; a clip keeps the id, never the name | test `the_shipped_list_reads_and_every_id_and_name_is_there_once` |
| The people list (D39: each person a fixed id; one spelling a name, corrected by a rename) | `lists/people.rs`: `Person`, `person_name`, `add_person`, `rename_person`, `render_people` / `parse_people`, `find_person`; on a client `client::people` | serve through `person-add` / `person-rename` (`Request::person_add`, `Request::person_rename`); readers `lists::people` and `client::people`; a mag or clip keeps the id, never the name | test `a_name_is_one_spelling_of_letters_digits_and_a_few_marks`, test `people_are_added_once_renamed_by_id_and_published`, test `a_bad_people_list_is_said_not_skipped` |
| A mag folder name (D37, D40: `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<uuid>`, or `<YYYYMMDD>_<uuid>` before Phase 7) and what a card holds | `shared::rules::mag_folder` (with `is_mag_folder`, `mag_folder_uuid`; the root helper compiles it too); made by `ingest::naming` (`new_named_folder`, `MagKind::of`) | Them: the date from the front, the UUID from the end; never `folder[9..]` or a part found by position | test `a_folder_name_is_read_from_the_front_and_the_end`, test `a_cards_kind_is_its_clips_and_its_photos_in_dcim`; review only for a slice |
| A mag's display name (D1, D2: `YYYY_MM_DD_Project_Camera_MagNN`) | `mag::names` (`display_name`, `word`, `camera_part`; `Names::load` for a screen; `in_answer` for serve's answers, which have the folder) | Them; never a name joined by hand, never stored | test `a_name_joins_the_day_the_project_the_camera_and_the_number`, test `a_mag_is_named_in_the_project_in_context_else_its_first` |
| Whether two project names are the same (D49: letter case does not count) | `projects::same_name` | It, wherever a project is found by name or a name is checked as free; never `==` or a hand-made lowercase compare on project names | test `project_names_are_the_same_in_any_letter_case`; review only for a compare that goes around it |
| The files a client keeps between runs (its state, its caches, `synced` on a staging disk) | `client/state.rs` (`TEMPS`, `DUMPS`, `ISSUES`, the `*_CACHE` files, `synced()`, the shared SSH socket `ssh_control()`) | `state::X.at(cc)`; never a client file name written out | test `the_client_files_keep_the_names_existing_clients_already_have`; review only for a literal |
| Where requests arrive and answers go; the files clients read; their modes | `layout.rs` (`ADMIN_SPOOL`, `PRODUCER_SPOOL`, `PRODUCER_ANSWERS`, `ADMIN_ANSWERS`, `CLIENT_SPOOL`, `CLIENT_ANSWERS`, `ClientRequests`, `List`, the file modes) | `layout::X.at(cfg)`, `ClientRequests::of(cfg)`, `projects::my_spool` / `my_answers`, `List::X.file_name()`, `layout::SHARED_FILE`; never a folder name or mode written out | test `the_folders_and_files_keep_the_names_clients_and_the_gate_already_use`; review only for a literal |
| Making those folders; the move into the event folder | `event_folder.rs` | `event_folder::prepare` (serve), `event_folder::mkdir_mode` | test `the_first_start_with_an_event_folder_applies_moves_and_leaves_links` |
| `magvault.conf`: its name, its checks, and a setting read fresh (producer keys) | `config::CONF_FILE`, `config::read_conf` (no file: empty; a file that cannot be read: an error, never "unset"); `config::Settings` / `ClientSettings` check every line at load (D50), `config::read_settings` the same for a fresh read | `config::load` / `load_client`; `projects::producer_keys` through `read_settings` | test `a_bad_server_value_names_the_file_line_and_key`, test `producer_keys_are_the_labels_of_every_producer_keys_line_read_fresh_and_checked`, test `a_job_card_is_answered_failed_while_the_producer_keys_cannot_be_read` |
| A text file rewritten in place (cards, lists, counters) | `textfile::rewrite` (lock, version line, newer-version refusal) | `textfile::rewrite` | test `rewrite_gives_the_text_and_refuses_an_unreadable_or_newer_file`; review only for a rewrite that skips it |
| The mag card's format | `magcard.rs` | Its parse and write functions | review only |
| Logging fields and their values | `cliplog/values.rs`: `Field`, `Value` (one field and what it holds) and `ClipLog`; `ClipLog::missing` says when a clip is logged | `Value::{from_words, words, check}`, `ClipLog::{value, set}`; the database's own form of the logged rule is made from the same types (`mag/store/logging.rs`) | test `every_field_is_read_written_and_put_back_by_its_words`, test `a_clip_is_logged_with_its_type_a_size_and_the_subject_the_type_needs` |
| What differs between a video and a photo: types and their keys, the fields a photo has not, the words | `cliplog/kind.rs`: `Kind`, and `Held` (how many of each a mag, a job or a search holds) | `Kind::{types, type_on, word}`, `Held::{of, name}`; never "clips" by hand for a mag's items | test `every_type_is_of_a_kind_and_has_a_key_of_its_own_there`, test `what_a_mag_holds_is_said_by_kind` |
| Who is logging a mag | `claims.rs`, one file per mag, made only when there is none | `claims::{take, end, current}`, under the box's lock; the gate for a client, serve for a request; serve's `Watch` tells the events | test `a_clients_changes_wait_for_serve_and_are_never_applied_twice`, test `a_claim_through_the_gate_says_who_else_logs_the_mag` |
| What an outside tool offers for Logging (`magvault-import/1`) | `imports/`: `file` (the format), `Watch` (the one that reads the folder), `store` (what is held), `apply` | `Import::{adds, clips}` on `MagClips.imports`; a `log-import` request; no screen reads the folder | test `a_checked_file_is_held_while_it_is_there`, test `a_wrong_file_is_put_aside_and_offers_nothing` |
| Which reading of the lists a client shows: none from before a project was made or deleted here | `tui/client/reads.rs` | `Reads::{number, changed, take}` | test `a_reading_that_began_before_a_project_was_made_does_not_take_it_away` |
| A client's own Logging changes | `client/outbox.rs`, a file each until the catalogue has them | `Outbox::{add, entries, again}`; sent by `Sender` alone; shown over the copy by `client::logging::{load, load_clips}` | test `what_was_logged_here_shows_over_the_copy_until_it_is_refused`, test `what_is_logged_without_a_server_reaches_it_later_unless_another_logger_has_the_mag` |
| The proxies on a client | `client/proxies.rs`: `Cache` (where a proxy is, which mags are held, which go) and `Fetcher` (what is fetched next) | `Cache::{file, has, held}`; the TUI's fetching thread (`tui/client/fetchlink.rs`) and `magvault logging proxies` drive a `Fetcher` | test `a_full_cache_lets_the_mag_opened_longest_ago_go_and_never_one_being_logged`, test `one_encoded_again_and_one_that_does_not_play_are_replaced` |
| The player (`magplay/1`) | `player/`: the child process, and the protocol's lines in and out | `Player::{start, ask}`, `News`; the client's Logging screen through `tui/client/playlink.rs`, which alone decides what is played | test `it_follows_the_selection_and_does_what_the_keys_ask`, test `events_are_read_and_unknown_ones_passed_over` |
| A client's one window (D71) | `window.rs`: it opens it, lays it out and ends it; `window/fit.rs` how it is divided, `window/sway.rs` the only place that speaks to sway | The icon and `magvault-field.service` through `magvault window`; the screens ask `window::kind`, and `window::{video, small, playing, power}` | tests `the_text_is_as_large_as_the_screen_allows_and_the_player_gets_the_rest`, `in_the_one_window_it_keeps_its_place_on_every_screen`, `a_computer_with_nothing_behind_magvault_is_switched_off_or_started_again` |
| The animals last picked on a computer | `cliplog/recent.rs`: `Recent`, a file for each client and each account on the server | `Logbook.recent`; read and kept by the two runtimes, never by the screen | test `the_last_ones_picked_are_kept_the_newest_first` |
| A client's settings for playing | `config/playing.rs`: the keys, their checks and defaults | `ClientConfig.playing`; saved by `config::save_settings` | test `each_setting_is_read_and_given_back_and_a_bad_one_says_what_it_must_be` |
| The Logging screen | `tui/logging/`: it says what to do (`Do`) and never sends or reads | The server's `tui/server/logging.rs` and the client's `tui/client/logging.rs` | test `a_value_is_kept_and_shown_and_esc_leaves_at_once`, test `esc_waits_for_serve_and_a_refusal_keeps_the_operator_here` |
| The rows of Logging's list: a clip, a photo, a burst closed or open | `tui/logging/rows.rs` | `Logbook::{rows, under_cursor, move_by, next_unlogged}` | test `a_burst_is_one_row_until_it_is_opened_and_closes_behind_the_cursor`, test `looking_closer_goes_photo_by_photo_and_every_logging_key_works` |
| A picture in the terminal (D40) | `tui/picture.rs`: `Picture`; it asks the terminal once what it can draw | A screen shows and draws it; the two runtimes call `make` after each drawing | test `a_picture_is_made_after_the_drawing_that_asks_and_painted_again_when_uncovered` |
| A clip's readable name, and the names behind the ids it keeps | `cliplog/names.rs`: `clip_name`, `Lists` (people, locations, animals) | Them; the lists' names are looked up each time, never stored | test `a_logged_clip_is_named_by_its_type_subject_size_and_number` |
| The recorded frame rate of a clip, and so slow motion | `probe/recorded.rs`, from the camera's sidecar | `probe::recorded::of_sidecar`, `probe::slowed` | test `a_sony_sidecar_says_the_recorded_rate` |
| Server TUI modules (menu, letters, admin rule) | `MODULES` in `tui/server/app.rs` | `open_module` | test `one_module_table_gives_the_menu_the_letters_the_keys_line_and_the_admin_rule`; `magvault ui --help` names each: test `the_ui_help_names_every_menu_entry_of_both_dashboards` |
| Moving in a list (`↑↓`, `PgUp` `PgDn`, `Home` `End`; D8) | `tui/nav.rs` | `nav::{moves, step, go}`; a form's rows still read `↑↓` themselves | measure `list_moves_by_hand`, test `a_list_is_walked_and_its_ends_hold` |
| Shared keys (F1, `?`, `d`; D8) | `tui/server/keys.rs`, `tui/client/keys.rs` | Nothing: a screen never handles them | measure `shared_keys_in_screens`, test `no_screen_gives_a_shared_key_another_meaning`, test `the_shared_keys_mean_the_same_on_every_screen_at_rest` |
| A server screen's parts | Its folder: `mod.rs` (state, keys), `view.rs` (`screen()` frame and keys line, `help()` text) | `draw()` and `screen_help()` hand over to it | test `every_help_offers_the_about_page_and_f2_opens_it`; review only for the layout |
| The look: the eight colours, how many a terminal shows, the bar under the selected row, the marks (D65) | `tui/look.rs` (`Role`, `depth`, `frame`), and `tui/widgets.rs` over it: `pane`, `header`, `key_words`, `chosen`, `bar`, `look_mark`, `needs_look`, `good` / `bad` / `dim` | The widgets; a line that needs a look is `needs_look`, so only its mark has the look colour; a screen never names a colour, and a list gives its row `sel()` and gets the bar by itself; the accent is never used for a `│` inside a pane | measure `colours_outside_look`, measure `marks_outside_look`, test `the_selected_row_of_the_pane_in_use_is_a_bar_from_side_to_side`, test `the_depth_is_what_the_terminal_says_and_no_color_wins` |
| A question with one yes: its keys and its panel (D65 rule 12) | `tui/question.rs`: `Question`, `answer`, `keys` | Every screen that asks before it acts, on the server and the client | the tests of `tui/question.rs` |
| The project list and its groups: waiting, open, closed (D65) | `tui/projects.rs`: `place` (the order), `draw`, `on_screen` (a project's name) | The Library and the Project manager; both sort by `place` | the tests of `tui/projects.rs` |
| A date or time as a person reads it (`27 Nov 2026`, `17:22`; D65), and a date they type | `time::{date_text, day_text, when, stored_when, now_line, read_date}` | Every screen and list; what is stored stays ISO / UTC | test `a_person_reads_one_form_and_may_type_three` |
| A mag's name on a screen (D65) | `mag::shown`: `on_screen`, `fitted`, `in_project`, and `columns` under `heads` in a list; worked out from D2's name (`mag::names`), which files, cards, logs and commands keep | Every screen; never `cut` of a mag's name | test `in_a_list_the_parts_stand_under_their_heads`, test `a_long_name_gives_up_its_day_first_and_keeps_its_project_and_number` |
| The picture Magvault opens with (D44) | `tui/splash.rs`; the drawings in `share/rhino-*.txt` | `Splash::at_start` in the two runtimes | test `the_rhino_stands_whole_in_the_middle_with_the_name_under_it` |
| A screen's last line: what comes next, F1, the way out (D65) | `tui::widgets::next_keys` | It; a screen gives it what matters now | test `every_keys_line_is_in_the_table_of_letters`, and `geometry` in every screen test (a line too long for its row) |
| A popup's closing line and the help's About line | `tui::widgets::{closes, help_popup}` | Them; a help text has no closing line of its own | test `every_help_offers_the_about_page_and_f2_opens_it` |
| Is this the admin? (the account serve runs as, D5) | `projects::is_admin`, and `projects::running_as_admin(cfg)` for this process | The CLI's `common::require_admin`, the server TUI; never `own_uid().unwrap_or(…)` compared by hand | review only |
| The CLI's small helpers (escaped output, sending requests, a mag by folder or UUID) | `cli/common.rs` | Every CLI command file | review only |
| Commands of the command line (name, help, which side runs them) | `COMMANDS` in `cli/commands.rs` | `dispatch`, `help::command`; a new command is a row, its help text and its line in `help::TOP` | test `the_top_help_lists_every_command_in_the_table_and_no_other`, test `every_command_has_its_help_and_runs_somewhere` |
| Which side a computer is (`/etc/magvault/role`: `server` or `client`; D52) | The packages install it; `shared/setup_rules.rs` names it | `setup::{is_server, is_client}`; the root helper refuses the other side's verbs (`magvault-helper/role.rs`) | test `each_side_runs_its_own_verbs_and_a_strange_role_runs_none` |
| What a new server is made of: its pool's mark and name, its datasets, its folders, its accounts (D68) | `shared/setup_rules.rs`, compiled into both programs | The settings: no code, test or message takes it that the archive is in `/srv/magvault` | measure `server_folder_by_name`, test `every_dataset_comes_after_its_parent_and_only_the_two_tops_are_roots` |
| Who may read a field set, and who may add to it (D86) | `shared/open_reading.rs`, compiled into both programs (what is opened, for reading only); `client/field_sets.rs` (whose set it is, the marks this login keeps) | `client::field_sets` in place of `fieldset::sets`, `client::mark_sent`, `client::set_to_fill`; the helper's `usb-open` | the tests of both files, `tests/two-logins.sh` |
| What stops a setup before it begins: something in the archive's places, a missing account (D85) | `shared/in_the_way.rs`, compiled into both programs | `setup::look` for the first screen, the helper's `setup-pool` and `moved-open` before they change anything | test `whatever_is_where_the_archive_goes_is_seen_and_nothing_else_is`, `tests/new-server.sh` |
| Setting a server up: what is on the computer, which drives, the steps (D68) | `setup/` (`look`, `plan`, `steps`); the root part is the helper's `setup-…` verbs, each of which looks first whether it is done | The screens in `tui/setup/`; `magvault install` | test `every_step_but_the_check_is_a_verb_the_helper_knows`, test `nothing_is_erased_before_the_words_and_the_password` |
| Bringing an older server up to date (D68) | `upgrade.rs` (what the archive's account does) and the helper's `upgrade.rs` (the program, the service) | The same screens, as `Way::Older` in `setup/steps.rs`; `magvault upgrade` is run by the helper only | tests `a_role_as_a_label_and_the_old_sound_are_put_right_once`, `a_folder_outside_zfs_is_said_and_nothing_is_done` |
| That an older server's folders take ACLs (D81) | `upgrade/lists.rs` (which folders, and trying one) and the helper's `lists.rs` (their datasets) | `lists::places`, `lists::tried`; the helper's `lists::of`, `switch_on` | `tests/older-server.sh`, test `the_nearest_dataset_is_changed_and_no_pool_or_zmag` |
| A pool from another server (D69) | What it is: `shared/server_record.rs` (`server.txt`), written by `setup/record.rs`. Looking and opening: the helper's `moved.rs`. Whose files they become: the helper's `owners.rs` | `Way::Moved` in `setup/steps.rs`; `setup/moved.rs` says what was found | tests `numbers_that_change_hands_go_by_numbers_that_nobody_has`, `a_pool_from_elsewhere_mounts_nothing_outside_magvaults_places`, `a_moved_pool_is_looked_into_first_and_opened_with_one_more_enter` |
| What no pool may bring from another computer: sharing, `setuid`, `devices`, `exec` | `shared/zmag_rules.rs` (`SAFE_PROPS`) | The helper: a zmag made or taken in (`zmag.rs`), a server's datasets (`setup.rs`), a moved pool before it is mounted (`moved.rs::safe`) | test `a_folder_that_the_old_server_shared_is_said_once` |
| A root action from the screens behind the bridge (D70) | `bridge/errand.rs`: `wait` outside, `send` inside | `zmag/helper.rs::call_verb`; `needs_password` in every screen that asks | tests in `bridge/errand.rs` |
| Magvault's service started again, and its own drives opened (D70) | the helper's `service.rs` and `moved.rs::open_own` | `Op::Start`: the Dashboard's `o`, `cli/start.rs::open_the_drives` | test `a_stopped_server_is_started_with_a_key_and_a_running_one_is_left` |
| The health lines in plain words, and what to do (D70) | `tui/server/plain.rs` | `tui/server/dashboard.rs` | test `every_line_of_the_health_file_says_what_is_so_and_what_to_do` |
| A docked zmag taken in by itself (D70) | the helper's `docked.rs` | the package's udev rule and `magvault-docked.service` | test `a_zmag_is_waited_for_until_its_last_drive_is_here_or_two_minutes_are_over` |
| Opening Magvault on a server as the archive's account (D68; it stays for administrators: 28 December 2026, D72) | `bridge.rs`, with the one sudo rule of the server's package | `cli/start.rs` | test `sudos_rule_names_the_group_the_account_and_the_program_and_no_shell` |
| Who sits here, for the log and the screens | `projects::person` | It; what a request may do is still the account's (`is_admin`) | review only |
| A password asked for on a screen | `tui/password.rs`: `Pw` (dots, wiped when dropped), `lines`, `question`, `ask` | Every popup that asks for one | test `a_password_is_dots_and_esc_or_ctrl_c_cancels` |
| How much fits on a pool of drives, by layout | `shared/zmag_rules.rs`: `room`, `layouts_for` | A new zmag's form, the setup | test `the_most_common_size_is_taken_and_the_layout_follows_the_number` |
| What the Library reads (projects, mags, clips, exports) | `library::source::Source`: `Database` (read-only; and the screen's own `facts` and `detail`) and the client's `Copy` of the catalogue, both as `library::rows`; one screen read, `tui::library::load` | The CLI's `mags` / `exports`, the server's Library screen; Phase 8 adds the catalogue copy | test `the_screen_reads_projects_mags_clips_and_a_mags_details_from_the_database`, test `the_library_reads_as_the_screen_shows_it` |
| Reads and words the CLI shares with a TUI | Library modules: `cliplog::view`, `zmag::view`, `library::rows`, `util::cut` | Them; the CLI never reads through `tui::` | measure `cli_uses_tui` |
| Test fixtures (a server install, projects, mags) | `src/testkit.rs`, for unit tests and, through the `testkit` feature, the integration tests (`tests/common` adds only what those need) | `testkit::server`, `project`, `mag`, `mag_on_disk` | test `a_test_install_is_a_loadable_server_config_with_a_schema_removed_at_the_end` |
| External programs | `cmd.rs` (`Cmd`) | `Cmd::new(…)` | measure `commands_outside_cmd` |
| The client's ssh (options, key, the one shared connection) | `ssh_args` in `client/transport.rs`, for the gate calls and rsync's `-e` | `Transport` | test `every_ssh_shares_one_connection_through_the_socket_in_the_client_folder` |
| libc and `unsafe` | `sys.rs`, `db/` | Their safe functions | measure `unsafe_outside_sys_db`, measure `extern_c_outside_sys_db` |
| Root actions | The root helper (`magvault-helper`), started by `zmag::helper` | `zmag::helper::run_logged` | review only |
| Operator output | `out.rs` (`say!`, `out!`) and the CLI | Them | measure `prints_in_core` |
| Log lines | `log.rs` (`Log`) | `log.info/warn/error/debug` | review only |
| The words of the screens (issues 49 and 77): none of Magvault's inside, such as sudo or serve | Each screen; the health lines' words are `tui/server/plain.rs` | It | measure `inner_words_on_screens` |
| The words that differ between a screen and what is stored: place, Unsorted, Projects (issue 81; the table is in `docs/glossary.md`) | `tui/words.rs` for texts from below the screens (`on_screen`, and `answer` for serve's), `tui/projects.rs` for a project's name | A screen writes the screen's word; a text it did not write goes through `words` | measure `stored_words_on_screens`, test `a_text_is_said_in_the_screens_words_and_what_is_typed_stays`, test `the_manual_says_the_words_of_the_screens` |
| What a project made in the field is called: "from the field", and "made here" on its computer until the server has it (issue 100) | `projects/store.rs` (`FROM_FIELD`, `Kind::listed`), `client/temps.rs` (`Known::listed_as`) | In a list these; in a sentence the name alone | measure `old_project_words`, test `a_clients_list_says_where_a_project_is_from_in_the_servers_words` |
| Control characters on screen and in the log | `util::esc` | It | test `escapes_controls` |
| Errors and their kinds; which kinds are failures, not refusals | `error.rs` (`Error`, `ErrorKind`, `ErrorKind::is_failure`) | `bail!`, `Error::with`; decide by kind, never by wording | measure `errors_matched_by_text`, measure `text_decisions`, measure `unwrap_calls`, measure `ignored_results`, measure `read_errors_as_defaults` |
| Global state | The documented statics (output sink, log, tool paths, signal flag) | Them | measure `global_statics` |
| The health file | `health.rs` (serve writes it) | `health::read` | review only |
| What other programs read of the database | `catalogue/` (`tables.sql`: `magvault-catalogue/1`) | On the server nothing in Magvault reads it; other programs read the published file, never the live database. A client logs from its own copy (`Transport::catalogue`, `catalogue::copy`, D41) | test `version_1_keeps_every_table_and_column_it_was_published_with`, test `the_catalogue_holds_what_the_server_holds_and_people_only_in_the_fuller_one` |
| Who may enter a mag folder in `mags/` (sealing, D36) | `ingest/seal.rs` | `seal::take_in` (an upload), `seal::close` (every commit and pull-back), `seal::seal_committed` (serve's start) | test `an_upload_is_moved_into_a_folder_of_serves_own_and_a_cut_off_move_goes_on`, test `mags_from_before_are_sealed_once_at_the_start_and_unknown_folders_are_left` |
| Who has access: the people and shared computers, their accounts' names, numbers and flags (D72) | The rules: `shared/access_rules.rs`. The record `users.txt`: `access/`. The accounts, their folders and groups: the helper's `access.rs` | `access::{read, keep, new_account}`; the accounts change only through the helper's `access-…` verbs | tests `a_second_john_is_never_the_first_one`, `the_file_reads_back_and_one_wrong_line_refuses_it_whole`, `what_a_person_runs_is_found_by_the_login_it_began_with` |
| sshd's lines for the accounts of D72, and whether sshd lets them in (Forgejo issue 70) | The helper's `sshd.rs`; what is in the way is kept in `/etc/magvault/door-shut` | `open_door` (the setup's door, a moved server's people, before every code and every new account); `keys_only` (before a password, Forgejo issue 71); the screens: `access::door_shut` | tests `a_server_that_limits_who_may_log_in_has_to_name_both`, `sshd_that_would_not_ask_magvault_is_said`, `any_way_in_beside_the_key_is_seen` |
| A second password beside sudo's, on its way to the root helper (Forgejo issue 71) | `shared/access_rules.rs`: `NEW_PASSWORD`, `new_password` | `Secret::with_new`; the helper's `access-password` | test `a_new_password_is_known_by_its_name_and_the_openers_is_never_taken_for_it` |
| Giving access, changing it and taking it away: which step comes when (D72) | `access/steps.rs` (`let_in`, `change`, `take_away`), over the helper's verbs in `access/root.rs` | `Hands::take`; `join::admit` for a computer at the door | test `a_key_comes_last_on_the_way_in_and_root_first_on_the_way_out` |
| A waiting code and the computer that comes with it (D72) | `join/door.rs`: the program that holds the `Door` holds the code, and nothing of it is written but the public key | `Door::{open, look, let_in, refuse}`; the new computer: `join::ask::join`, `join::keep` | tests `a_code_lets_one_computer_in_and_the_second_hears_that_it_is_used`, `a_code_ends_with_its_time_its_screen_or_its_computer`, `it_believes_only_a_server_that_proved_it_knows_the_code` |
| What a person's account may run when it logs in (D72) | `cli/shell.rs`: Magvault is their login shell | sshd starts it | its tests |
| Who may change projects (D72) | The system's two groups, read by `access::producers`; for a key of before, `producer_keys` | `jobcard::producer_keys` | test `a_producer_is_in_one_of_the_two_groups_and_has_such_an_account` |
| Which programs may read the archive, and where (D36: the groups, the refused accounts, the entries) | `shared/reader_access.rs`, `readers.rs` | `readers::access`, `readers::let_in` (serve, each new mag); changes only through the root helper's `readers-…` verbs | test `an_account_that_writes_or_uploads_is_never_a_reader`, test `a_walk_lets_the_group_in_but_not_through_links_or_into_the_internal_folder` |
| What a program on another machine may copy (D36: reader keys, their folders and limits, their forced command) | `keys/reader.rs`, `keys/reader_gate.rs` | `reader::add`, `reader::set`, `keys::revoke` (serve, on the admin's requests); `reader::tidy_mailbox` (serve, a revoked key's folder); `reader::Reads::parse`; the account `magvaultreader` and its mailbox only through the root helper's `readers-add` | test `a_copy_goes_to_its_folder_with_the_word_taken_off`, test `everything_else_is_refused`, test `a_newer_or_broken_line_gives_less_never_more`, test `a_reader_key_copies_its_folders_only_one_at_a_time_and_leaves_its_lines` |
| A request for a cold mag, a person's (D66) or a program's (D36): its rules, its end, what it needs | `zmag/asks.rs` | `asks::ask`, `asks::cancel`, `asks::expire` (serve only); before the question: `asks::needs`; which zmags hold a mag: `asks::holders` | test `a_cold_mag_is_asked_for_once_and_others_are_refused_with_the_reason`, test `a_request_is_cancelled_or_expires_and_a_running_pull_is_left_alone` |
| Reading a zmag's copy again: when the admin asks, and when a cold pull does not match | `zmag/check.rs`; the stored hashes against the files on the zmag: `check::reread` | `check::ask`, `check::stop`, `check::tick` (serve only); how many wait: `ZData::checks_of` | test `every_copy_is_checked_one_a_pass_and_a_damaged_one_no_longer_counts` |
| Which program may ask for a cold mag, and where its requests are (D36) | `projects/askers.rs`; a reader key's right in `keys/reader.rs` | `askers::asking` (the spool pass), `askers::may_ask`, `Reads::with_pulls` | test `a_programs_folder_is_its_own_and_a_client_keys_is_serves`, test `a_reader_key_asks_for_mags_with_the_right_and_for_nothing_else` |
| The daily snapshots (D36: their names, how many stay, which datasets) | `shared/snapshot_rules.rs`, `src/bin/magvault-helper/snapshots.rs` | `snapshots::read`, `View::choice`; taken and destroyed only by the helper's `snapshots-…` verbs, for the datasets in `/etc/magvault/snapshots.conf` | test `only_the_timers_own_names_are_daily_snapshots`, test `the_seven_newest_stay_and_so_do_held_ones_and_other_peoples` |
| A POSIX ACL entry | `shared/acl.rs` | `acl::group_gives`, `acl::set_group`, on an open file, never a path (the `bins grant` command still runs `setfacl`) | test `an_entry_is_put_in_and_what_the_mask_holds_back_stays_held_back` |
| Events for outside scripts | `events.rs` | `events::record`, `events::problem` | test `an_event_file_reads_back_with_its_fields_on_one_line_each` |
| Configuration and paths | `config/` | `cfg.paths`, `cfg.settings` | review only |
| What the TUI does that the CLI does not | `docs/tui-cli-parity.md` | A CLI path, or a recorded gap there | review only |

### Checks with no single owner

These keep the code small and readable everywhere, so no one module owns them:
measure `rework_markers`, measure `functions_over_100_lines`, measure `functions_over_60_lines`,
measure `files_over_800_lines`, measure `dated_comments`, measure `modules_without_doc`,
measure `modules_without_unit_tests`, measure `e2e_fixed_sleeps`, measure `bool_parameters`.
