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
    RES[(".results/…")]
    SERVE["serve"]
    DB[("SQLite database")]
    MAGS[("mags/ (magcard, ASC MHL)")]
    PROX[("proxies/")]
    BINS[("bins/ (exportcard.txt)")]
    ENC["encoder worker"]
    ZW["zmag worker"]
    ZM[("zmags (ZFS, 2–12 drives, parity)")]
    STUI["server TUI / CLI"]
    HELP["magvault-helper (root, sudo)"]
    EVF[("events/ (D29)")]
  end

  EXT["outside scripts<br/>(group magvault-scripts)"]

  CI -- "rsync over ssh (rrsync -wo)" --> GATE --> SPOOL
  CUI -- "requests, gate verbs" --> GATE
  GATE -- "answers, results" --> CUI
  GATE -. "proxies (rrsync -ro)" .-> PROX
  SPOOL --> SERVE
  STUI -- "request files (.producer/)" --> SERVE
  SERVE --> RES --> GATE
  SERVE --> DB
  SERVE --> MAGS
  SERVE --> BINS
  SERVE --- ENC --> PROX
  SERVE --- ZW --> ZM
  STUI -. "read-only" .-> DB
  STUI -- "pool and drive actions" --> HELP --> ZM
  CUI -- "USB format / clean" --> HELP
  SERVE -- "event files" --> EVF -. "read" .-> EXT
```

## Repository layout

| Path | What lives there |
|---|---|
| `src/main.rs`, `src/lib.rs` | The binary is a thin entry into `cli::run`; everything else is the library (`lib.rs` also holds `testkit`, the test fixtures). |
| `src/bin/magvault-helper/` | The root helper: the only code that runs as root (USB format / clean, zmag create, scrub, replace, SMART, snapshots). Checks every argument itself. |
| `src/shared/` | Rules compiled into both binaries (`rules.rs` for USB, `zmag_rules.rs` for zmags), so the helper never refuses what the program offers. |
| `src/cli/` | Argument parsing, help text, one file per command group. |
| `src/tui/` | ratatui front ends: `client/`, `server/` (one folder per screen: `project_manager`, `encoder`, `logging`, `library`, `bins`, `settings`, `logs`, `clientkeys`, `zmag`, `profiles`; the module table `MODULES` in `app.rs`), shared `widgets`, `input`, `library`, `settings`. |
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
| `log.rs`, `logretention.rs`, `logview.rs` | Daily log files `logs/YYYY-MM-DD.log`; their retention; reading them for the Logs viewer. |
| `health.rs` | The health file for outside monitors (PLAN.md D34): serve judges what is wrong now and writes `app-health/1`; readers (`status --check`, the gate's `health`, the dashboard) read it with the 5-minute rule. Also checks that no archive dataset is shared (D38). |
| `events.rs` | Event files for scripts outside Magvault (PLAN.md D29): owns `event_outbox`; steps record their event, serve writes them into the `events:` folder. |
| `textfile.rs`, `time.rs`, `util.rs`, `hash.rs` (and `hash_consts.rs`), `mhl.rs` | `key: value` files and atomic writes; UTC time; small helpers; SHA-256 and C4 (with their constant tables); ASC MHL. |
| `interrupt.rs` | Ctrl+C and SIGTERM: a flag that long loops (ingest, serve) check, so they stop cleanly and clean up. |

**Mags and ingest**

| Module | Responsibility |
|---|---|
| `discover.rs`, `probe.rs`, `camera_meta.rs`, `cardinfo.rs`, `profiles.rs` | Find camera cards, walk and ffprobe them, guess the camera and shoot day, summarise against project requirements; camera / encoder profiles (files, no table). |
| `ingest/` | The pipeline stages: check → copy (rsync) → hash / verify → cards (magcard, MHL) → commit (one transaction, staging folder renamed into `mags/`). Server-side manual ingest lives here too. |
| `mag/store` | Owns `mags`, `clips`, `files` and clip tags / people. |
| `magcard.rs`, `catalog.rs`, `reconcile.rs` | The `magcard.txt` format; the magcard as the database renders it; reconcile (the database wins for metadata). |
| `cliplog/` | Clip logging fields, serve's side of Logging requests (database first, then the magcard's `# logging` section), and `view`: what the Logging screen and `magvault logging` read. |

**Client side**

| Module | Responsibility |
|---|---|
| `client/` | Transport to the gate, client ingest, sync of pending mags, the staging cache, temp projects, caches of what the server publishes, client issues sent to the server log. |
| `fieldset/` | Field USB backup sets (master / slave, `magvault-backup.txt`), drive listing, Prepare and Clean, calling the helper through sudo. |

**Server side**

