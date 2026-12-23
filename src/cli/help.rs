//! Help text (PLAN.md "CLI and scripting" / Help): `magvault --help` lists commands only,
//! grouped, one line each; `magvault <command> --help` and `magvault help <command>` show
//! one command: purpose, flags, one example.

pub const TOP: &str = "\
magvault — archive and retrieval for camera media mags

USAGE
  magvault [--config <dir>] <command> [options]
  magvault <command> --help      purpose, flags and an example (or: magvault help <command>)

SERVER COMMANDS (config without `mode: client`)
  init        create a config directory, roots, profiles and the database (client: --mode client)
  ingest      verified copy of a camera card into mags/, with magcard, ASC MHL and database
  reconcile   compare magcards with the database (database wins for metadata)
  serve       commit mags uploaded by clients; runs the encoder queue
  encoder     the encoder queue: status, pause, retry, cancel, priority, ad-hoc jobs (admin)
  gate        forced command for a client's SSH key (not run by hand)
  authorized-keys  the client keys for sshd's AuthorizedKeysCommand (not run by hand)
  project-log requirement warnings and other notes logged to a project
  bins        the exports under bins/: status, one export's card and folder (read-only)
  logging     log clips: a mag's clips and their fields, set, complete, revert
  profiles    camera and encoder profiles: list, show, set, new, copy, delete (admin)
  keys        client keys: list, add a public key, generate a pair, revoke (admin)
  zmags       the Zmag manager: zmags, copies, evict, bin, auto-backup, pool actions (admin)
  readers     programs on this server that may read the archive: list, add, remove (admin)

CLIENT COMMANDS (config with `mode: client`)
  ingest      card to local staging, field set or server; sent to the server
  sync        send pending mags to the server and mark them synced
  usb         field backup sets: status, prepare, clean
  staging     local staging: what waits, what is on the server, clear by hand
  jobcard     a project's requirements (Job card); a producer key may change them

BOTH
  ui          the terminal UI (on a client also `magvault` alone, on a terminal)
  status      the dashboard as text (client: server, role, pending; server: serve, queue)
  about       the version and commit, licence, and the third-party software with licences
  cards       list detected camera cards
  projects    projects and requirements; Project manager requests (server)
  mags        the Library's mags and clips (320p proxies; a client pulls them)
  exports     export lists: new, add clips, start (cold mags are pulled back)
  locations   shoot locations for mag folder names; add, retire (server: admins, producers)
  people      the people list (camera operators, people on clips); add, correct (server)
  logs        the daily log, newest first, by module and level; --follow
  settings    path.conf as the Settings screen edits it (server roots: admin)

GLOBAL
  --config <dir>   config directory (else MAGVAULT_CONFIG, ~/.config/magvault/config-dir,
                   /etc/magvault/config-dir)
  --verbose, --debug   DEBUG lines in the log for this run (else `debug: yes` in magvault.conf)
  --version        print the version · --help, -h  this text
";

pub(super) const INIT: &str = "\
magvault init — create a config directory

Creates path.conf, the data roots, starter profiles and (server) the database. Running it
again on an existing config only fills in what is missing.

FLAGS
  --root <dir>        data directory for a new path.conf (required the first time)
  --mode client       create a client config (local staging, logs, server link) instead
  --server <host>     client: server host written to path.conf
  --write-pointer     remember the config dir in ~/.config/magvault/config-dir

EXAMPLE
  magvault --config /srv/magvault/config init --root /srv/magvault --write-pointer
";

pub(super) const INGEST: &str = "\
magvault ingest — verified copy of a camera card

Probes the card (the path given, or the one detected card), shows the guesses, asks before
copying, hashes every file (SHA-256) and verifies the copy. Server: into mags/ with
magcard.txt, ASC MHL and database rows (a queued 320p job for every mag with clips, in
any project). Client: to local staging (or the
field set), then to the server, which verifies again and commits. The mag's folder name
(shoot day, location, camera, kind) is fixed for good: before a shoot, follow
docs/sop/field-shoot.md.

USAGE
  magvault ingest [<card path>] --project <name> [options]