| Module | Responsibility |
|---|---|
| `gate.rs` | Forced command of every client SSH key: upload spool (`rrsync -wo`), proxy download (`rrsync -ro`), results, and the small verbs (projects, job card, library). Never writes the database. |
| `serve.rs` | The server daemon: commits uploaded mags, applies every request spool in sequence, publishes results, writes the event files, runs log retention, hosts the encoder and zmag workers. |
| `projects/` | Projects and their log (`store`), the request / outcome files and their checks, applying requests (admin-only actions refused for other accounts), producer job cards, client assignment pull-back. |
| `encoder/` | The encoder queue (`queue` owns its tables), settings and backend (CPU / VAAPI), the ffmpeg runner, the worker thread in serve that makes 320p proxies: on VAAPI each clip is decoded, scaled and encoded on the card, decoded on the CPU only for a format the card cannot decode, and run on the CPU profile only when both fail. |
| `library/` | Exports (`store`), `exportcard.txt` in `bins/<name>/`, cold-pull requests, the Export bins scan, and what the gate answers a client's Library. |
| `zmag/` | Zmags (ZFS cold storage, 2 to 12 drives in one parity group, D33): read pools / status / snapshots / SMART / raw drives, `store` for `zmags`, `placements`, `copy_jobs`, `failing_drives`; the serve worker (whole-mag rsync, hash check, auto-backup, cold pulls) and the multipath path watch beside it; requests; the helper calls; `view`: what the Zmag manager and `magvault zmags` read. |
| `keys/` | Client SSH keys (`client-keys.txt`, public keys only), what sshd reads through `authorized-keys`, the generate-and-hand-over flow. |
| `init.rs` | `magvault init`: config directory, data roots, starter profiles, database. |

## How data and control flow

- **Card to server (client ingest).** The client TUI or CLI probes a card, the operator confirms
  the details, rsync copies it into the client's staging (or onto a field set) with hashes
  checked, then rsync uploads it through the gate into `<incoming>/.clients/<label>/<folder>/`
  with a `.ready` marker. `serve` verifies it, commits it in one transaction (rename into
  `mags/`, rows in the database, a 320p encoder job) and writes `.results/<label>/<folder>.result`,
  which the client reads back through the gate and marks the mag synced.
- **Every server-side change is a request.** The server TUIs open the database read-only. An
  action becomes a request file (`format: magvault-request/1`, numbered with `seq:`) in a spool:
  `.admin/` for the admin (the account serve runs as; 0700, the only source of admin-only actions), `.producer/` for other local accounts (3770: sticky, so no account moves another's file), `.clients/<label>/jobcard|library/` for client keys (written
  by the gate). `serve` applies each in order inside a transaction and answers
  `magvault-outcome/1`. Admin-only actions (encoder, settings, keys, zmags) are taken only from
  `.admin/`; a request that is a link or has more than one link is refused. Every outcome is
  logged.
- **Magcard and database.** `magcard.txt` travels with the mag; its manifest is fixed at ingest.
  The database is the authority for metadata: Logging and reconcile rewrite the magcard from
  the database (keeping one `.backup`), never the other way round.
- **Field sets.** On a client, a master and a slave USB drive hold copies of mags until they reach
  the server; `magvault-backup.txt` on each drive lists them. Formatting and cleaning go through
  the root helper.
- **Proxies.** The encoder worker writes 320p proxies under `proxies/db/<mag folder>/`, the
  camera's relative paths kept. Clients pull them read-only through the gate into their proxy
  cache for the Library.
- **Events (D29).** A step records its event in `event_outbox`, inside its own transaction where
  it has one (a commit, a Logging sign-off, an export start, a drive-failing request) and just
  after it otherwise (a finished encode or zmag copy, a reconcile finding, a lost path). Every
  2 s serve writes the pending ones as `magvault-event/1` files into the `events:` folder (0640
  in a 2750 folder) and deletes the rows; files go after 30 days. Nothing reads the folder back.
- **Exports and cold pulls.** The Library writes export requests; serve keeps the export in the
  database and rewrites `bins/<name>/exportcard.txt`. Clips of mags not online become cold-pull
  requests for the Zmag manager.
- **Zmags.** The zmag worker in serve records mounted zmags, writes each zmag's
  `magvault-zmag.txt`, and copies whole mags by rsync into `<zmag>/mags/<folder>/`, then checks
  every file against its stored SHA-256 before the placement counts. Pool and drive actions go
  from the TUI to the root helper with the sudo password, every time.
- **Logs.** Every process appends to the daily log; clients queue their issues and the gate
  hands them to serve to log. The Logs viewer reads the files, never the database.

## Entry points