FLAGS
  --project <name>       the open real project with this name, else a known temp project
                         (T), else a NEW temp project (needs --require-fps). Ingest never
                         creates a real project (that is the Project manager's job)
  --project-id <uuid>    an existing open project (real or temp)
  --location <name>      where the card was mainly shot: a name on the locations list
                         (`magvault locations`); asked for when not given, and --yes
                         refuses without it. It goes into the mag's folder name
  --operator <name>      the camera operator: a name or id on the people list (`magvault
                         people`); asked for when not given; may stay unset (say who in
                         --notes)
  --camera <id>          camera profile (default: guessed from the card)
  --format <v>           file format from the camera profile (default: profile default)
  --gamma <v>            gamma from the camera profile
  --gamut <v>            gamut from the camera profile
  --shoot-date <date>    YYYY-MM-DD (default: earliest media date)
  --notes <text>         mag-level notes
  --model <name>         camera model as you name it (default: the model the card's live
                         media names, shown as \"model hint\"; stored on the mag card)
  --require-fps <n>      NEW temp project: frame rate 24, 25, 30, 50 or 60 (required)
  --require-resolution <r>  NEW temp project: 4K, HD or SD (optional)
  --require-gop <g>      NEW temp project: intra or long-GOP (optional)
                         (a card that does not meet the project's requirements is
                         ingested with a warning; the mismatch is logged to the project)
  --mixed-ok             accept a card whose clips name more than one camera (otherwise
                         ingest asks, and --yes refuses)
  --allow-empty          ingest a card with no clips, its files only (otherwise ingest
                         asks, and --yes refuses)
  --force                (client) ingest a card this client already dumped again, as a new
                         mag (otherwise ingest warns \"already dumped\" and asks; --yes
                         refuses)
  --yes, -y              accept the guesses and the single detected card; no prompts
  --scan-root <dir>      look for cards in the folders of <dir> instead of mounts (repeatable)

CLIENT ONLY
  --via staging|set|direct   staging (default): card → local staging → server;
                             set: card → field set master → slave → server;
                             direct: card → server, no local copy
  --mirror-set               also copy to the field backup set
  --set <label>              which field set, if several are mounted
  --no-sync                  do not contact the server now; the mag stays pending

EXAMPLE
  magvault ingest /media/dit/A7SIII_128 --project ACME_Campaign_2025 --location Maasai-Mara
";

pub(super) const RECONCILE: &str = "\
magvault reconcile — compare magcards with the database

The database wins for metadata: a differing magcard is backed up and rewritten. Manifest,
file and orphan-folder differences are reported (exit code 1), never repaired.

USAGE
  magvault reconcile <mag>... | --all [--verify-hashes]

A mag is named by its display name in any of its projects, its folder or its UUID.

FLAGS
  --all              every mag, plus folders in mags/ that have no database record
  --verify-hashes    re-hash files against the stored SHA-256

EXAMPLE
  magvault reconcile --all --verify-hashes
  magvault reconcile 2026_12_03_Bamba_FX6_Mag04
";

pub(super) const SERVE: &str = "\
magvault serve — commit mags uploaded by clients

Watches the client spool (mags/.incoming/.clients), verifies each upload against the
SHA-256 in its magcard, then commits it like a server ingest. Publishes the lists for
clients. Applies Project manager and Encoder requests. Runs the encoder queue in its own
thread: one job at a time, 320p proxies into proxies/db/<mag>/ (GPU profile when the VAAPI
device works, else CPU; GPU decoding first, CPU only as the fallback), ad-hoc jobs into
custom_encode/. Without ffmpeg, jobs stay queued (WARN). Runs until Ctrl-C.

Every 60 s it also rewrites the health file for monitors, /run/magvault/health (app-health/1;
the folder comes from the unit's RuntimeDirectory=magvault; MAGVAULT_HEALTH_FILE names
another path).

SETTINGS (magvault.conf)
  encoder: gpu|cpu                 default gpu
  default_profile_320p             CPU profile (default-320p)
  default_profile_320p_gpu         VAAPI profile (default-320p-gpu)
  vaapi_device                     default /dev/dri/renderD128
  ffmpeg                           path, when ffmpeg is not on PATH

FLAGS
  --once    one pass, then exit

EXIT STATUS
  78 not set up: no database at the path.conf's db root (run magvault init); the unit's
  RestartPreventExitStatus=78 keeps systemd from starting it again and again

EXAMPLE
  magvault --config /srv/magvault/config serve
";

pub(super) const GATE: &str = "\
magvault gate — forced command for a client's SSH key

Reads SSH_ORIGINAL_COMMAND and allows only: upload into this client's spool (rrsync -wo),
commit <folder>, status <folder>, projects, requirements, cameras, health, ping, log. Everything
else is refused. Put it in
the client's authorized_keys line; it is not run by hand.

EXIT STATUS
  0 answered · 1 failed · 3 refused (a command this key may not run)

FLAGS
  --spool <dir>      the server's client spool (mags/.incoming/.clients)
  --results <dir>    the server's answers for clients (event_folder/answers)
  --client <label>   this client's name (letters, digits, '-')
  --rrsync <path>    rrsync to run for uploads (default /usr/bin/rrsync)

EXAMPLE
  restrict,command=\"/usr/local/bin/magvault gate --spool /srv/magvault/mags/.incoming/.clients --results /srv/magvault/event_folder/answers --client dit-a\" ssh-ed25519 AAAA… dit-a
";

pub(super) const ABOUT: &str = "\
magvault about — the About page: version, licence, third-party software

The rhino, the version and the commit it is built from, copyright and licence (Apache 2.0),
where to find more, then every Rust crate Magvault is built from with its licence, SQLite,
and the tools it runs (rsync, FFmpeg, OpenZFS, OpenSSH, smartmontools, util-linux, sudo).
Needs no config. The TUI shows the same from its help: F1, then a.

EXAMPLE
  magvault about
  magvault --version        just the version and the commit: magvault 0.1.0 (4a9d61a)
";

pub(super) const CARDS: &str = "\
magvault cards — list detected camera cards

Checks mounted filesystems under /media, /run/media and /mnt for camera layouts and shows
each card with its layout, guessed camera, file count and size. Field backup drives and
mag folders are never listed.

FLAGS
  --details           each card's summary, as Ingest shows it before a pull: shoot date,
                      clips, total size, frame rate, resolution, GOP (nothing is copied)
  --scan-root <dir>   treat each folder in <dir> as a mounted volume (repeatable)

EXAMPLE
  magvault cards --details
";

pub(super) const STATUS: &str = "\
magvault status — the dashboard as text (read-only)

CLIENT: the server (ready, committer down, offline or none configured, with the reason),
this key's role (producer or operator; the last known one when the server is offline) and
the mags that wait for the server (local staging and each mounted field set).

SERVER: serve (alive, or down and why), the projects (open real, temp, closed; the mags
waiting in temp projects) and the encoder queue (queued jobs, paused, the running job).

FLAGS (server)
  --check             only the health file (/run/magvault/health, as monitors read it):
                      `ok` and exit 0, one `problem:` line each and exit 1 (a file missing
                      or older than 5 minutes is `serve not running`), exit 2 unreadable

FLAGS (client)
  --scan-root <dir>   treat each folder in <dir> as a mounted volume (repeatable)

EXAMPLE
  magvault status
  magvault status --check
";

pub(super) const SYNC: &str = "\
magvault sync — send pending mags to the server (client)

Checks each pending mag's camera values against the server's profiles (nothing is
uploaded when the server would refuse them), re-verifies it (local staging and mounted
field sets) against its stored SHA-256, uploads it and waits for the server to commit.
Then a set mag is marked synced on both drives; a staged mag is marked on the server and
removed from staging once two backups exist (server + field set). Exit code 1 if anything
failed or a set needs both drives mounted.

FLAGS
  --set <label>       only this field set
  --scan-root <dir>   field-set drives as folders in <dir> (tests; repeatable)

EXAMPLE
  magvault sync
";

pub(super) const USB: &str = "\
magvault usb — field backup sets (client)

A set is one master and one slave USB drive. Prepare formats the whole drive as ext4
(sudo); Clean deletes the mags of a fully synced set and keeps the set.

USAGE
  magvault usb status
  magvault usb prepare                                      interactive: master, then slave
  magvault usb prepare-master --device <dev> --label <SET> [--yes]
  magvault usb prepare-slave  --device <dev> [--set <SET>] [--yes]
  magvault usb clean [--set <SET>] [--yes]

FLAGS
  --device <dev>      whole USB disk, e.g. /dev/sdb (never an SD card slot or camera card)
  --label <SET>       set label: A-Z, 0-9, '-', up to 12 characters
  --set <SET>         which set (if several are mounted)
  --yes, -y           skip the confirmation (sudo still asks for the password)
  --scan-root <dir>   drives as folders in <dir> (tests; repeatable)

Rules: mount the smaller drive first and prepare it as master; a smaller slave is refused,
a larger one is limited to the master's size; Prepare is blocked while mags are pending;
Clean only when every mag is synced and both drives are mounted.

EXAMPLE
  magvault usb prepare-master --device /dev/sdb --label FIELD-A
";

pub(super) const UI: &str = "\
magvault ui — the terminal UI

Server (no `mode: client`): a read-only dashboard and the Project manager (m). The
producer logs in to the server as `magvault-producer` and runs `magvault ui`; the
database is read-only for that account, and every change is a request that serve applies
and logs with the account (the admin sees the same screens). Project manager keys:
n new real project, e edit name / requirements, a approve a temp (T) as real, m merge a
temp into a real project, c close / reopen, r refresh, d details, Esc dashboard, F1 help.
The admin also has the Encoder (t; not the producer): the queue with progress, waiting and
failed jobs and the default profiles; p pause / resume, r retry, c cancel, u re-queue,
+/- priority, n new ad-hoc job (mag → whole or files → profile), e Profile Editor.
The other modules: Logging (g), Library (l), Export bins (e), Logs (v); the admin's Settings
(s), Key module (k), Zmag manager (z) and Profile Editor (p). Each has its command.

Client:

Client dashboard (server connection, local staging and field sets, recent activity) and
the Ingest screen: detected cards, project, camera details, targets (local staging,
server, field set as one row), Pull; the Prepare popup (o) and the Clean popup (c). It
runs the same code as `ingest`, `sync`, `usb prepare-master/-slave` and `usb clean`,
inside the TUI: a progress bar while copying, the sudo password asked in a prompt (never
logged). `magvault` with no command opens it on a terminal.

KEYS
  Esc back to the dashboard (closes a popup)   q quit (dashboard only)
  ←→ or Tab / Shift+Tab pane   ↑↓ item   Enter pick / toggle   F1 help for the screen
  dashboard: i Ingest, j Job card, g Logging, l Library, h server dashboard,
             s Settings, r refresh
  job card: ↑↓ project, e change it (producer key only), r refresh
  ingest: n new temp project (name + frame rate; resolution, GOP, notes optional),
          r rescan, p pull, o Prepare, c Clean, l log; in 3 Project (or its list):
          e edit, Del delete a local temp that has no mags (delete asks first)
  both: y sync pending mags, d show / hide details (paths, UUIDs, device names)
  while a pull runs: x or Ctrl-C aborts it

FLAGS
  --scan-root <dir>   cards and field drives as folders in <dir> (tests, demos; repeatable)

EXAMPLE
  magvault ui
";

pub(super) const PROJECTS: &str = "\
magvault projects — projects and requirements; the Project manager on the command line

SERVER (read-only database; every change is a request that serve applies and logs with
the account that sent it; the answer is printed, or the reason it was refused):
  magvault projects [--all]                 open projects (--all: closed too), (T) = temp
  magvault projects show <project> [--all]  kind and state, requirements, notes, dates, its
                                            mags and its latest 8 log lines (--all: every one)
  magvault projects create <name> --require-fps <n> [--require-resolution <r>]
                        [--require-gop <g>] [--notes <text>]      a real project
  magvault projects merge <temp> --into <real>   the temp's mags move to the real project
                        (320p jobs queued, cards rewritten); the temp is closed
  magvault projects approve <temp> [--name <new name>]   the temp becomes a real project
  magvault projects rename <project> --name <new name>
  magvault projects requirements <project> [--require-fps <n>] [--require-resolution <r>]
                        [--require-gop <g>]          later ingests only; old mags stay
  magvault projects close <project> | reopen <project>
  --wait <seconds>      how long to wait for serve's answer (default 30)
A project is named by UUID or name (any letter case). serve must be running.

CLIENT: the server's open projects (cached when it cannot be reached) plus the temp
projects this client created that the server does not have yet.

Client temp projects (T). Name and frame rate are required; a name already used by
any project this client knows (any letter case) is refused. A temp can be edited or
deleted only while it is local and has no mags; once a mag is assigned it is locked, and
after it reaches the server the producer renames or merges it in the Project manager.
Real projects are made only in the Project manager on the server.

USAGE
  magvault projects
  magvault projects new <name> --require-fps <n> [--require-resolution <r>]
                        [--require-gop <g>] [--notes <text>]
  magvault projects edit <name|uuid> [--name <new name>] [--require-fps <n>]
                        [--require-resolution <r>] [--require-gop <g>] [--notes <text>]
  magvault projects delete <name|uuid> [--yes]

EXAMPLE
  magvault projects new \"Night unit\" --require-fps 25 --require-resolution HD
";

pub(super) const AUTHORIZED_KEYS: &str = "\
magvault authorized-keys — client keys for sshd (server)

Prints the client keys the Key module manages (<config>/client-keys.txt), one
authorized_keys line each: `restrict` and the gate as the forced command, for the client
user magvaultclient. Any other user gets nothing. sshd runs it; it is not run by hand.
Nothing edits authorized_keys.

USAGE
  magvault --config <server config> authorized-keys <user>

In sshd_config (then reload sshd):
  Match User magvaultclient
      AuthorizedKeysFile none
      AuthorizedKeysCommand /usr/local/bin/magvault --config /srv/magvault/config authorized-keys %u
      AuthorizedKeysCommandUser magvault

AuthorizedKeysFile none matters: a key left in ~magvaultclient/.ssh/authorized_keys would
log in even after it is revoked here. Moving from hand-written lines, and what the client
account must be able to read: docs/sop/client-gate.md.

EXAMPLE
  magvault --config /srv/magvault/config authorized-keys magvaultclient
";

pub(super) const PROJECT_LOG: &str = "\
magvault project-log — notes logged to a project (server)

Shows a project's log: \"Camera footage does not meet project requirements.\" for every mag
ingested (here or from a client) that did not meet them, with what differed.

USAGE
  magvault project-log <project name or uuid>

EXAMPLE
  magvault project-log ACME_Campaign_2025
";

pub(super) const STAGING: &str = "\
magvault staging — local staging (client)

Lists the mags in local staging: pending (waiting for the server; staging is the only
copy besides the card), or on the server (kept until a second backup exists). Autoclean
removes a staged mag once two backups exist (server + field set); `staging_autoclean: no`
in magvault.conf turns that off. `clean` removes by hand: every mag with two backups, or
one named mag that the server has confirmed (asks first). A pending mag is never removed.

USAGE
  magvault staging
  magvault staging clean [<mag folder>] [--yes]

FLAGS
  --yes, -y           do not ask before removing a named mag
  --scan-root <dir>   field-set drives as folders in <dir> (tests; repeatable)

EXAMPLE
  magvault staging clean
";

pub(super) const JOBCARD: &str = "\
magvault jobcard — the Job card: what the producer requires of a project (client)

Shows the requirements (frame rate, resolution, GOP) of the open projects this client
knows, so the field operator can set up the gear before shooting. Read-only for normal
keys. A producer key (marked on the server) may change the requirements of an open
project: the gate checks the key, serve applies the change and logs it with the key's
label. It never creates a project. A local temp project is changed with `projects edit`.

USAGE
  magvault jobcard                         every open project's Job card, and this key's role
  magvault jobcard <project>               one project (name or UUID)
  magvault jobcard <project> [--require-fps <n>] [--require-resolution <r>] [--require-gop <g>]
                                           producer key: change it (values not given stay)

EXAMPLE
  magvault jobcard \"Night unit\" --require-fps 50
";

pub(super) const ENCODER: &str = "\
magvault encoder — the encoder queue (server, admin)

serve runs one job at a time: highest priority first, then oldest. Every change is a
request that serve applies and logs; it is for the admin (the account serve runs as), not
the producer.

USAGE
  magvault encoder [status] [--all]       what the running serve uses (GPU / CPU and why),
                                          paused or running,
                                          running / waiting / failed jobs, the latest 10
                                          finished ones (--all: every one)
  magvault encoder show <job>             one job: mag, project, profile, clips, state,
                                          priority, output folder, runs, error, times, UUID
  magvault encoder clips <mag>            a mag's clips (relative paths), for --file
  magvault encoder pause | resume         a running job finishes; no new job starts
  magvault encoder retry <job>            a failed or cancelled job (done clips are kept)
  magvault encoder cancel <job>           a waiting job, or the running one (its clip stops)
  magvault encoder requeue <job>          a finished job again, every clip
  magvault encoder priority <job> <n>     -9 to 9 (0 normal); higher runs first
  magvault encoder new <mag> --profile <id> [--file <relative path>]...
                                          ad-hoc job: the whole mag or some clips, to
                                          custom_encode/<mag>/<profile>/ (not a proxy)
  --wait <seconds>      how long to wait for serve's answer (default 30)
A job is named by the first 8 or more characters of its UUID (from status).

EXAMPLE
  magvault encoder new 2026_12_03_Bamba_FX6_Mag04 --profile hevc-hq --file A001/C001.MP4
";

pub(super) const BINS: &str = "\
magvault bins — the exports under bins/ (server)

What Export bins shows; exports are made in the Library. An export being built is hidden.
Status: warm, cold (a mag comes back from a zmag first), copying, done, failed.

USAGE
  magvault bins [list]            each export: name, project, card date, status, mag counts
  magvault bins show <export>     its card, each mag with its status, and the folder on disk
  magvault bins grant             let the group magvault-bins read and delete exports (D38)

EXAMPLE
  magvault bins show Bamba-cuts
";

pub(super) const ZMAGS: &str = "\
magvault zmags — the Zmag manager (server, admin)

Each change is a request that serve checks again, applies and logs; it is for the admin
(the account serve runs as). A mag is named by its display name, folder or UUID, a zmag
by its name.

USAGE
  magvault zmags [list]               each zmag: role, where, health, used / size, copies;
                                      auto-backup, copies under way, open pulls, the bin
  magvault zmags mags [--project <p>] online mags with the zmags that hold a copy
  magvault zmags show <zmag>          the mags on a zmag, each copy's state
  magvault zmags copy <mag> <zmag>    copy a mag to a zmag plugged in here, then check it
  magvault zmags project <project> [<zmag>]
                                      a project on each zmag mounted here (how many of its
                                      mags are there); with a zmag, copy the missing ones
                                      there once the whole set fits (cold mags skipped)
  magvault zmags evict <mag>          to cold: needs copies on two different zmags; the folder
                                      stays (hot & cold) in the recycle bin until cleared
  magvault zmags bin                  the recycle bin, and cleared mags waiting to be deleted
  magvault zmags unevict <mag>...     back online from the recycle bin
  magvault zmags purge <mag>...       clear from the recycle bin (the zmag copies stay)
  magvault zmags forget <zmag>        a zmag that is gone for good: its copies stop counting
  magvault zmags auto on|off          auto-backup of new mags to the zmags plugged in
  --wait <seconds>      how long to wait for serve's answer (default 30)

ROOT ACTIONS (magvault-helper through sudo; the password is asked every time, on the
terminal, or read as one line on stdin; logged under zmag)
  magvault zmags import               import the zmags on the attached drives
  magvault zmags eject <zmag>         zpool export (not while a copy or pull uses it)
  magvault zmags clear                delete the cleared mags' files waiting in mags/
  magvault zmags drives               raw, unused drives (no root), and those left out
  magvault zmags new <disk>... --role primary|backup [--layout <l>] [--yes]
                                      a new zmag-NN of 2 to 12 drives, erasing them; the
                                      layout must fit the count (default first): 2 mirror;
                                      3 raidz1|mirror; 4-6 raidz2|raidz1; 7-12 raidz2|raidz3
  magvault zmags status <zmag>        pool state, layout, errors, scan, drives (no root)
  magvault zmags scrub <zmag>         start a scrub
  magvault zmags replace <zmag> <old disk> <new disk> [--yes]
                                      resilver onto a raw drive, erasing it
  magvault zmags smart <disk>         read SMART
  magvault zmags selftest <disk>      start a short SMART self-test
  magvault zmags snapshots <zmag>     its snapshots (no root; made outside Magvault)
  magvault zmags hold|release <snapshot>
  magvault zmags destroy <snapshot> [--yes]
Without --yes, purge, forget, new, replace and destroy ask on the terminal.

EXAMPLE
  magvault zmags copy 2026_12_03_Bamba_FX6_Mag04 zmag-02
";

pub(super) const KEYS: &str = "\
magvault keys — the client keys (server, admin)

The keys sshd serves through `magvault authorized-keys`. Each change is a request that serve
applies and logs; nothing edits authorized_keys. A label is lower-case letters, digits and
-, at most 32.

USAGE
  magvault keys [list]                    label, type and fingerprint of each key
  magvault keys add <label> <public key>  a key the client made (the whole .pub line, or -
                                          to read it from stdin)
  magvault keys generate <label> [--out <file>]
                                          a new pair; the private key is printed once (on a
                                          terminal you say it is saved) or written to a new
                                          file only its owner can read. Never kept on the
                                          server: not handed over, it is discarded and its
                                          public key revoked
  magvault keys revoke <label> [--yes]    that client can no longer log in (asks first)
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault keys generate dit-cart-b --out /media/magvault/KEYSTICK/magvault-client.key
";

pub(super) const LOGGING: &str = "\
magvault logging — clip logging (server)

What the Logging screen does. Each change is a request that serve applies and logs, and the
mag card is written with it. A mag is named by its display name, folder or UUID, a clip by
its path in the mag. Phase 8 adds the new fields (D9) and `logging picks|species|values` (D10a).

USAGE
  magvault logging [list]                 mags: project, clips logged, complete
  magvault logging show <mag>             each clip: media, 320p, the fields set
  magvault logging set <mag> <clip> <field>=<value>...
                                          fields: description, technical_note, rating
                                          (1-5), slow_motion (yes/no), shot_type (wide,
                                          medium, close, aerial), tags, camera_operator,
                                          director_producer (names separated by ;); an empty
                                          value clears
  magvault logging complete <mag>         sign the logging off (asks when clips are unlogged)
  magvault logging open <mag>             open it again (asks)
  magvault logging revert <mag>           back to the last backup of the mag card (asks)
  --yes                 answer the question yes (no terminal: needed)
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault logging set 2026_12_03_Bamba_FX6_Mag04 A001/C001.MP4 rating=4 \"tags=dusk; crowd\"
";

pub(super) const MAGS: &str = "\
magvault mags — the Library's mags (server or client)

The Library's mags; a client reads them through the gate. Mags and projects are named by
name or UUID. move, copy and remove are the server admin's (D7); a mag whose last project
goes returns to Unassigned, and a closed project keeps its mags and takes none.

USAGE
  magvault mags [list] [--project <p>]    each mag: state (warm, cold, hot & cold, pulling)
  magvault mags show <mag>                its frame rates, its clips and their 320p
  magvault mags search <word>...          words ANDed over logging, names, camera, location
  magvault mags move <mag> --project <from> --into <project>
  magvault mags copy <mag> --into <project>  it stays in its projects and joins this one
  magvault mags remove <mag> --project <project>

EXAMPLE
  magvault mags show 2026_12_03_Bamba_FX6_Mag04
";

pub(super) const EXPORTS: &str = "\
magvault exports — exports of whole mags (server)

An export is a folder in the bins holding whole mags, as ingested (PLAN.md D35); the
server admin's. Each change is a request to serve. Adding a mag queues its copy; a cold mag
is pulled back from a zmag first. serve copies each mag into bins/, checks every file against
its stored SHA-256 and shows the export once every mag is in; a mag added again is checked,
and copied again if it must be. `magvault bins` shows the export folders.

USAGE
  magvault exports [list]                 each export and its project
  magvault exports show <export>          its mags with where each copy stands; cold pulls
  magvault exports new <name> --project <p>
                                          letters, digits, - _ . (the folder in bins/)
  magvault exports add <export> <mag>...  whole mags, by display name, folder or UUID
  magvault exports add <export> --all     every mag of the export's project not on it yet
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault exports new Bamba-cuts --project Bamba
  magvault exports add Bamba-cuts 2026_12_03_Bamba_FX6_Mag04
";

pub(super) const LOCATIONS: &str = "\
magvault locations — the shoot locations (server and client)

A mag's folder name carries its location, picked from this list at ingest. Admins and
producers add names on the server; serve applies each change and logs who made it. A name
is never renamed: retire it and add the new one. A retired name leaves the pickers, stays
on the mags that carry it and is never taken again. A name is letters, digits and -, at
most 24; spaces become -.

USAGE
  magvault locations [list]          server: every name with its state, when and by whom
                                     client: the names in use, how many and when this
                                     client last synced them (read from the server when
                                     it answers)
  magvault locations add <name>      server: a new location
  magvault locations retire <name> [--yes]
                                     server: no longer offered (asks first)
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault locations add Ngorongoro Crater
";

pub(super) const PEOPLE: &str = "\
magvault people — the people list (server and client)

The people a mag's camera operator and a clip's People are picked from. Admins and
producers add names on the server and correct them; serve applies each change and logs
who made it. Each person keeps one id, so a corrected name shows everywhere they are
named. Nobody adds a name from the field: an unknown person goes into Notes. A name is
letters, digits, spaces and - ' . only, at most 48, and is on the list once.

USAGE
  magvault people [list]             server: every name, when and by whom it was added,
                                     and its id; client: the names, how many and when
                                     this client last synced them (read from the server
                                     when it answers)
  magvault people add <name>         server: a new person
  magvault people correct <name or id> <new name>
                                     server: a corrected name (quote names with spaces)
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault people correct \"John Smith\" \"John Smyth\"
";

pub(super) const PROFILES: &str = "\
magvault profiles — camera and encoder profiles (server, admin)

What the Profile Editor does: the .cam and .enc files in the cameras and encoders folders
(path.conf), the source of truth. A save is checked as every reader checks it (refused with
each problem while one fails) and changes only the changed lines. set, new, copy and delete
are requests serve applies and logs (profiles), so serve must be running.
The id is the file name. Encoders: frame rate, aspect and audio channels are always the
source's (not stored). A warning names queued jobs or magvault.conf using an encoder.

USAGE
  magvault profiles [list] [--type camera|encoder]
                                          each file, and whether it loads
  magvault profiles show <id>             every field, the locked rules, the checks
  magvault profiles set <id> <field>=<value>...
  magvault profiles new <id> --type camera|encoder [<field>=<value>...]
                                          from the starter layout; a camera needs its
                                          format, gamma and gamut lists and defaults
  magvault profiles copy <from id> <new id> [<field>=<value>...]
  magvault profiles delete <id> [--yes]   (asks)
  --type camera|encoder   when both types have the id
  --wait <seconds>        how long to wait for serve's answer (default 30)

EXAMPLE
  magvault profiles set sony-a7siii \"gamma=S-Log3, HLG, Rec.709\" default_gamma=HLG
";

pub(super) const LOGS: &str = "\
magvault logs — the daily log (server or client)

What the Logs viewer shows: the entries of logs/YYYY-MM-DD.log, newest first. Each machine
reads its own logs/.

USAGE
  magvault logs [options]
  --module <name>       only this module (ingest, serve, encoder, zmag, gate, …)
  --level <LEVEL>       only this level: DEBUG, INFO, WARN or ERROR
  --lines <n>           how many entries (default 50)
  --context             also the lines under each entry (a tool's own words)
  --follow, -f          the latest entries oldest first, then new ones as they are
                        written, until Ctrl+C

EXAMPLE
  magvault logs --module zmag --level ERROR --context
";

pub(super) const SETTINGS: &str = "\
magvault settings — path.conf as the Settings screen edits it

Server (admin): the nine roots, each checked (ok, created by the save, or the problem). `set`
sends one request to serve, which checks again, writes path.conf, creates a missing root and
logs it. A save moves no data; restart serve to use the new roots. It then fills event_folder.
Client: its proxy cache, and the server host and user (a name only). `set` writes the
client's own path.conf and logs it; nothing goes to the server.

USAGE
  magvault settings [show]                    each setting, its value and its check
  magvault settings set <key> <value> [<key> <value>]...
  --wait <seconds>      server: how long to wait for serve's answer (default 30)

EXAMPLE
  magvault settings set bins /srv/magvault/bins
";

/// Help for one command, `None` for an unknown command.
pub fn command(name: &str) -> Option<&'static str> {
    super::commands::find(name).map(|c| c.help)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_level_lists_commands_without_flags() {
        // Every command and its help: commands::tests, against the table.
        for flag in ["--project", "--camera", "--via", "--device", "--spool", "--verify-hashes", "--once"] {
            assert!(!TOP.contains(flag), "top-level help shows {flag}");
        }
    }

    #[test]
    fn command_help_has_purpose_and_example() {
        assert!(command("ingest").unwrap().contains("--camera"));
        assert!(!command("ingest").unwrap().contains("--device"));
        assert!(command("nope").is_none());
    }

    #[test]
    fn the_ui_help_names_every_menu_entry_of_both_dashboards() {
        // The TUIs' menus are the tables; this help copies them in prose, so a renamed or new
        // module fails here, not on a reader.
        let ui = UI.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        for (key, name) in crate::tui::client::app::MENU {
            let want = format!("{key} {}", name.to_lowercase());
            assert!(ui.contains(&want), "the client dashboard's {want:?} is not in `magvault ui --help`");
        }
        for row in crate::tui::server::MODULES {
            let want = format!("{} ({}", row.name.to_lowercase(), row.key);
            assert!(ui.contains(&want), "the server module {want:?}) is not in `magvault ui --help`");
        }
    }
}