| What | Where |
|---|---|
| `magvault` / `magvault --help` | `src/main.rs` → `cli::run` → `cli/mod.rs` dispatch (server or client group by config mode). |
| `magvault serve` | `serve.rs`: the daemon (systemd `magvault-serve` on the server). |
| `magvault gate` | `gate.rs`: run by sshd as each client key's forced command, never by hand. |
| `magvault authorized-keys <user>` | `keys/`: sshd's `AuthorizedKeysCommand`. |
| `magvault ui` (or no command on a client terminal) | `tui/client/run.rs` or `tui/server/run.rs`. |
| `magvault ingest`, `sync`, `usb`, `projects`, `encoder`, `status`, … | `cli/*.rs`, each a thin front end over the library module of the same name. |
| `magvault bins`, `logs`, `settings`, `zmags` | `cli/bins.rs`, `logs.rs`, `settings.rs`, `zmags.rs` (views and requests) and `zmags_root.rs` (the helper through sudo): the screens' commands, sending the same requests and reading the same data (`library::bins`, `logview`, `config::roots`, `zmag::view`, `zmag::helper::run_logged`). |
| `magvault keys`, `logging`, `mags`, `exports`, `profiles` | `cli/keys.rs` (`keys`, `keys::handover`), `cli/logging.rs` (`cliplog::set_field`, `cliplog::view`), `cli/library.rs` (one `Lib` over the server's database and serve, or a client's gate: the same `library::gate` texts), `cli/profiles.rs` (`profile_edit`). |
| The Profile Editor | `tui/server/profiles/` (the screen) over `profile_edit.rs` (types, drafts, checks, in-place save and delete, logged under `profiles`), which reuses `profiles::parse_camera` / `parse_encoder` so a saved file is one every reader loads. |
| `magvault-helper <verb>` | `src/bin/magvault-helper/`: only through `sudo -k` (or as root). |
| Tests | `tests/run.sh fast` per commit, `tests/run.sh full` before a push. |

## Configuration, state and secrets

| Kind | Where |
|---|---|
| Which config | `--config <dir>`, else `MAGVAULT_CONFIG`, else `~/.config/magvault/config-dir`, else `/etc/magvault/config-dir`. |
| Paths | `<config>/path.conf`: the data roots (mags, db, proxies, bins, logs, incoming, profiles, …) and the optional `events:` folder (D29; `imports:` comes with D31); on a client also staging, the proxy cache and the server host / user. |
| Settings | `<config>/magvault.conf` (debug, encoder, log retention, producer keys, zmag auto-backup, …); camera and encoder profiles in `<config>/cameras/`, `<config>/encoders/`. |
| State (server) | The SQLite database in the db root (schema 5; written by serve, server ingest, reconcile and init only); `mags/`, `proxies/`, `bins/`, the spools and results under `incoming/`, `logs/`, `events/`; zmags under `/mnt/zmags/<name>/`. |
| Accounts and groups (server) | `magvault` (the admin; serve; group `render` for VAAPI), `magvault-producer` (Project manager, reads the database), `magvaultclient` (every client key, through the gate), the spool group `magvault-spool` (may write mag files), and `magvault-scripts` for outside scripts (reads `events/`, never in `magvault-spool`). From Phase 10 (PLAN.md D32): one system user per key (`mg_<label>`) instead of `magvaultclient` and `magvault-producer`, with the groups `magvault-producers` (projects) and `magvault-admins` (system, zmags and destructive work) as independent flags. |
| State (client) | Staging, the caches of server data (`*.cache`), the proxy cache, `issues.pending`, field sets on their drives. |
| Secrets | A client's SSH private key lives only on that client; the server keeps public keys only (`<config>/client-keys.txt`). A key generated on the server is shown once and written to a file or USB drive, never stored. sudo passwords are typed each time and never stored or logged. There are no other secrets. |

## Rules that tell you where to look

- A table is read and written only by its store module (`mag/store`, `projects/store`,
  `library/store`, `encoder/queue`, `zmag/store`, `events` for `event_outbox`).
- External tools only through `cmd.rs`; libc only through `sys.rs`; root only through the helper.
- A TUI screen has its state and keys in `mod.rs`, drawing in `view.rs` (with `screen()`, its
  frame and keys line, and `help()`, its F1 text), data loading in `data.rs`; the loop's work
  is an `Action` handled in `run.rs`. A screen's data comes from a library module
  (`cliplog::view`, `zmag::view`), so the CLI never reads through the TUI.
- The shared keys (F1, `d`, and from Phase 8 the rest of D8) are handled once, in
  `tui/server/keys.rs`, before the screen's own keys, unless the screen is taking text.
  A new module is a row in `MODULES` (its dashboard letter, name and who may open it).
- The server TUI sends requests to serve through one tracker (`tui/server/requests.rs`): a
  batch waits, one at a time; a screen may keep a request for the next batch or send one
  without waiting. While a batch waits, a key that would send is refused with one message.
- A logging field is a `cliplog::Field` with its kind; the screen, the command and the card
  read and write it through `ClipLog`. A new field is added there first.
- serve's state is `gate::ServeState`; its wire words (`serve alive`, `serve down: …`,
  `serve state unknown: …`) are written and read only there.
- Anything a TUI does has a CLI path or a recorded gap in `docs/tui-cli-parity.md`.
