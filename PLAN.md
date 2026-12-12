

### Hashing

SHA-256 is computed at ingest, while the card is first read.

- SHA-256 is stored in the magcard manifest and in the database. It is the integrity hash for all later verification.
- ASC MHL (specification 1.0; files declare hashlist version 2.0, `urn:ASC:MHL:v2.0`); C4 only. ASC MHL does not support SHA-256, so the MHL stores C4 hashes (computed in the same read). SHA-256 remains the hash used for verification.
- Every later copy (USB backup, rsync to server, rsync to zmag) is verified against the stored SHA-256.
- A mismatch is an integrity error and is reported. The copy is not committed.


### Incoming staging

`incoming` lives inside the mags dataset so the final move is an atomic rename.

- Default: `incoming=/magvault/mags/.incoming` (or equivalent under the configured mags root).
- Magvault refuses to start an ingest if `incoming` is on a different filesystem from `mags/`.
- The mags root may contain the hidden `.incoming` directory. It is not a mag and is ignored by mag listing.
- A separate staging dataset is not used for ingest. It would require a second full copy.

## Copy method

All file copies in Magvault use `rsync` (whole directory or file as appropriate). This includes:
- Ingest (card → staging → server)
- Zmag manager (mag ↔ zmag)
- Cold pull (zmag → server)
- Any future export or restore path

Progress is reported from rsync. Verified copies still run the ASC MHL / hash check after rsync finishes.

# Magvault Planning Document

Consolidated design notes before any code. Builds on the README and NOTES.md.

## Goal

Archive and retrieval system for camera media mags. Not an editor. Keeps raw mags organised and findable, then hands out exactly the clips requested so they can be cut in a real NLE.

Terminal-first, file-based, Ubuntu 26.04+ reference, open source. Optional thin desktop GUI later. Designed so the archive remains understandable and fixable by hand if the database disappears. Fully portable: point a new install at the config directory and it continues.

## Directory layout (locked)

All roots are configurable. The program is pointed at a config directory (via argument, environment variable, or setup). Every other path is read from the files inside it. Defaults below can be overridden so the entire set lives on durable ZFS datasets.

```text
config/                            # location supplied at startup
  path.conf                        # all roots only: mags, proxies, bins, db, logs, telemetry_live, telemetry_disk, cameras, ...
  magvault.conf                    # non-path settings
  encoding.conf                    # ffmpeg presets and proxy rules (or replaced by encoder profile files)
  ...                              # additional files as needed

db/
  magvault.sqlite                  # single database file

mags/                              # flat, no subfolders
  <YYYYMMDD>_<mag-uuid>/           # shoot day (operator-confirmed) + UUID
    <exact contents of the card>   # original filenames + sidecars only
    magcard.txt                    # complete manifest + confirmed metadata
    ascmhl/                        # ASC MHL inventory (standard checksum manifest)
      manifest.mhl
    .magvault/                     # hidden, Magvault-internal only
      magcard.*.backup

proxies/
  db/                              # 320p library proxies
    <YYYYMMDD>_<mag-uuid>/
      <proxy files, relative path under mags/ preserved>
  hq/                              # optional full-res lower-bitrate HEVC
    <YYYYMMDD>_<mag-uuid>/
      <proxy files>

custom_encode/                     # ad-hoc / manual encoder output only
  <YYYYMMDD>_<mag-uuid>/
    <profile-name>/
      <output files>

bins/                             # configured path, outside magvault tree by default
  <operator-assigned-name>/        # export folder
    exportcard.txt
    exportcard.txt.backup          # single previous version
    <YYYYMMDD>_<mag-uuid>/         # original mag folder name
      <copied original clips + sidecars>

cameras/                           # one .cam file per camera profile
  sony-a7siii.cam
  red-komodo.cam
  ...

logs/
```

No project folders on disk. All project relationships live in the database.

## Mag rules (locked)

- One physical card = one mag, unless explicitly split later.
- One camera only. No mixing sources, cameras, or formats inside a mag. A card whose live media names more than one camera is never ingested silently: ingest warns and asks; `--yes` refuses unless `--mixed-ok` is given, and the mag card then records every model (`mixed_cameras`).
- Folder name: `<YYYYMMDD>_<mag-uuid>`. Date is the **shoot day** (guessed from camera date-modified or earliest media date, confirmed by operator). Never renamed after creation.
- Contents: exact verified copy of the card (original filenames + matching sidecars). If it was not on the SD card, it is not in the mag folder — except `magcard.txt`, the ASC MHL inventory, and the hidden `.magvault/` backups of the card.
- No junk filter. Files that were on the card are copied, including `SALVAGE.TMP`, sidecars, and other non-media. Magvault does not drop them.

**Card path**
- Cards go from the camera to ingest. Do not mount them on a Mac before ingest.
- Magvault does not filter Mac junk (`.DS_Store` and similar). If a Mac build is made later, that build handles Mac junk there.
- Mag card is plain text (`magcard.txt`), complete manifest + confirmed metadata + project link. Stays with the folder forever.
- ASC MHL inventory is written by default alongside the mag card. It contains only the standard file list, sizes, mtimes and checksums (no Magvault-specific fields).
- Merge of mags is forbidden (including cards from the same camera, because clip names are reused).
- Split (later feature): creates new UUID folders. New shoot-day date is taken from the first file after the split point and confirmed by the operator. Original folder is updated or retired accordingly.
- Whole folder remains self-describing if the database disappears.

## SQLite schema

Single file `db/magvault.sqlite`. Files on disk remain the source of truth for manifests; the database is the index.

### projects
- id (UUID, primary key)
- name (label only)
- season_or_year (optional)
- notes
- status (open / closed) — open projects appear in ingest; closed projects are hidden from ingest and only visible in the library
- requirements (optional) — fixed values chosen at project creation from lists (resolution, frame rate, format). No free text. Shown at ingest. Not a hard limit.
- created_at, updated_at

### mags
- id (UUID, primary key)
- project_id (UUID, foreign key, required)
- dump_path
- shoot_date (YYYYMMDD used in the folder name)
- camera_profile_id (from .cam, or free text if no profile)
- file_format (confirmed)
- gamma (confirmed)
- gamut (confirmed)
- status (ingesting, online, cold, archived, …)
- logging_complete (boolean)
- ingested_at
- notes

### clips
- id (UUID, primary key)
- mag_id (UUID, foreign key)
- original_filename
- relative_path
- size
- checksum (SHA-256)
- proxy_path (nullable)
- proxy_status (none / pending / ready / failed)
- description
- rating (1–5, nullable)
- slow_motion (boolean)
- technical_note
- shot_type
- camera_operator
- director_producer
- created_at, updated_at

### clip_tags
- clip_id (UUID)
- tag (text)
- primary key (clip_id, tag)

### placements
- id (UUID, primary key)
- mag_id (UUID)
- zmag_id (text, the zmag name)
- copy_number (1, 2, …)
- status (copying / complete / failed)
- copied_at
- notes

### failing_drives (schema 4)
- serial (primary key; the kernel name moves, the serial does not)
- said (what the root helper said when it refused the drive)
- seen_at, seen_by
- A drive the helper refused because SMART calls it failing (create or replace) is remembered here, through a `drive-failing` request the Zmag manager sends. The drive lists show it red as "SMART failing" and it can be neither marked nor chosen.

### exports
- id (UUID, primary key)
- name (operator-assigned folder name)
- project_id (UUID, nullable)
- path (path to the export folder)
- created_by
- created_at, updated_at
- notes

### export_clips
- export_id (UUID)
- clip_id (UUID)
- in_point (nullable)
- out_point (nullable)
- primary key (export_id, clip_id)

### cold_pull_requests
- id (UUID, primary key)
- mag_id (UUID)
- zmag_id (text)
- requested_by
- status (pending / pulling / complete / failed)
- created_at, completed_at
- notes

### encoder_jobs
- id (UUID, primary key)
- mag_id (UUID, nullable)
- clip_id (UUID, nullable)
- profile_id (text)
- status (queued / running / done / failed)
- progress (0–100)
- output_path
- created_at, started_at, finished_at
- error

Projects, mags and clips are identified by UUID. Names are labels. The database can be rebuilt from the files on disk if it is lost.


## Soft lock (used on a production)

A mag can be soft-locked once it has been used on a production. Soft lock does not delete or hide the mag. It warns and requires an explicit override before the mag can be reused.

### When a mag is soft-locked
- Operator marks it used (or it is marked when added to an export that is marked final / delivered).
- The lock records:
  - locked (boolean)
  - locked_at
  - production_name (or project name)
  - locked_by
  - note (optional)

### Behaviour
- In Library, Logging, and Export the mag shows a lock indicator and the production it was assigned to.
- Attempting to add clips from a soft-locked mag to a new export, or to start a new ingest that would reuse it, shows a warning:
  “This mag was used on <production>. Continue anyway?”
- Override is allowed (operator confirms). The override is logged.
- Soft lock can be cleared by an admin (or the same operator) with a reason. Clearing is logged.
- Cold / evicted mags can still be soft-locked. The lock travels with the mag record.

### Not a hard lock
- Files are never made immutable by the soft lock.
- ZFS or filesystem permissions are unchanged.
- It is a workflow warning, not a security boundary.



### Job card (client) — Phase 2

The client dashboard has a Job card page. The field operator loads it to see what the producer required before setting up gear.

- Operator selects an open project.
- The page shows the fixed values: frame rate, resolution, GOP.
- Read-only for normal keys. Real projects are created only in the Project manager on the server. A producer key is a client SSH key; it cannot open a server screen. The producer uses the `magvault-producer` login for the Project manager. The client Job card only sets values on an existing open project.
- If a project has no requirements, the page says so.

### Accountability

The ingest warning is the record. If the operator loads footage that does not meet the job card, Magvault logs the mismatch to the project. The producer can open that log and confront the operator. The warning does not block the ingest. It makes the miss visible.

## Project requirements warning

Requirements are set at project creation. Fixed values only, chosen from lists. No free text, so no typos.

Lists (locked for now), in priority order:
1. Frame rate: 24, 25, 30, 50, 60
2. Resolution: 4K, HD, SD
3. GOP: intra, long-GOP

A project can set any combination. FPS is required. Other requirements are optional. Empty of those means no check for them.
Frame rate is checked first. Then resolution. Then GOP.

At ingest, after the card is probed and the project is selected:

- Magvault compares the detected resolution, frame rate and format against the project's fixed values.
- If any set value does not match, it shows: "Camera footage does not meet project requirements."
- The warning is not a hard stop. The operator can still confirm and ingest.
- The mismatch is logged to the project log (and the mag) so the producer sees it later.
- If the project has no requirements set, no check is done.

Project creation must offer these lists. Editing later is allowed, but the values stay from the same lists.

Phase 1 implementation:
- Stored as `projects.requirements` (`fps=25 res=HD gop=intra`). Set when the project is created in the Project manager. Ingest `n` creates a temp project only (FPS required). An existing real project keeps its values; ingest cannot change them.
- The card is compared with one value per card (the clips' frame rate, resolution class 4K / HD / SD, intra or long-GOP from the codec). 23.976 counts as 24, 29.97 as 30, 59.94 as 60. A mixed card fails when any clip differs. A value the card does not report is not a mismatch ("not checked").
- The project log is the `project_log` table; `magvault project-log <project>` shows it. The mag card gets `requirements_warning: …`. The server re-checks every client upload against its own requirements and logs the mismatch.

## Project open / closed rule

- **Open** projects can receive new mags and are shown in the ingest project list.
- **Closed** projects are finished (typically moved toward cold storage). They are hidden from ingest and only appear in the library.
- Closing or re-opening a project is a deliberate action. It only changes the flag; files on disk never move.
- Default view everywhere except the library shows only open projects.


## Profile updates

Camera and encoder profiles are updated without a full Magvault upgrade.

- Shipped inside the `.deb` (the `share/cameras` and `share/encoders` set).
- Or pulled from a git repository (or another profile repo) by a profile update command.
- Update copies new or changed `.cam` / `.enc` files into the configured cameras and encoders folders.
- Existing local edits are not overwritten unless the operator confirms.
- `init` still installs the starter set into an empty folder.

## Camera profiles

One plain-text `.cam` file per camera, all living in the `cameras/` folder (path in path.conf).

- Server (or standalone) scans the folder on startup and on a manual reload.
- Valid files are loaded into the database / served to clients.
- Clients never read the files directly. They request the current profile list from the server over SSH (or use a local folder when running standalone).
- Phase 1: clients still pick from a local copy (temporary), but before copying a card they check the chosen camera, format, gamma and gamut against the list the server publishes (gate verb `cameras`). A mismatch is refused before anything is copied; offline, the cached list gives a warning and `sync` never uploads a mag the server would refuse.
- `model:` is the string the camera writes in its clip metadata (Sony body codes such as `ILCE-7SM3`, `ILME-FX6V`), not the marketing name. A comma list allows several spellings (`AG-CX350, CX350`).
- Ordinary operators on the ingest screen can only select from existing profiles. They cannot invent new camera, format, gamma or gamut names.
- A starter set of common cameras will be shipped.

### `.cam` file schema (locked)

Plain text. One file per profile. Filename is `<id>.cam`.

```text
# Magvault camera profile
name: Sony A7S III
id: sony-a7siii

# Detection
vendor: Sony
model: ILCE-7SM3
card_layout: DCIM, PRIVATE
filename_pattern: A001_C*.mov

# Media
file_formats: ProRes RAW, XAVC S, XAVC HS
default_format: ProRes RAW

gamma: S-Log3, S-Log2, S-Cinetone, Rec.709
default_gamma: S-Log3

gamut: S-Gamut3.Cine, S-Gamut3, Rec.709
default_gamut: S-Gamut3.Cine

# Optional technical hints
typical_resolutions: 3840x2160, 1920x1080
typical_fps: 24, 25, 30, 50, 60, 120
audio_channels: 2, 4

notes: Full-frame cinema camera. S-Log3 + S-Gamut3.Cine is the usual pair.
```

**Rules**
- `name` and `id` required.
- Lists are comma-separated.
- `default_*` must be one of the listed values.
- Unknown keys are ignored (forward compatible).
- Required minimum: `name`, `id`, `file_formats` + `default_format`, `gamma` + `default_gamma`, `gamut` + `default_gamut`.
- Ingest only offers the values listed in the matching profile.

## Encoder profiles

Plain-text files, one per profile. Live in a folder configured in path.conf (e.g. `encoders/`). Filename is `<id>.enc`.

Distilled from common ffmpeg preset tools, restricted by Magvault’s locked proxy rules.

```text
# Magvault encoder profile (CPU)
name: default-320p
id: default-320p
type: 320p          # 320p | hq | custom

# Video
codec: libx264
height: 320         # width calculated to preserve aspect; "source" = no resize
rate_control: crf
crf: 23
preset: veryfast

# Audio
audio_codec: aac
audio_bitrate: 128k
# audio_channels is always source — not stored, not editable

# Container
container: mp4

notes: Library proxy. Queued only after assignment to a real project.
```

**GPU example (AMD VAAPI)**
```text
# Magvault encoder profile (GPU, AMD VAAPI)
name: default-320p-gpu
id: default-320p-gpu
type: 320p
codec: h264_vaapi
height: 320
rate_control: qp      # VAAPI constant quality: ffmpeg -rc_mode CQP -qp N
qp: 26
audio_codec: aac
audio_bitrate: 128k
container: mp4
notes: Library proxy on the GPU. Same proxy rules as default-320p.
```

**HQ example**
```text
name: hevc-hq
id: hevc-hq
type: hq
codec: libx265
height: source
rate_control: bitrate
bitrate: 40M
preset: medium
audio_codec: aac
audio_bitrate: 192k
container: mp4
```

**Rules enforced at encode time (not editable)**
- Aspect ratio preserved.
- Frame rate = source exactly.
- Audio channels = source exactly (no downmix).

**Required minimum**
- `name`, `id`, `type`
- `codec`, `height`
- `rate_control` (`crf`, `bitrate` or `qp`) + its matching value. `crf` and `preset` are for libx264 only; a VAAPI profile that sets them is refused when profiles load.
- `audio_codec`


## Logs module

Logs live in files under the `logs/` path (from path.conf). They are never written to the database.

### File layout
- One file per day: `logs/YYYY-MM-DD.log`
- Plain text, one entry per line.
- Line format:
  ```
  2026-11-22T21:15:03Z  INFO   ingest    Mag 20250520_a3f9c2 ingested (84 GB)
  2026-11-22T21:15:04Z  WARN   encoder   Proxy failed for A001_C005.mov: timeout
  2026-11-22T21:15:05Z  ERROR  zmag      zmag-02 degraded: sdg faulted
  ```
- Fields: timestamp (UTC), level (INFO/WARN/ERROR), module, message.

### Viewer
- Newest first.
- Filter by module (ingest, encoder, zmag, library, logging, …) or by level.
- Detail pane shows the full selected line plus any multi-line context that follows it.
- Optional follow / tail mode (`f`). The list stays newest-first. Follow keeps the selection on the newest entry (top of the list) and scrolls as new lines arrive.


### Debug logging

Extra operational detail for test benches and fault finding. Off by default.

- Config: `debug: yes` in `magvault.conf` (or `debug: no`).
- CLI override: `--verbose` / `--debug` for one run.
- Writes to the same daily log files under `logs/` that the Logs viewer reads. Level `DEBUG`.
- Filterable in the Logs viewer like INFO / WARN / ERROR.
- Covers: gate verbs, serve accept/reject, rsync start/end, hash verify, incoming rename, helper calls (never the sudo password).
- No secrets. No key material.
- Client debug lines are also sent to the server log when the client-issues path is up (same rate limit).

### Retention
- Setting in `magvault.conf`: `log_retention_days`.
- Default: 30.
- On startup and daily, files older than the retention period are deleted.

### Modules that write logs
- Ingest
- Encoder
- Zmag manager
- Library / Export
- Logging
- Settings (config changes)
- System (startup, shutdown, errors)



### Sudo helper

All privileged operations go through one small root-owned helper.

- The helper only allows the exact commands Magvault needs (zpool create/export/import, format, etc.).
- `timestamp_timeout=0` — every call asks for the sudo password.
- The Magvault user has no general sudo rights.
- No root login.

## Settings module

Admin-only on the server. Client shows only client-relevant settings.

**Server (admin only, running as `magvault`)**
- Edit `path.conf` roots (mags, proxies, bins, db, logs, cameras, encoders, custom_encode, telemetry paths, etc.).
- Future non-path settings live in `magvault.conf` and appear here when they exist.
- Save writes the files.
- Validate that paths exist or can be created.

**Client**
- Local proxy cache path.
- Server SSH host / user (limited edit).
- No server paths. No admin settings.

No other non-path settings are defined today. They are added when a module needs them.

## Profile Editor module

Single admin-only module that owns creation, editing, duplication and deletion of every profile type:

- Camera profiles (`.cam` files)
- Encoder / proxy profiles (ffmpeg presets)
- Any future profile type

Files on disk remain the source of truth. The module reloads the relevant folders and the server serves the updated lists. Normal operators never see the Profile Editor.

## User model (no Magvault accounts)

Magvault has no internal user database. Access is the system user plus SSH keys.

- **Server user** (`magvault`): admin. Can open the Profile Editor and any other admin-only module. Runs the server process.
- **Client user** (`magvaultclient`): shared username for all clients. Each client is identified by its own unique SSH key. Can use Ingest, Logging, Dashboard, Encoder, etc. Cannot open admin-only modules. A producer key may edit the Job card on an open project. It cannot create real projects from the client.

**Producer key** (optional) — Phase 2.
- Most clients use a normal key. They cannot create projects.
- A key can be marked `producer: yes` in the Key module. That flag only affects the client Job card.
- Server Project manager access is a separate login: user `magvault-producer`. The database is group-readable for it, not writable. The database stays in rollback-journal mode; `magvault-producer` opens it read-only. Every producer write goes through a producer spool that `serve` checks and applies: create, merge, rename, approve, edit requirements, close and reopen. Admin writes go through `serve` too, so there is one write path. `magvault ui` as that account shows only the Project manager and a read-only dashboard. It is not the admin `magvault` user and not a gate key.
- This is not sudo. It does not grant ZFS, Prepare, or any root helper rights.
- On the client it only edits the Job card on an open project. It cannot create a real project. Real project work is done by SSH to the server, not through the gate.
- The Job card stays read-only for normal keys.
- The gate checks the key label. Job card edits are logged with that label. Creating a real project is logged with the server account that ran the Project manager.
- `ingest --project <name>` resolves in order: open real project, then a known temp project (client-created or listed by the server), then a new temp. A new temp needs `--require-fps`. It never creates a real project. `n` refuses a name that already exists (real or temp). Two offline clients can both create a temp with the same name; the producer merges them. The server project list to clients includes open temps, marked as temp.
- Server admin sets or clears the flag. Normal keys stay the default.

### Sudo (no root)

The `magvault` user never runs as root. Its only sudo right is the one root-owned helper (see "Sudo helper"); the helper runs the exact commands needed (`zpool` / `zfs` for zmags from Phase 4; ext4 format and clean of field USB drives from Phase 1). The password is still required:

```
magvault ALL=(root) /usr/lib/magvault/magvault-helper
```

No direct sudo on `zpool` or `zfs`. The operator must enter the sudo password. Nothing is executed until the password is accepted.  
Clients (`magvaultclient`) have no sudo rights on the server.

On a client machine the operator's own account (not `magvaultclient`, which exists only on the server) may run the same helper with password-required sudo, for USB Prepare / Clean only.  
This sudo is local to the client machine and does not grant any rights on the server.  
All other Magvault operations run unprivileged.

## Mag card format

Plain text file `magcard.txt` inside the dump folder. Complete manifest so missing files can be identified even without the database.

Example shape:

```text
mag_uuid: ...
project_uuid: ...
project_name: ...
shoot_date: 2026-11-18
camera_model: ...
file_format: ...
gamma: ...
gamut: ...
ingested_at: ...
notes: ...

# manifest
filename | size | sha256
clip001.MOV | 123456789 | abc...
clip001.XML | 4567 | def...
...
```

ASC MHL (`ascmhl/manifest.mhl`) is written at the same time. It holds the industry-standard inventory (filenames, sizes, mtimes, C4 hashes; see "Hashing") and nothing else.

## Conflict handling

Database is authoritative.

When a mismatch is detected (cold mag reappears, card differs from database for that mag UUID):
1. Copy existing magcard.txt to `.magvault/magcard.YYYYMMDD-HHMMSS.backup`.
2. Write a fresh magcard.txt from the current database record.

Applies to all fields: camera, format, gamma, gamut, project assignment, manifest, notes, shoot day.

## Ingest flow

1. Card discovery (both automatic and manual):
   - Automatic: watch for newly mounted volumes (Ubuntu: /media, /run/media or udisks; macOS later: /Volumes). Recognise known camera layouts (Sony, Canon, ARRI, RED, Blackmagic, Panasonic, Fujifilm, GoPro, DJI, Insta360, generic DCIM). Offer each detected card with its label, size and guessed camera.
   - Manual: operator can always type or browse to a path.
   - Rescan action available if a card is plugged in after the screen is open.
2. System probes the chosen card:
   - Walk all files and sidecars.
   - Auto-detect guesses for camera model, file format, gamma, gamut, and shoot day.
   - Build full file list with sizes.
3. Present guesses and file list to operator.
4. Operator:
   - Confirms or corrects camera model, file format, gamma, gamut, and shoot day (selected only from existing profiles).
   - Assigns to an existing open real project, or creates a temp project (FPS required). Never creates a real project.
   - Adds any mag-level notes.
5. System performs verified copy into `mags/<shootday>_<new-mag-uuid>/`:
   - Exact card contents, original filenames and sidecars preserved.
   - SHA-256 hashed on the way in; destination verified.
   - Only proceeds to commit if verification passes.
6. Write complete-manifest magcard.txt and ASC MHL inventory into the dump folder.
7. Insert records in SQLite.
8. If the mag is assigned to a real project, queue a 320p job. Temp mags are not encoded.
9. Mag is now online and linked. Server encodes when it has capacity.

Per-file shot logging is not part of ingest.



## Time display

- Always 24-hour clock.
- Date format DD/MM/YYYY.
- Both can be set in config (`date_format: DD/MM/YYYY | YYYY-MM-DD | MM/DD/YYYY`, `time_format: 24h | 12h` in magvault.conf). Defaults are 24-hour and DD/MM/YYYY. Stored values (magcard, database, logs) stay ISO / UTC.
- Ingest has a system-time block (wall clock).
- Block 2 is a card summary, not a file list:
  - Shoot date and clip time range (e.g. 11:30 – 15:43)
  - Number of clips
  - Total size
  - Frame rate for the card (dominant value; “mixed” if clips differ)
  - Resolution for the card (same rule)

## Client staging cache

Local staging on the client is a temporary holding area between the card and confirmed backups.

- The ingest screen shows a space bar for the staging cache (used / free).
- Auto-clean removes a staged mag as soon as at least two backups exist (for example the field set and the server, or two other confirmed copies).
- Auto-clean can be disabled (`staging_autoclean: no` in the client's magvault.conf). When disabled, staged mags stay until the operator clears them (`magvault staging clean`).
- If staging is the only copy, it is never auto-cleaned.
- The server confirming a mag is one backup. Staging + server alone keeps the staged copy; staging + server + field set removes it. `magvault staging` lists every staged mag with its state; `magvault staging clean <mag>` removes one server-confirmed mag by hand (asks first when the server is its only backup). A pending mag is never removed.

## Card dump status

On the card detect screen, each card shows whether it has already been dumped:

- Red: not dumped here. No Magvault copy from this card.
- Yellow: dumped here (staging or field set), not yet on the server; or the files match a mag from another volume.
- Green: on the server.

Status comes from hashes / mag identity, not from the volume label. Phase 1: the client records each mag it ingests with a fingerprint of its card (relative path, size and mtime of every file) in `<config>/dumps.txt`; a detected card with the same fingerprint is dumped. Copies counted: server (confirmed), staging, field set. Green means the mag is on the server. Yellow means it is dumped here (staging or field set) but not yet on the server. Staging is a convenience buffer, not archive management. A card counts as dumped only when its volume identity matches too (this client ingested this card); files that match a mag ingested from another volume are yellow with a note, never green. Ingesting a dumped card again warns "already dumped"; `--yes` refuses unless `--force`, and the re-ingest is logged.

## Help and log keys

- F1: help for the current screen. In this batch.
- F2: deferred. Not in this batch. Revisit when the Logs module is real.

## Client ingest and field backups

Ingest can run on a client terminal (or standalone machine). After a successful commit the server owns the rest of the pipeline (proxy encode, etc.).

**Copy options (selectable on the main ingest screen)**
- Default: card → local staging → rsync to server → server confirms. Staging is auto-cleaned only once two backups exist (see "Client staging cache").
- Backup USB drive can act as the staging location itself.
- Direct card → server (optional).
- Extra mirror to one or more backup drives at any time.
- Warning shown when no backup exists and server sync is not yet confirmed.

**Field backup sets**

Field backups are matched pairs. High-pace, opinionated. The operator does not choose layouts.

- A set is exactly one **master** and one **slave**.
- Both drives hold the exact same set of mags. Always.
- Usable size is the size of the smaller drive.
- Prepare order:
  - Warning shown when creating a set: “Mount the smaller drive first and prepare it as master.”
  - Master is prepared first. Its size becomes the set size.
  - Slave must be the same size or larger. If smaller, refuse.
  - If the slave is larger, create a partition (or limit) equal to the master’s usable size. The rest of the slave is unused.
- A slave cannot be prepared before its master exists.
- A mag cannot be added to one drive without the other.
- If the larger drive was prepared first, a smaller slave is refused. The operator must start a new set with the smaller drive as master.

**magvault-backup.txt** (at the root of each drive in the set)
- `role: master` or `slave`
- `set_id`
- `set_size` (usable bytes)
- label, created time, host
- list of mag folders and whether each is pending server sync or already synced

- Same mag-folder layout as the server + original files + `magcard.txt` (with SHA-256).
- When mounted, client lists the set, projects/mags, and free space.
- Operator can reconnect the set later and finish “sync pending to server.”
- Checksums live in the mag cards, so verification works on any filesystem.
- Encryption is handled at the OS level if desired (not by Magvault).

This is field USB only. It is not related to zmag primary/backup roles.

**USB drive diagnostics and prepare**

- Only a Magvault-prepared drive (has valid `magvault-backup.txt` at root) can be selected as a backup target.
- Any other drive is shown as “not valid”, except a drive of a prepared set that is simply not mounted (ext4 labelled `<SET>_M` / `<SET>_S`): it is shown as “set not mounted” and is never offered for Prepare.
- Not-valid drives offer a **Prepare** action. Prepare opens a popup. It is not inline on the main ingest screen.
- USB hard disks are valid Prepare targets even when the kernel reports them non-removable (`RM=0`). Detect them by USB transport (`TRAN=usb`).
- Camera cards and card-reader devices (for example `mmcblk`) are not Prepare targets. `usb status` must not offer Prepare on them.
- A disk that still has a ZFS, LVM, RAID, or LUKS signature is refused. The message must name the signature and say to wipe it first (`wipefs`). Magvault does not auto-wipe. It must not say only “not a removable drive.”

**Prepare popup**
1. Warning: “Mount the smaller drive first and prepare it as master.”
2. List mounted drives with sizes.
3. Operator picks the master. Confirm size. Sudo password. Format ext4. Write `magvault-backup.txt`.
4. Prompt for the slave. Must be the same size or larger. If smaller, refuse with a clear reason.
5. If the slave is larger: “Will use X GB to match master. Rest unused.” Confirm. Sudo. Partition or limit to the master size. Write `magvault-backup.txt`.
6. Esc cancels. Nothing is written until each sudo password is accepted.

- Once a set is prepared, Magvault will not offer Prepare again on those drives while any mag is marked “pending server sync”.
- Prepare is only re-enabled after every mag on the set has been successfully transferred to the server.
- A valid set with pending mags remains selectable as a target; it simply cannot be re-prepared until synced.


**Clean and copies**
- Field crew do not manage archive copies. Once a mag is synced, Clean may wipe it from the USB set. No warning about "only copy".
- The server is the archive. ZFS on the server is the primary defence (pool redundancy). Zmags and further copies are a server-side concern, not a field concern.
- The camera card is outside Magvault. Clean does not touch it.

**Clean**
- Available only when every mag on the set is synced (no pending).
- Opens a popup: “All mags on <set> are on the server. Wipe master and slave?”
- Sudo required. Nothing is deleted until the password is accepted.
- Deletes the mag folders on both drives.
- Keeps `magvault-backup.txt`, the set id, the size limit, and the master/slave roles.
- After clean the set is empty, still valid, and ready for new mags. No re-prepare.
- Logged.
- Re-prepare is only for a new set (different drives, different size, or a drive that was never prepared).

The main ingest screen shows the finished set (master + slave, valid, pending/synced) or “not valid · Prepare”.

All targets and states are visible and choosable on the ingest screen.


### Logging on the mag card

Logging fields are written into `magcard.txt` under a `# logging` section so a lost database can be rebuilt.

- Rewritten when the operator leaves the clip or the Logging module (same moment as autosave).
- Previous version kept as the single `.magvault/magcard.*.backup`.
- Fields: description, rating, slow_motion, technical_note, shot_type, camera_operator, director_producer, tags.

## Logging module

Separate from ingest. Per-clip (or per-asset) logging. Original filenames and sidecars stay untouched. Log data lives in the database (and can optionally be written into a sidecar or the mag card).

- Available on both **client** and **server**.
- Client logging works against local staging, USB backups, or recently synced mags. Changes sync to the server database when connected. Offline logging is supported on local media.
- Server logging has full access to all online mags.
- Playback uses proxies (see Media playback). Camera raws are not opened for casual viewing.

### Logging fields (locked)

| Field | Type | Behaviour |
|-------|------|-----------|
| Description | Short free text | What is happening. Drawn as a real text field (border, cursor, placeholder when empty). |
| Keywords / Tags | Type then click | Type in the field; matching tags pop up. Click (or Enter) to add. If no match, offer “[create ‘…’]” once. No permanent picker pane. |
| Rating | Stars (1–5) | |
| Slow motion | Tick | Checkbox |
| Technical note | Optional short text | Audio, focus, exposure, etc. Drawn as a real text field. |
| Shot type | Optional clickable | Wide / medium / close / aerial… |
| Camera operator | Type then click | Same popup behaviour as tags. |
| Director / Producer | Type then click | Same popup behaviour as tags. |

Free-text fields (Description, Technical note) must look like editable input boxes, not static display. Clickable / popup fields avoid typos while remaining growable.

### Logging screen behaviour

- **Layout**: Mag list on the left (same pattern as ingest Detected pane). Selecting a mag loads its clips.
- **Save**: Autosave on field exit. Explicit save on leaving the clip or the module. Clear “saved” indicator.
- **Proxy status**: Small icon in the player area shows proxy state (ready / pending / pulling / local fallback).
- **Remove**: Each tag, camera operator, or director/producer chip has a small × to remove it.
- **Mark complete**: Action to mark the whole mag “logging complete”.
- **Undo / revert**:
  - Light undo (`Ctrl+Z`) for the current field.
  - Revert loads the last backup of the mag file (`.magvault/magcard.*.backup` or equivalent log sidecar backup). The database does not store its own backup; the mag file on disk is the recoverable copy.
- **No clip-list filter in v1.** Mag list + logged/unlogged markers + next/previous unlogged is enough. Filter can be added later if needed.

## Dashboard (landing screen)

The dashboard is the first screen after launch. It shows status and is the way to enter other modules.

**Server (or standalone) dashboard**
- Full status from the local telemetry file: encoder queue depth + active job progress, ZFS health for both working datasets and zmags, simple counts (open projects, online mags, pending requests), recent events.
- ZFS section shows:
  - Working mounts (the datasets that hold mags, proxies, bins, db, etc. from path.conf): pool/dataset name, mountpoint, state (ONLINE / DEGRADED / FAULTED / UNAVAIL), used/available.
  - Mounted zmags: same health view as before (overall state + any non-ONLINE drives).
- Module menu (left-hand list): Ingest, Logging, Library, Export bins, Zmag manager, Profile Editor (admin), Logs, Settings.
- Clients and Gateway are grouped under one entry: Clients and Connections.
- Reads local telemetry file + light local checks (`zfs list`, `zpool status`).

**Client dashboard**
- Thin status: server connection state (online/offline/syncing), simple queue depth number when connected, local USB/staging status.
- Module menu: Ingest, Logging (local-capable), Library (local proxies + export requests), and a status summary from the gate (queue depth, free space, serve heartbeat). The client key cannot open a server screen.
- Does **not** show full encoder progress or zmag drive health by default. Those stay on the server.
- Local USB/staging and recent local activity are first-class.

Both versions are ratatui. Esc returns to the dashboard from any module (blocked while a write/copy runs); `q` quits, only on the dashboard (see "Shared key convention"). Keyboard first (arrows + Enter or single-letter shortcuts). Mouse optional.

## Shared key convention (terminal)

Left / Right move between panes (same as Tab). Up / Down select the item in the current pane.

One set of navigation keys for every screen. Defined once so modules stay consistent.

| Key | Meaning |
|-----|---------|
| `Esc` | Return to the dashboard (from any module). Blocked while a write/copy is in progress. |
| `q` | Quit the whole program. Only on the dashboard itself. |
| `←` / `→`, `Tab` / `Shift+Tab` | Previous / next pane |
| `↑` / `↓` | Move within a list or menu |
| `F1` | Help for the current screen |
| `Enter` | Confirm, open, or select the current item |
| Mouse | Optional. Click a pane to focus it. |

Module-specific actions use single letters. They must not collide with the shared keys above.

### Dashboard
| Key | Action |
|-----|--------|
| letter | Open module (`i` Ingest, `g` Logging, `l` Library, `e` Export bins, `z` Zmag, `p` Profile Editor, `v` Logs, `s` Settings, `h` Server dashboard over SSH (client)) |
| `r` | Refresh status |
| `y` | Sync pending mags (client) |
| `d` | Show / hide details (paths, UUIDs, device names) |

### Ingest
| Key | Action |
|-----|--------|
| `n` | New temp project (name + FPS required) |
| `r` | Rescan for cards |
| `p` | Pull (start verified copy) |
| `o` | Prepare selected not-valid USB (sudo) |
| `c` | Clean a fully synced field set (sudo) |
| `x` | Abort (pulling state only) |
| `l` | Show log |

### Encoder
| Key | Action |
|-----|--------|
| `n` | New job (ad-hoc to custom_encode/) |
| `p` | Pause / resume queue |
| `r` | Retry failed job |
| `c` | Cancel job |
| `u` | Re-queue job |
| `+` / `-` | Raise / lower priority |
| `e` | Edit profiles (jump to Profile Editor) |

### Profile Editor (admin only)
| Key | Action |
|-----|--------|
| `n` | New profile |
| `c` | Duplicate selected profile |
| `x` | Delete selected profile (asks first) |
| `r` | Reload from disk |
| `Ctrl+S` | Save |
| `Esc` | Return to dashboard. If there are unsaved changes, prompt “Discard changes?” |

#
### Becoming cold

A mag becomes cold only by an explicit operator action (evict / mark cold).

- Allowed only if the mag has at least two complete placements on different zmags.
- Once cold, the working copy may be removed from the server.
- The placements remain in the database so the mag can be pulled back later.
- Decided 2026-12-10: any two different zmags count, whatever their roles; the copies are not checked again (each was verified when it was made, and one may be offsite). Evicting keeps the folder: the mag is **hot & cold** and sits in the Zmag manager's recycle bin until it is cleared there (typed `yes`; serve checks the database again: cold, two complete copies, no copy or pull under way). A hot & cold mag goes back online at once (`u`), and a cold-pull request for it completes without a copy.
- Clearing (fixed 2026-12-10 after the 664d23e test): the camera folders inside a mag belong to the client account, so serve cannot delete them. serve renames the folder in one step to `<mags>/.clearing-<folder>` (nothing is ever half-deleted; Magvault sees the mag cleared), and the root helper (`zmag-clear`, sudo password) deletes only such folders.
- Copies that are not there do not count: a pool created again under a known name, a copy whose folder is missing from its mounted zmag, and every copy on a zmag the admin forgets (gone for good: `x` on a zmag not plugged in, its name typed) are marked suspect. Only complete copies count toward the two. Magvault cannot tell a destroyed zmag from one on a shelf, so a zmag destroyed outside Magvault (or whose drives are wiped or lost) must be forgotten; until then its copies still count. A mag pulled back from a zmag gets the client spool's group (`.incoming/.clients`, `magvault-spool`) and group-writable modes, like a committed mag.

## Zmag manager
| Key | Action |
|-----|--------|
| `c` | Copy whole mag to selected zmag |
| `e` | Evict the selected mag to cold (needs copies on two different zmags) |
| `b` | Recycle bin: hot & cold mags (`u` back online, `d` clear after a typed `yes`) |
| `i` | Import the zmags on attached drives (sudo) |
| `x` | Eject the selected zmag (`zpool export`, sudo); on a zmag not plugged in: forget it (its name typed) |
| `f` | Cycle project filter |
| `←` / `→` | Switch zmag |
| `a` | Toggle / trigger auto-backup |
| `s` | Snapshots screen |
| `p` | Pool / drive health screen (local only) |
| `h` | Hold / release snapshot (on snapshots screen) |
| `d` | Destroy snapshot (asks, needs sudo) |
| `b` | Scrub pool |
| `r` | Replace drive |
| `t` | SMART self-test |
| `m` | Refresh SMART |
| `Esc` | From secondary screens → main two-pane; from main → dashboard |

The dashboard is the landing screen. Every other module returns to it with `Esc`.

## Media playback

- **Player**: mpv (orchestrated by Magvault via IPC). Handles 320p and HQ proxies, exact frame rate, original audio channels.
- **Audio**: system audio server. PipeWire on a normal Ubuntu 26.04 desktop; ALSA fallback for barebone/minimal systems. Magvault does not implement its own audio path.
- **Video**: kitty graphics protocol or sixel when the terminal supports it. Over pure SSH without graphics support, audio + status line only.
- **Proxy preference**: logging prefers server-generated 320p proxies. Client can pull them when ready. Explicit fallback to quick temporary local proxies for a single mag when offline or server proxies are not yet available.
- Camera raws are never used for casual playback.

**Desktop client** (later, separate)
- Standalone mouse-first application (egui/Vulkan or similar).
- Not part of the current terminal work. Terminal version remains primary.

## Encoder module

Mostly automatic: assignment to a real project queues a 320p job on the server. The module is the place to watch, manage, and override.

**Queue view**
- Depth, active jobs (progress, mag, type 320p/HQ/custom, profile, elapsed), waiting jobs, failed jobs.
- Per failed job: clear error reason (ffmpeg exit, disk full, missing source, bad profile, etc.).
- Actions: pause/resume queue, retry failed, cancel, re-queue, bump priority.

**New job screen (ad-hoc)**
1. Select mag (online mags, filterable by project).
2. Select files or whole mag.
3. Select output profile (from existing encoder profiles).
4. Destination is fixed: the `custom_encode/` folder (path in path.conf).
   Output lands under `custom_encode/<YYYYMMDD>_<mag-uuid>/<profile-name>/`.
   These files are **not** written into `proxies/db/` or `proxies/hq/`, are not linked as official proxies, and are not logged as Magvault assets. Pure encoder output.

**Rules / profiles**
- Show currently active default profile(s).
- One-key jump to the Profile Editor for encoder profiles.
- Strict proxy rules still apply (aspect preserved, exact frame rate, no audio downmix).

Dashboard stays light (queue depth + active progress). Full management lives in this module.

## Proxies

- `proxies/db/` — always-on 320p library proxies. Same folder naming as mags.
- `proxies/hq/` — optional full-resolution lower-bitrate HEVC (30-60 Mbps). Same naming. Generated only when requested.
- A 320p job is created only when a mag is assigned to a real project (ingest into a real project, or Project manager assignment). Temp mags are not encoded. Jobs already queued in Phase 0/1 for real projects stay queued.
- Per-asset (or whole-mag) toggle in the encoding stage decides what also goes to `hq/`. Noted for later.
- NLE-specific proxies (Resolve etc.) are created with bin exports and live with the bins, not here.

### Proxy encoding rules (locked, all proxy types)

- Resolution may change, but aspect ratio must be preserved.
- Frame rate must match the source exactly. No conversion, no pulldown, no approximation.
- Audio channels must never be downmixed. Channel count and layout stay identical to source. Codec or container may change; channels may not be collapsed.

## Library module

Available on both server and client.

**Server**
- Project → Mag → Clips → Player + Export list.
- “Add to list” updates `exportcard.txt` immediately.
- Export action starts the media copy. If any clip is cold, a cold-pull request is created for the Zmag manager.
- Status strip shows warm / cold / pulling.

**Client**
- Same four-pane layout.
- Keeps a local cache of 320p proxies (path in client path.conf, e.g. `client-proxies/`).
- Pull proxies action (or automatic on connect) fetches missing 320p proxies from the server for the mags being browsed.
- Clip list shows proxy status: local / missing / pulling.
- Export creates a request on the server. When the server finishes (including any cold pull), the client can pull the finished files.
- Offline: can browse recently synced mags and build a list; Export is queued until connected.

The export list the operator sees is the export card. The program uses the card to know which mags and clips to pull.

## Export bins (locked)

Path configured in path.conf. Default suggestion outside the magvault tree (e.g. separate ZFS dataset).

Each export is a folder whose name is assigned by the operator at creation time.

```text
bins/
  <operator-assigned-name>/
    exportcard.txt
    exportcard.txt.backup          # single previous version only
    <YYYYMMDD>_<mag-uuid>/         # original mag folder name, recreated
      <original clip names + sidecars>   # copied, never linked
```

- Only original media and matching sidecars. No proxies of any kind.
- Copies, not symlinks or hardlinks. Space saving left to ZFS dedup or the operator.
- Folder names and clip names are immutable and match the originals.
- Multiple source mags produce multiple original-named subfolders.
- Magvault discovers exports by walking the bins path and reading the cards. Folders are the record; a full export table in the database is optional.

### exportcard.txt

```text
name: Bamba-Cutaways
project_uuid: ...
project_name: ...
created: 2026-11-22T14:30:00
created_by: odofad
updated: 2026-11-22T16:15:00
notes: ...

# clips
# mag_folder | original_filename | source_path | optional_in | optional_out
20261118_abc123… | clip001.MOV | /mags/.../clip001.MOV | 00:01:12 | 00:01:45
...
```

When clips are added:
1. Copy current exportcard.txt to exportcard.txt.backup (overwrite any previous backup).
2. Write updated card with new clip list and refreshed updated timestamp.

### Export bins browser

Read-only viewer for existing exports.

- List of export folders under `bins/` (name, project, date, status).
- Open one → show the export card (clips, optional in/out) and the on-disk files.
- Status per clip or per export: warm / cold / copying / done.
- No editing and no delete in this screen.
- Shortcut (`e` or `l`) jumps to the Library module with this export open for editing.

**Status rules**
- Export status is `cold` if any clip is cold.
- Export status is `done` when all clips have been copied (and verified if verification is on).
- Date column shows the export card’s `created` date.
- On-disk listing includes original clips and their matching sidecars (names come from the source mag).


### Becoming cold

A mag becomes cold only by an explicit operator action (evict / mark cold).

- Allowed only if the mag has at least two complete placements on different zmags.
- Once cold, the working copy may be removed from the server.
- The placements remain in the database so the mag can be pulled back later.

## Zmag manager

A **zmag** is a set of 4 drives in ZFS RAIDZ1 used for server-side cold storage.

**Creation**
- Operator selects four raw drives.
- Command creates the pool with:
  - `recordsize=1M`
  - `compression=lz4`
  - `atime=off`
  - `magvault:type=zmag`
  - human name `zmag-01`, `zmag-02`, …
- Only pools with that property (or matching name pattern) are ever imported or mounted. All other zpools are ignored.
- Drives are named by `/dev/disk/by-id` (a multipath map by `dm-uuid-mpath-…`), never `sdX`.
- Multipath safe (decided 2026-12-09): paths are grouped by WWN and each disk is listed once; a multipath device is preferred over its paths when one exists; two paths to the same disk can never be marked (the helper refuses it too).
- Mixed drive sizes (decided 2026-12-09): as ZFS does, each drive is used at the smallest drive's size (the helper passes `-f` only for that, after its own raw-drive checks); the usable figure is worked out from the smallest drive.

**Create flow** (opened with `n` from the Zmag manager)
1. List available raw drives.
2. Operator marks exactly four.
3. Confirm auto-generated name (`zmag-NN`) and the fixed properties above.
4. Sudo password required.
5. Create the pool and mount it.
6. New zmag appears in the right pane.

**Local operation**
- Plug in drives → `i` (with the sudo password) imports and mounts only recognised zmags: pools named `zmag-NN`, by their by-id paths; one without `magvault:type=zmag` is exported again at once (decided 2026-12-10: sudo asks every time, so import cannot run unattended; no command is typed).
- Multiple zmags may be mounted simultaneously.
- Two-pane (or multi-pane) view: left = online server mags (filterable by project), right = contents of the selected zmag.
- Copy is whole-mag only.
- Copies use `rsync` behind the scenes (whole mag directory). Progress is shown in the operations strip.
- Role is chosen at creation (primary or backup).
- Auto-backup fills the chosen role:
  - A primary zmag receives mags that do not yet have a primary copy.
  - A backup zmag receives mags that do not yet have a backup copy.
- A mag has its first copy when it is on at least one primary zmag, and its second copy when it is on at least one backup zmag.

**Eject**
- `x` or an eject action runs `sudo zpool export` on the selected zmag (password required).
- After export the drives can be safely removed.
- The zmag disappears from the mounted list.

**Secondary screens** (opened by key, Esc returns to the main two-pane view)
- `s` — Snapshots: ZFS snapshot list for the selected mag or zmag. List, hold, destroy (with confirm). Inspired by ZFS Commander’s snapshot pane.
- `p` — Pool / drive health: status, scrub, replace drive, SMART. Inspired by zfleet’s pool inspector. Local pools only. Remote zmag stations are not managed this way.

**On-zmag manifest**
```text
id: zmag-01
role: primary   # or backup
created: ...
# list of mag UUIDs
```
Identity lives in the manifest and database, not in a UUID name.

**Remote zmag station**
- A second server can run the same zmag manager.
- Connects over SSH (keys only).
- Reports its zmags, receives copy/restore jobs, performs transfers locally, updates the central database.
- Appears to the operator as additional zmags.

**Cold pull**
- Driven by requests from the library/export side.
- Wrangler docks the correct zmag (local or remote); manager copies requested mags back to the server.
- Built in serve's zmag worker: no key. When a mounted zmag holds a complete copy, the whole mag is copied back (free-space check, rsync into incoming, SHA-256 check, rename into `mags/`, magcard rewritten from the database), the mag goes online and its requests complete. Otherwise the request waits as `dock_needed`, naming a zmag that holds it.

**Key module** (admin only)

Two ways to add a client:

1. **Generate on server**
   - Admin generates a key pair in the Key module.
   - Public key is written to the Magvault-managed keys file. `AuthorizedKeysCommand` serves it. The module does not edit `authorized_keys`.
   - Private key is shown once.
   - Admin can:
     - `w` write it to a chosen file, or
     - `u` write it directly to a mounted USB drive (lists removable drives, admin picks one, writes e.g. `magvault-client.key`).
   - After either action the private key is no longer stored on the server.
   - Leaving the generate screen without writing (Esc or otherwise) discards the private key. It is never stored.
   - Client never connects until it already has the private key.

2. **Accept a client public key**
   - Client generates its own key pair.
   - Admin copies the public key (USB, paste) and adds it via the Key module.
   - Public key is written to the Magvault-managed keys file. `AuthorizedKeysCommand` serves it. The module does not edit `authorized_keys`.

Both keep the admin as the only person who can grant access. No self-service enrollment.

The module lists existing keys, shows which client they belong to, and can revoke a key (remove from authorized_keys).

Private keys generated on the server are not stored long-term after they have been handed over. Only the public keys and a label (client name) are kept.

Database tracks every placement (mag UUID, zmag id, copy number, date, status). Backup view shows which mags have zero, one, or two-plus copies.

## Telemetry

Live dashboard numbers live in a RAM-backed file (tmpfs or /dev/shm) so frequent updates cause no disk wear. A periodic copy (default every 30 minutes) is written to disk for reboot survival or light history.

Both paths are in path.conf:

```text
telemetry_live=/dev/shm/magvault-telemetry.json
telemetry_disk=logs/telemetry-latest.json
```

Readable without root. The **server** dashboard reads the local file. A client may request a short status summary over SSH (connection state, queue depth) but does not pull the full telemetry file by default.

The server dashboard must show:
- Encoder queue depth and per-job progress.
- ZFS health for the working datasets (mags, proxies, bins, db and any other configured roots) — pool/dataset, mount state, used/available.
- Zpool health for every mounted zmag (overall state + any non-ONLINE drives) so failing disks are visible.





## Client ↔ server status

SSH reachable is not the same as the server committing.

- The client treats the server as ready only if `serve` answers a status/ping that means it is alive and accepting commits.
- If SSH works but `serve` does not answer, status is **server up, committer down**. Do not show “reachable” alone.
- Ingest and sync wait with that warning. They time out with a clear message. They do not spin forever.
- The dashboard uses the same check.

### Client issues on the server log

Operational client problems are also written to the server daily log, for debug when nobody is on the field machine.

- Sent over the existing SSH gate (a `log` verb, or with status). No new API.
- Server line includes the client label, for example: `WARN client rafiki  server committer down; ingest waiting`
- Only operational events: connect failure, serve down, timeout, ingest/sync error, sudo cancelled.
- Not keypresses. Not secrets (passwords, key material).
- Rate-limited so a stuck client cannot flood the log.
- The client still writes its own local log.


## Internal modules

Magvault is extended by modules we build. There are no third-party plugins.

- Each module is Rust in this repo (`src/<module>/` or a crate) with a fixed shape: name, keys, draw, on_key, cli command.
- Modules are compiled into the same binary. No dynamic `.so` loading. No WASM. No external plugin directory.
- A module may use only the shared services: config, database, log, gate, rsync, sudo helper.
- It must not write outside its configured roots.
- The dashboard menu lists enabled modules. Core (dashboard, ingest) is always present.
- Later phases (encoder, library, logging, zmag, settings, keys) are modules in this sense. They are not plugins.

## CLI and scripting

Magvault is terminal-first. It is not an API. There is no HTTP service and no client library.

### Help

- `magvault --help` lists commands only, grouped (server / client / both). One line each. No flag dumps.
- `magvault <command> --help` documents that command: purpose, flags, one example.
- `magvault help <command>` is an alias.
- Top-level help stays short as modules are added. Flags live on the command that uses them.

Every action the TUI can perform must also be performable from the CLI with flags, so a human, a shell script, or a bot can run it without a TUI.

- Non-interactive mode must work when the inputs are unambiguous (`--yes`, one discovered card, explicit paths, explicit set).
- If the input is ambiguous (several cards, missing project, smaller slave, pending sync), refuse with a clear message. Do not guess.
- `--yes` accepts guessed values that are already determined (camera profile, single card). It does not skip integrity or sudo checks.
- Bots and tests use the same binary and the same flags. No separate automation interface.
- Privileged actions (Prepare, Clean) still require sudo. Scripts must be able to supply that through the normal sudo mechanism.

## Threat model

Magvault handles original camera media and production metadata. The main risks are data loss, silent corruption, unauthorized access, and privilege misuse.

### Assets
- Original camera files and sidecars (irreplaceable)
- Mag cards, export cards, ASC MHL
- Database (index and metadata)
- SSH client keys and the sudo helper
- ZFS pools and zmags

### Actors
- Operator on the server (magvault user)
- Field client (magvaultclient via SSH key)
- Admin (same as server user for now)
- Remote zmag station (later)

### Threats and mitigations

| Threat | Mitigation |
|--------|------------|
| Accidental or malicious overwrite of originals | Originals are never renamed or edited. Copies are verified. Soft lock warns before reuse. |
| Silent corruption | SHA-256 at ingest. Every later copy verified against stored hash. Mismatch is an integrity error; nothing is committed. |
| Path traversal or write outside roots | All paths resolved against configured roots. Incoming refused if cross-filesystem or under /tmp. Clients never write directly to mags/. |
| Unauthorized client access | SSH keys only. Forced command + restrict. AuthorizedKeysCommand. No passwords. Admin verbs refused on the client gate. |
| Privilege escalation | Single root-owned helper. timestamp_timeout=0. Magvault user has no general sudo. No root login. |
| Database / file divergence | Database authoritative for metadata. Manifest fixed at ingest. Mismatches reported, never auto-resolved. Magcard backed up before rewrite. |
| Key material leakage | Private keys shown once, written to file or USB, then discarded. Not stored on the server after handover. |
| Log injection or secret leakage | Structured log lines. No keys, passwords, or full paths that leave the system in logs. |
| Denial of service via large ingest | Free-space checks before copy. Incoming cleaned on failure. |

### Phase gate
Each phase must pass:
1. Functional tests on real hardware
2. Security review against this threat model (new code paths, new privileges, new trust boundaries)
3. Fixes for any findings

Only then does the next phase start.

### Out of scope for v1
- Multi-tenant isolation beyond Unix users and SSH keys
- Encryption at rest beyond what ZFS provides
- Formal penetration testing
- Protection against a compromised root or physical access to drives

## Implementation defaults

These are the remaining recommendations from `docs/technical-review-and-spec.md` that are adopted as defaults. They were not owner decisions; they are the smallest consistent choices an implementer should follow unless a later decision overrides them.

### Process and transport
- `magvaultd` daemon + TUI client. Client talks to the server over SSH with a forced-command gate.
- Per-client `incoming/` spool (via `rrsync -wo`). Server commits into `mags/` after verification. Clients never write directly to `mags/`.
- Staging is never `/tmp`. Use a path on the mags dataset or a dedicated staging dataset.

### Naming and paths
- Mag folder names use the full UUID. Short forms are display-only.
- Relative paths everywhere in cards and manifests. No absolute paths stored in magcard or exportcard.
- Export layout recreates the original relative path under the mag folder inside the bin.

### Cards and manifests
- `magcard.txt` and `exportcard.txt` use a simple `key: value` header plus a `# manifest` or `# clips` section.
- Pipe `|` is the field separator in list sections. Reject lines that contain extra pipes or control characters.
- ASC MHL is written at ingest. Later copies (zmag, cold pull) can write additional MHL generations.
- Logging fields live in a `# logging` section (already locked).

### Schema notes
- Camera is always a profile id (or empty). No free-text camera model in the database.
- One media file = one clip in v1. Spanned/chaptered clips are a later feature.
- `archived` status is not used. Cold is the terminal state for a mag that has been evicted.
- Cold-pull requests link to the export that triggered them.

### Security
- SSH keys for clients are served via `AuthorizedKeysCommand` reading a Magvault-managed file. Not a hand-edited `authorized_keys`.
- Forced command + `restrict` on client keys. Admin verbs are refused over the client gate.
- Sudo helper is the only privileged path (already locked). `timestamp_timeout=0`.
- Input validation on every path and filename that crosses the SSH boundary.

### Other
- Snapshot creation is external (cron or ZFS auto). Magvault only lists, holds, and destroys.
- Offline logging conflicts: per-field last-writer-wins, with a WARN log line.
- RAW formats without an ffmpeg decoder: proxy job fails with `unsupported codec` and is logged. No vendor SDK in v1.
- Log day boundary is UTC.
- USB master/slave: master = staging + sync source; slave = mirror only. Or drop the distinction if it adds no value.

Full rationale and the complete specification are in `docs/technical-review-and-spec.md`.

## Roadmap

### Phase 0 – Foundation
- Config directory + path.conf + system pointer file.
- SQLite schema.
- Manual-path ingest: probe, confirm, hash at ingest, verified copy, magcard.txt + ASC MHL, DB records. 320p job only if the project is real.
- Conflict handling (database wins for metadata, magcard backed up).
- Basic shell only.

### Phase 1 – Client ingest & field backups
- Card discovery.
- Full client ingest (staging, USB, direct, mirror).
- Prepare formats USB as ext4.
- Reconnect-and-sync, pending-sync safety.
- Server confirmation + autoclean (after two backups).




### Assignment pull-back

When a producer assigns a temp mag to a real project:

- Server updates `project_id` and rewrites `magcard.txt` (previous card backed up).
- Encode is allowed only after assignment.
- On the next sync or status, the server sends mag UUID → real project.
- Client updates its local record and any staged `magcard.txt`.
- When the field set is next mounted, the client compares each magcard's project_uuid with the cached server mapping and rewrites only the cards that differ (master and slave). It backs up the old card first and changes project keys only.
- Folder name does not change. Media is not copied again.
- Until the set is seen, drives may still say `(T)`. Server is the authority.
- Client shows “assigned, drives not updated” if the set is absent.


### Temp project names

- No auto-merge. A temp project is never attached to an existing project because the name matches.
- Dump and sync are not blocked. The mag is pulled to the server and stays temp.
- If the name already exists on the client, the client refuses to reuse it for a new temp project.
- In the Project manager, a producer either merges the temp into the existing project or assigns a new name.
- Real projects may still attach a mag when the operator selects that open project. Closed projects never receive new mags.

### Offline temp project

Never refuse a dump because the server is down.

- Ingest `n` (new project) always creates a temp project. There is no real-project create on that screen.
- The new project screen has editable fields (name, FPS, optional requirements, notes). Edit and delete actions are available on temp projects while they remain temp and have no assigned mags.
- Temp projects show a `(T)` suffix.
- Operator sets a project name and FPS (other requirements optional). Once mags are assigned to a temp project, edit and delete are locked until those mags have synced to the server. Delete always asks first.
- Dumping and uploading are unhindered. Approval only gates the encode pipeline, not the copy.
- Dump proceeds as normal and gets a UUID. Copy can go to staging and/or the field set.
- When the server is reachable, the mag is pulled up.
- It does not enter the encode pipeline.
- It sits in waiting until the Project manager assigns it to a real project.
- Anyone can create a temp project. It is not in the final archive until a producer approves it in the Project manager and assigns it to a real project.


### Project manager — Phase 2

Server-only. The producer reaches it by a normal SSH login to the server (separate from the client gate key), then runs `magvault ui`. The client does not show the Project manager.

- Create a real project (name, requirements from the fixed lists, FPS required).
- List open, closed, and temp projects.
- Merge a temp into an existing real project, or assign a new name.
- Edit requirements. A change only affects the incompatibility warning on later ingests. Old mags are not rewritten.
- Job card is the client view of an open project's requirements.


**Encoder backend**
- `magvault.conf`: `encoder: gpu|cpu` (default gpu), `default_profile_320p: default-320p`, `default_profile_320p_gpu: default-320p-gpu`, `vaapi_device: /dev/dri/renderD128`.
- `gpu`: AMD VAAPI (`h264_vaapi`) with the GPU profile. If the render device is not usable at start, use the CPU profile and log WARN once.
- If a job fails on the GPU, rerun it once on the CPU profile and log WARN. If the CPU run also fails, the job is failed with the CPU error.
- `cpu`: libx264 with the CPU profile.
- Server setup: `magvault` in group `render`. Check with `vainfo`.
- Decode on CPU, encode on GPU. Convert to 8-bit 4:2:0 (`format=nv12,hwupload,scale_vaapi`) so every camera works the same way. Width is computed from the probed source and passed to `scale_vaapi`.


**Phase 2 schema (before coding)**
- `projects.kind`: `temp` or `real`. Default `temp` for ingest `n`.
- `projects.approved_at`, `projects.approved_by` for the producer merge.
- Merges are recorded in `project_log`. Existing projects migrate as `real`.
- `projects.requirements`: FPS required; other fields optional. GOP not format.

### Phase 2 decisions

- Encode runs on the server. Clients do not encode. `magvault.conf`: `encoder: gpu|cpu`, `default_profile_320p` (CPU), `default_profile_320p_gpu` (GPU). CPU profile is `default-320p` (libx264, CRF, preset). GPU profile is `default-320p-gpu` (h264_vaapi on AMD, its own rate control). With `gpu`, use the GPU profile if it works. If there is no GPU, or a job fails because the GPU encoder failed, rerun that job once on the CPU profile and log WARN.
- A 320p job is created only when a mag is assigned to a real project. Temp mags are not encoded.
- Telemetry on day one: queue depth, disk free, serve heartbeat.
- Temp projects: ingest `n` always creates a temp project. FPS is required. No auto-merge by name. Client refuses a name already in use locally. Producer merges or renames in the Project manager.
- Real projects are created only in the Project manager on the server. A producer reaches it by a normal SSH login to the server (not the gate), then runs `magvault ui`. The client stays thin: `n` creates a temp project. The producer key on the client only edits the Job card.
- Key manager in Phase 2 is a TUI.
- Clean: field does not manage archive copies. Server ZFS is the primary defence. USB may be wiped once synced.

### Phase 2 – Proxies, encoder, dashboards, projects, keys
- 320p encode worker. Jobs start only on assignment to a real project.
- Encoder module (queue + ad-hoc to custom_encode/).
- Server dashboard (landing) and client dashboard. Library is a stub only. Full Library is Phase 3.
- Telemetry file.
- Project manager: create real projects, set requirements, merge or rename temps, Job card on the client.
- Key manager TUI: generate, accept, revoke, producer flag.

### Phase 2.5 – Client and gateway deploy
- Client terminal with Clients and Connections submenu on the dashboard.
- Deploy client: SSH push of the Magvault binary, packages, key, config, and WireGuard client config. Nothing is downloaded or executed on the client.
- Deploy gateway: install WireGuard, generate keys, write hardened config, start the tunnel, back up the config to the ZFS dataset. Asks to change DNS if a gateway is already active (talking and pinging). Key rotation switch for leaks. Last-known-good config with alive check and auto-revert.
- Client config and WireGuard backup rules. No USB key copy. Server does not store client private keys.
- Supported only on Ubuntu Server or supported LTS desktop.
- Producer key and Job card are Phase 2, not deferred.

### Phase 3 – Logging & Library
- Logging module (fields written to magcard # logging section).
- Library on server and client (local proxy cache, pull proxies).
- Export card updated on add.
- Cold-pull request generation.

### Phase 4 – Zmag manager
- Create zmag (role primary/backup chosen at creation).
- Two-pane whole-mag rsync copy.
- Auto-backup fills the chosen role.
- Eject (zpool export).
- Explicit evict to cold (requires ≥ 2 placements).
- Placement tracking + on-zmag manifest.
- Local pool health.
- Built beyond the list (decided while building): import (`i`, by-id paths), forget a zmag, the recycle bin
  with clearing through the helper, cold pull on export, drive replace (`r`; a drive SMART calls failing is
  refused), multipath path state in pool health and the log.

### Phase 5 – Remaining modules
- Export bins browser (read-only, shortcut to Library).
- Profile Editor (admin).
- Key module (admin, generate or accept, USB export, discard on leave).
- Logs viewer (file-based, 30-day default).
- Settings (admin on server, client-relevant on client).
- Sudo helper (single root-owned binary, password every time).

### Phase 6 – Polish & optional desktop
- Remote zmag stations.
- Split function.
- HQ proxy toggle.
- Separate mouse-first desktop client.
- Packaging and docs.

## Borrowed ideas

See NOTES.md. Main ones in use:
- Verified SHA-256 full-card copy from BitMatch.
- Camera detection seed list from BitMatch.
- Keep original names + sidecars.

## Open points

- Exact terminal UI details still open in some mockups (truncation at 120×36, a few key letters).
- Encode queue implementation details (how the server notices a new mag and enqueues the job).
- Card-layout detection completeness and fallback.
- Telemetry JSON schema.
- Failure and retry semantics for every copy path.
- Details of the later split UI.
- Offline logging conflict rule (needed when client logging ships).

### Prepare

Prepare formats the selected USB drive.

- Filesystem: ext4 (default).
- Clear warning that all data on the drive will be destroyed.
- Sudo password required.
- After format, Magvault writes its manifest and the drive is ready for ingest staging.
- Mac compatibility is not a goal for field USBs. A Mac that needs the data uses a network pull or a separate export.


## Proposal 2026-12-11: projects, mag and clip names, Library, Logging (under review, not yet locked)

**Status: PROPOSAL.** Written from a design session with the owner (Wium Dörnbrack) on 11 December 2026, while trying the server TUI at `6562fcb`. Nothing here is locked and nothing is built. Every locked rule elsewhere in this file stays in force until the owner accepts a point below and the locked text is edited. Where this proposal disagrees with locked text, each subsection starts with an **Affects:** line that names the sections and lines it would change. Those lines are not rewritten here.

- Line numbers in the **Affects:** lines are for this file at `c7c1fac`, before this section was added.
- The session notes are in `NOTES.md`, "Design session 2026-12-11".
- Mockups (`docs/mockups/`), `docs/glossary.md`, `docs/formats.md` and `docs/tui-cli-parity.md` are not changed by this proposal. They would be updated in the same change as any accepted part (coding rulebook §8).
- Terms as in `docs/glossary.md`: mag, zmag, temp / real project, producer, operator, data wrangler, serve, helper.

**Summary of the proposal**
- Hide the complexity from the operator: readable names for mags and clips, UUIDs only in a details line and in logs.
- A project becomes a folder of mags in the interface. A mag can be in several projects (many-to-many).
- A fixed **Unassigned** project at ingest, for low-volume shoots where nobody wants to choose a project at the card.
- The Project manager sets projects up and lists their mags. The Library does the sorting (assign, move, copy, remove) and the finding (two tabs, quick and advanced search).
- Logging gets content, animals, people, behaviour and location, more shot types, readable clip names, and quick picks in a config file (`logging.conf`).

### P1. Goal and the rule for names on screen

**Affects:** the mockups in `docs/mockups/` (library, logging, ingest, export-bins, zmag-manager, encoder) all list mags by folder name (`20250520_a3f9c2`); "Dashboard" key `d` (line 822, show / hide UUIDs); "Naming and paths" (line 1250: "Short forms are display-only").

- Goal: the operator should never have to read a UUID.
- A UUID may appear on screen only in the **details line of the selected item** and in logs. Never in a project name, a mag name, a clip name, a list or a popup.
- Wherever a mag is listed (Library, Logging, Project manager, Zmag manager, Encoder, Export bins) it shows its **display name** (P2). The display name is the one it has in the project that is in context (the project being viewed, filtered on, or the export's project). With no project in context it is the name in its first project (the one it joined earliest).
- The raw camera file name is also treated as a detail: clips show a readable name (P7) and the original file name moves to the details line.
- Folders on disk, `magcard.txt`, `exportcard.txt` and the log files keep UUIDs and original names. This is display only.
- Names contain no spaces. Words are joined with underscores. Project labels typed with spaces are shown with underscores.
- `(T)` stays on **project** names only, while the project is temp. It is not part of a mag's display name, so approving a temp does not add or remove characters in every mag name.

### P2. Mag display names

**Affects:** "Directory layout (locked)" (mags folder, lines 56-58, unchanged); "Mag rules (locked)" lines 99 and 106; "Mag card format" (lines 547-572); "Conflict handling" (574-582); "`.cam` file schema (locked)" (314-353); "Schema notes" line 1261; "Naming and paths" line 1250; `NOTES.md` "Explicitly not taking: Renaming files into house patterns".

**Format:** `YYYY_MM_DD_Project_Camera_MagNN`

| Part | Rule |
|------|------|
| `YYYY_MM_DD` | The confirmed shoot day (the same date as the folder's `YYYYMMDD`). |
| `Project` | The project label, spaces as underscores. For Unassigned: `Unassigned`. |
| `Camera` | The short name from the camera profile. With no profile: the free-text camera with spaces as underscores. `Unknown` if there is none. `Mixed` for a mag whose card names several cameras (`mixed_cameras`, line 98). |
| `MagNN` | One running number **per project**, across all cameras, in the order mags join the project. Never reused, even if a mag leaves. At least two digits (`Mag03`), growing past 99 (`Mag100`). |

Examples: `2025_05_20_Lions_At_Home_FX6_Mag03`, `2025_05_20_Unassigned_FX6_Mag07`.

- **Display only.** The mag folder stays `<YYYYMMDD>_<mag-uuid>` and is never renamed (line 99 stays true).
- **Stored.** The display name is stored in the database (per mag and project, see P3) and written into `magcard.txt`, so a folder still explains itself without the database.
- **The name depends on the project.** A mag in two projects has a name and a number in each.
- **Who gives the number.** serve, the only writer. A mag that serve has not committed yet (an offline client) shows `..._FX6_New` instead of `MagNN`. The number appears after sync.
- **When the name is rewritten.** When the project is renamed, a temp is approved or merged, or the mag joins a project. The mag card is rewritten each time (previous card backed up, as for any card rewrite).
- **Camera short name.** The `.cam` schema has `name:` and `id:` only (`name: Sony A7S III`). The proposal adds an optional `short_name:` key (`FX6`, `A7SIII`). Unknown keys are already ignored (line 351), so older readers are not hurt. A profile without `short_name:` falls back to its `id:` with the dashes and case as written (`sony-a7siii`). That is ugly, so every shipped profile should get a `short_name:`.
- **Free-text camera.** Line 1261 says "Camera is always a profile id (or empty). No free-text camera model in the database", but line 130 says "or free text if no profile". The free-text fallback in the name needs somewhere to keep the text (see open question 7).

### P3. Projects are folders of mags (many-to-many)

**Affects:** line 93 ("No project folders on disk", unchanged: still true); "SQLite schema" `### projects` (116-123) and `### mags` line 127 (`project_id`, required); "Mag rules" line 106 (project link on the mag card); "Mag card format" lines 555-556 (`project_uuid`, `project_name`); "Conflict handling" (574-582, "project assignment"); "Soft lock" (216-242, `production_name`, line 225); `### exports` line 180 and `exportcard.txt` lines 986-987 (`project_uuid`, `project_name`); "Assignment pull-back" (1300-1312, line 1304); "Offline temp project" (1322-1336); "Temp project names" (1314-1320); "Project open / closed rule" (284-290); Zmag manager line 1056 and Encoder line 913 (filter by project); `docs/glossary.md` "Project" ("A named collection of mags").

A project is a database grouping, not a folder on disk. It behaves like a folder of mags in the interface. A mag may be in **several** projects. Its data exists once.

- **Copy assignment** puts a mag in one more project. No media is copied.
- **Shared by the mag, not the project:** logging, proxies, the 320p encode, soft lock, zmag placements and magcard. Logging a clip once logs it in every project.
- **A mag always has at least one project.** Removing its last one puts it in Unassigned (P4).
- **Closed projects never take mags** (assign, move or copy). A mag already in a closed project stays there.
- **Removing a mag from a real project asks first.** The prompt says how many of its clips are on export lists of that project. Proxies and exports already point at it.
- **Merge** of a temp project into a real one (existing) now means: link every mag of the temp to the real project (each gets the next free number there, in ingest order) and unlink it from the temp, then close the temp. A temp project with no mags left after a Library move also closes on its own.

**Schema change** (needs a database version bump and a migration, coding rulebook §15):
- `mags.project_id` is **removed**. Migration: one link row per existing mag, numbered per project in `ingested_at` order.
- New table `mag_projects`:
  - `mag_id`, `project_id` (primary key together)
  - `mag_number` (the `NN` in `MagNN`; unique per project)
  - `display_name` (stored, see P2)
  - `added_at`, `added_by` (who or which key; for the log)
- `projects.next_mag_number` (integer, starts at 1). The counter is what makes numbers never reused: deleting a link row does not lower it.
- `projects.kind` (temp / real, Phase 2 schema, line 1359) gains a third value for the fixed Unassigned project (P4).

**Knock-on effects to settle when this is accepted:**
- **Mag card** (`magvault-magcard/1`, `docs/formats.md`): the single `project_uuid:` and `project_name:` header lines become a `# projects` list, one line per project: `project_uuid | project_name | mag_number | display_name`. That is a format version bump (`/2`). Readers keep accepting `/1` (one project, no number).
- **Conflict handling and reconcile:** "project assignment" is compared as a list. The database still wins and the old card is backed up first.
- **Assignment pull-back:** the server sends mag UUID → list of (project, number). The client compares the list on the field set's cards with its cached mapping and rewrites only the cards that differ (old card backed up first, project keys only), exactly as today. Drives may still show the old list until the set is seen.
- **Soft lock:** it records one `production_name`. With two projects, the lock needs to say which production used the mag. Proposal: record the project it was locked from.
- **Exports:** `exports.project_id` and the export card's `project_*` lines name one project. The export is made while browsing one project, and that project's display name is used. Exports made from By mag (no project) take the mag's first project.
- **320p jobs:** a mag is encoded once, when it first joins a real project (and, if open question 1 is yes, also in Unassigned). Leaving or joining a second project queues nothing new.
- **Zmag:** a mag is one placement per zmag, whatever the number of projects. The Zmag manager's project filter (`f`) shows a mag under each of its projects.

**Not changed:** mags are never merged (line 108). The folder name, the shoot day, the SHA-256 and the ASC MHL inventory.

### P4. Unassigned at ingest

**Affects:** "Ingest flow" step 4, line 597 ("Assigns to an existing open real project, or creates a temp project... Never creates a real project"); step 8, line 605 and "Proxies" line 931 ("Temp mags are not encoded"); "Phase 2 decisions" line 1367; "Offline temp project" (1322-1336); `docs/mockups/ingest.md` project pane (line 918, "Open projects only"); `docs/glossary.md` "Temp project" and "320p proxy".

Some shoots are small. The operator wants to dump and copy to the server without thinking about projects. The data wrangler sorts it out afterwards.

- A fixed project **Unassigned** always exists. It cannot be renamed, closed or deleted. It is offered **first** in the ingest project list, above the open real projects.
- It has a well-known fixed id, the same on every machine, so an offline client can pick it with no server. (`projects.kind` gets a third value for it, see P3.)
- **Camera, format, gamma, gamut, shoot day and FPS stay required at ingest**, Unassigned or not. Unassigned only skips the choice of project.
- Mags in Unassigned are sorted later in the Library (P6): `a` moves them out, `+` copies them to another project.
- Assigning a mag out of Unassigned (`a`, a move) takes it out of Unassigned. A copy assignment (`+`) leaves it in Unassigned as well. Removing a mag's last project puts it back in Unassigned.
- Unassigned never shows a requirements warning (it has no requirements).
- **Temp projects stay as they are** (ingest `n`, `(T)`, producer approves or merges). Unassigned is one built-in bucket beside them, not a replacement.
- **320p proxies:** the open question is whether Unassigned mags get their 320p proxy straight away so the wrangler can preview while sorting. Suggested: yes, because a proxy is made once per mag and is needed whichever project it ends up in. If yes, lines 605, 931 and 1367 and the note in the encoder profile (line 382, "Queued only after assignment to a real project") change to "queued when the mag first joins a real project **or Unassigned**".

### P5. Project manager (server only): setting up projects

**Affects:** "Project manager — Phase 2" (1338-1362); `docs/phase2.md` Slice 2 key table (Project manager keys `n e a m c r d`); "Producer key" and `magvault-producer` (lines 514-531, line 524); `docs/mockups/` (no Project manager mockup exists yet).

The Project manager stays the place where a **project is set up**. It no longer has to be the place where mags are sorted.

- **Does:** create a real project, edit it, close or reopen it, approve or merge temps, set requirements. Unchanged.
- **Right pane: the mags in the selected project.** Read only. One row per mag: display name, camera, FPS, shoot day, logged count (`4/11`). No assigning here (that is the Library, P6).
- **`z` sends the project to a zmag.** A popup lists **only mounted** zmags, each with free space and how many of this project's mags are already there, e.g. `zmag-03  1.8 TB free  3 of 12 here`. Enter queues the copy of the missing mags. If no zmag is mounted, the popup says so and points to the Zmag manager.
- A shared mag is copied once per zmag. A cold mag (not online) can't be copied from the server and is skipped, and the answer says how many.
- Free space is checked for the whole set before anything is queued. The answer reads like `12 mags queued to zmag-03, 3 already there`.
- `z` is free in the Project manager today (existing keys are `n e a m c r d`, `Esc`, `F1`).
- **Who can press `z`:** `zmag-copy` is admin only (`docs/formats.md`), and the producer's `magvault ui` login has no write rights except through the producer spool. See open question 9.

```text
 MAGVAULT  ·  Project manager                                          server · admin
┌─ 1 Projects ─────────────────┐╔═ 2 Mags in Lions_At_Home ════════════════════════════════════════════════╗
│   Unassigned         fixed   │║ mag                                     camera   fps  shot day    logged ║
│ ▶ Lions_At_Home      open    │║ 2025_05_18_Lions_At_Home_A7SIII_Mag01   A7SIII   25   2025-05-18  11/11  ║
│   Bamba_Cutaways     open    │║ 2025_05_19_Lions_At_Home_FX6_Mag02      FX6      25   2025-05-19  22/22  ║
│   Night_Drive (T)    temp    │║ 2025_05_20_Lions_At_Home_FX6_Mag03      FX6      25   2025-05-20   4/11  ║
│   Karoo_Doc_2024     closed  │║                                                                          ║
│                              │║ id 20250520_a3f9c2…  (details line, selected mag only)                   ║
│                              │║                                                                          ║
└──────────────────────────────┘╚══════════════════════════════════════════════════════════════════════════╝
 n new · e edit · a approve · m merge · c close · z send to zmag · r refresh · d details · F1 · Esc

 ┌─ Send Lions_At_Home to a zmag ───────────────────────────┐
 │ ▶ zmag-03   1.8 TB free   3 of 12 here                   │
 │   zmag-04   0.4 TB free   0 of 12 here   not enough room │
 │ Enter queue the missing mags · Esc cancel                │
 └──────────────────────────────────────────────────────────┘
```

### P6. Library: sorting and finding

**Affects:** "Library module" (941-959, "Project → Mag → Clips → Player + Export list"); "Shared key convention" (798-855, line 814 "Module-specific actions use single letters"); "Export bins (locked)" (961-1001); "Phase 3 – Logging & Library" (1383-1387); `docs/mockups/library.md` keys table (`a` add to list, `e` export, `p` pull proxies) and layout (four panes); "Zmag manager" copy (whole mag only, line 1057); `docs/tui-cli-parity.md` (every TUI action needs a CLI command, coding rulebook §20).

The Library is where footage is **sorted and found**. Exports are unchanged.

**Two tabs**

| Tab | Shows |
|-----|-------|
| **By project** | Projects as folders: Unassigned first, then open, then closed. Open one to see its mags by display name. A mag in two projects shows under both. Below the mag list the existing Clips, Player and export list panes work as today. |
| **By mag** (all mags) | Every mag once, newest shoot day first. Columns: shoot day, camera, FPS, project(s), logged count, status (warm / cold / hot & cold). A mag in several projects shows its first project's name plus `+1`. The details line of the selected mag lists all of them (and the UUID). |

Both tabs open the same mag and clip view, so logging, playback and exports behave the same whichever way you got there.

**Selection**
- `Shift+↑` / `Shift+↓` extends a range of mags. `Space` toggles one mag. The footer shows `4 mags selected`.

**Keys (proposed)**

| Key | Action |
|-----|--------|
| `a` | **Assign / move.** Opens a popup of open projects (Unassigned first, closed ones not listed) with a search box that filters as you type. It moves the selected mags out of Unassigned, or reassigns them out of the project being viewed. In By mag, a mag in several projects asks which project to move out of. Enter confirms with one line: `Move 4 mags from Unassigned to Lions_At_Home?` |
| `+` | **Copy assignment.** Same popup. The mags stay where they are and are also added to the chosen project. |
| `-` | **Remove from this project.** Asks first. A mag whose last project is removed goes back to Unassigned. |
| `z` | **Push to zmag.** The selected mags, or the whole project if none are selected, through the same mounted-zmags popup as the Project manager. |
| `/` | Quick search (By mag). |
| `?` or `Ctrl+F` | Advanced search (By mag). |
| `Esc` | Clears a search. Otherwise returns to the dashboard as everywhere. |
| (tab key) | Switch tab. Placeholder: `t`. Not chosen. |

- The popup does not list temp projects as targets. Temps are approved or merged in the Project manager. A mag in a temp project can still be moved out to a real project here, which queues its 320p job as any first join of a real project does.
- **Server and admin only:** assign, move, copy and remove. Clients and operators browse but cannot regroup. On the server this means the admin login (`magvault`), which is how the data wrangler works. The `magvault-producer` login has only the Project manager (line 524).
- **Everything is a request** that serve applies and logs (one write path, coding rulebook §13). Each needs a CLI equivalent (§20), e.g. an `assign` / `link` / `unlink` command. Names not chosen.
- **Push to zmag:** it queues one existing copy per missing mag after one free-space check for the set. A shared mag is copied once per zmag. Mags added to the project later are **not** pushed on their own. The project shows `2 mags not on zmag-03` so it is easy to top up. Same cold-mag rule as P5.
- Several actions in one go (`a`, `+`, `-` on 4 marked mags) are one request that serve applies all or nothing.

**Search (By mag tab)**
- **Quick search, `/`:** type and the list filters as you type. It matches display name, project, camera, shoot day and notes. `fx6 2025_05` narrows to FX6 mags from May 2025. Words are ANDed. `Esc` clears.
- **Advanced search, `?` or `Ctrl+F`:** a form over **logged data**. Fields: words in description, tags, animals, people, behaviour, location, camera, project, date range, minimum stars, slow-mo only. Words can be joined with `OR` / `AND`. Example: `lions OR leopards`, camera `FX6`, 4 stars or more.
- **Results are per clip.** Each row shows the mag display name, timecode, rating and tags. `Enter` plays the clip (320p proxy). Results can be added to an export list, or you can jump to their mag.
- **It only finds what was logged.** A clip nobody tagged `leopard` will not show up for `leopards`.
- **Later idea (not in this proposal):** run the 320p proxies through an animal detector, like the SpeciesNet setup on eagle, to tag clips automatically.

```text
 MAGVAULT  ·  Library  ·  By mag                                                  server · admin
 Tab:  [ By project ]  [ By mag ]                              search: fx6 2025_05▏
╔═ Mags (all) ═══════════════════════════════════════════════════════════════════╗
║    shoot day   camera   fps  project(s)            logged   status             ║
║ ▶  2025-05-20  FX6      25   Lions_At_Home         4/11     warm               ║
║ ■  2025-05-19  FX6      25   Lions_At_Home +1      22/22    warm               ║
║ ■  2025-05-19  A7SIII   25   Unassigned            0/14     warm               ║
║    2025-05-18  A7SIII   25   Lions_At_Home         11/11    cold               ║
║                                                                                ║
║ 2025_05_20_Lions_At_Home_FX6_Mag03 · id 20250520_a3f9c2…                       ║
╚════════════════════════════════════════════════════════════════════════════════╝
 2 mags selected (■) · a assign · + copy to · - remove · z push to zmag · / search · ? advanced · Esc
```

### P7. Logging screen: names, new fields, `logging.conf`

**Affects:** "Logging module" (742-776), "Logging fields (locked)" (751-762, line 760 shot type), "Logging screen behaviour" (766-776, lines 768 "Layout", 776 "logged/unlogged markers"), "Logging on the mag card" (734-740, line 740 field list), "SQLite schema" `### clips` (139-155) and `### clip_tags` (157-160), "Export bins (locked)" lines 976-978 ("Folder names and clip names are immutable and match the originals") and "exportcard.txt" (982-1001), "Directory layout (locked)" `config/` (46-52), "Camera profiles" (302-312, reload on startup or manual reload, line 306), `docs/mockups/logging.md`, `docs/formats.md` (`log-clip` request, `# logging` columns).

**Mag list.** The left pane uses mag display names: `2025_05_20_Lions_At_Home_FX6_Mag03  4/11`. The UUID is in the details line only.

**Clip names**
- Each clip gets a **fixed number in its mag at ingest**, in the order of the manifest (file order). New column `clips.clip_number`. It never changes and is never reused. Existing mags get numbers from the manifest order at migration.
- **Not logged yet:** the clip shows `Clip_014`. The raw camera file name moves to the details line.
- **Logged:** once **Content** is set, plus an **Animal** where the content is Animal, or a **Person** where it is Presenter, Interview or Voice_over, the clip gets a readable display name:

  `<Content>_<Subject>_<ShotType>_<NNN>`

  | Part | Source |
  |------|--------|
  | `Content` | The **first** content picked (order is kept). |
  | `Subject` | Animal: the first animal. Presenter, Interview, Voice_over: the first person. Landscape: the location. BTS: none. |
  | `ShotType` | The shot type, if set. |
  | `NNN` | The clip number, three digits (`014`), wider past 999. |

  Examples: `Animal_Lion_Wide_014`, `Interview_John_Smith_Medium_003`, `Landscape_Mana_Pools_Drone_021`.
- **Missing parts are dropped.** No shot type: `Animal_Lion_014`. A Landscape with no location: `Landscape_Drone_021`. Content, the Animal or Person that the content needs, and the number are never dropped. If the content needs a subject and there is none, the clip is not named yet and still shows `Clip_NNN`.
- Spaces become underscores. Anything other than letters, digits, `_` and `-` becomes `_`, and runs of `_` collapse.
- **The name is derived**, not a stored field: it follows the logged fields and the clip number, so editing the first animal changes the name. It is also written into the clip's line in the mag card's `# logging` section (a new `display_name` column) so a folder explains itself. The database wins on conflict.
- **Where each name is used.** The short name goes in the clip list. Search results and export lists put the mag display name in front: `2025_05_20_Lions_At_Home_FX6_Mag03_Animal_Lion_Wide_014`.
- **Camera originals are never renamed.** This is display only.
- **Exports keep original names.** Line 978 says folder and clip names in a bin match the originals, and this proposal keeps that: the copied files keep their original names. The readable name goes into `exportcard.txt` (a new last column on each clip line). Whether people also want renamed copies is open question 3.
- **"Logged"** in the existing logged / unlogged markers (line 776) is not defined in the locked text. This proposal does not change it. Whether the marker should follow "has a readable name" is open question 8.

**New fields** (alongside the locked ones: description, tags, rating, slow motion, technical note, shot type, camera operator, director / producer)

| Field | Type | Behaviour |
|-------|------|-----------|
| **Content** | Multi-select quick picks | Animal, Landscape, Presenter, Interview, Voice_over, BTS. More than one allowed (a presenter next to a lion). The first one picked drives the name. |
| **Animals** | Type then pick, chips | Quick picks: Lion, Leopard, African_Wild_Dog, Cheetah, Elephant, Hyena. A new typed value is remembered. Species are spelled as in the SpeciesNet wildlife database (the owner's setup on eagle) so searches line up later. |
| **People** | Type then pick, chips | Typed person names. Previously used names pop up, with the same chip behaviour as tags, so `Jon` and `John` do not both end up in there. |
| **Behaviour** (optional, animals) | Quick picks | Hunting, Feeding, Resting, Playing, Mating, Moving. |
| **Location** (optional) | Type then pick | Typed and remembered, e.g. `Mana_Pools`. |
| **Shot type** (existing) | Quick picks | Gains Extreme_close, Drone, Timelapse, Macro, Tracking, POV, on top of Wide, Medium, Close, Aerial. |

**Quick picks in `config/logging.conf`**
- Plain text, in the config folder, listed next to `encoding.conf`. Edited by hand.
- A `format: magvault-logging/1` first line like the other config files (`docs/formats.md`). `#` starts a comment. Values are separated by commas.

```text
format: magvault-logging/1
content:   Animal, Landscape, Presenter, Interview, Voice_over, BTS
animals:   Lion, Leopard, African_Wild_Dog, Cheetah, Elephant, Hyena
behaviour: Hunting, Feeding, Resting, Playing, Mating, Moving
shot_type: Wide, Medium, Close, Extreme_close, Aerial, Drone, Timelapse, Macro, Tracking, POV
```

- These are the **one-key picks**, in file order. Which keys they use is open question 10.
- **The server owns the file.** Clients get a copy when they sync, so every logger sees the same list. serve reloads it **when it changes, with no restart**. (Camera profiles reload on startup or by hand, line 306. This is a difference.)
- **Learned values:** anything typed into Animals, People or Location is saved and offered as a suggestion next time, most used first. A typed value **never** becomes a quick pick by itself.
- **Settings screen:** shows "most used values not in the quick picks" so the admin can decide what to add to the file.
- Removing a value from `logging.conf` does not touch clips that already use it. The value stays on those clips and still shows. It is just no longer offered as a quick pick.

**Schema additions** (same migration as P3)
- `clips.clip_number` (integer, required; unique within the mag) and `clips.location` (text, nullable).
- `clip_content` (`clip_id`, `content`, `position`), `clip_animals` (`clip_id`, `animal`, `position`), `clip_people` (`clip_id`, `person`, `position`), `clip_behaviour` (`clip_id`, `behaviour`). `position` keeps the "first one" order. Same shape as `clip_tags`.
- `clips.shot_type` accepts the new values.
- `logging_values` (`kind` = animal / person / location, `value`, `use_count`, `last_used_at`; primary key `kind`, `value`, compared ignoring case). It is the learned-values table. It is updated on save.
- **Mag card:** the new fields are written into the `# logging` section as today's log data is (new columns: `clip_number`, `content`, `animals`, `people`, `behaviour`, `location`, `display_name`). With P3 that makes `magvault-magcard/2`. A lost database can rebuild all of it from the cards, except `use_count` (it is recounted from the clips).
- **Requests:** `log-clip` carries the new fields (every field, empty ones too, as today). Older serve versions refuse unknown values and actions (the request version line stays `magvault-request/1`, `docs/formats.md`).

```text
 MAGVAULT  ·  Logging  ·  Lions_At_Home                                          server · synced · saved ✓
┌─ 1 Mags ─────────────────────────────────────────────┐╔═ 2 Clips ══════════════════════════╗
│ mag                                      logged      │║ ▶ Animal_Lion_Wide_014             ║
│ ▶ 2025_05_20_Lions_At_Home_FX6_Mag03        4/11     │║   Interview_John_Smith_Medium_003  ║
│   2025_05_19_Lions_At_Home_FX6_Mag02       22/22     │║   Clip_015                         ║
│   2025_05_18_Lions_At_Home_A7SIII_Mag01    11/11     │║   Clip_016                         ║
│                                                      │╚════════════════════════════════════╝
└──────────────────────────────────────────────────────┘
 details  A001_C014.mov · id 20250520_a3f9c2…
 Content [Animal ×] [Presenter ×]   Animals [Lion ×]   People [Jon_Smith ×]
 Behaviour [Hunting ×]   Location Mana_Pools   Shot type Wide
 Animals quick picks: 1 Lion  2 Leopard  3 African_Wild_Dog  4 Cheetah  5 Elephant  6 Hyena
```

### P8. TUI issues observed at `6562fcb` (not part of the design)

Seen on 11 December 2026 while the owner tried the server TUI. Listed as observed.

- **Dashboard arrows.** The `▶` on the Dashboard menu suggests arrow navigation, but `↑` / `↓` do nothing. Only the letter keys open modules (`m`, `g`, `l`, `e`, `z`, …). "Dashboard (landing screen)" (line 796) says "Keyboard first (arrows + Enter or single-letter shortcuts)", and the shared key convention (line 800) says `↑` / `↓` move within a list or menu, so this is a gap against the locked text, not a change to it.
- **Logging clip pane.** It shows `clip <uuid>` instead of a readable name (the camera file name today, the readable clip name under P7).

### P9. Key clashes and notes for the reviewer

Checked against `docs/mockups/library.md`, `docs/mockups/logging.md`, "Shared key convention" (798-855) and `docs/phase2.md` (Project manager keys).

- **Real clash: Library `a`.** The Library already uses `a` for **add to the export list**, and `e` export, `p` pull proxies (client), `r` refresh (`docs/mockups/library.md`, "Keys" and "Implementation notes"). The proposal also wants `a` for **assign / move**. Two ways out, neither chosen: (i) `a` depends on the focused pane (assign in Projects and Mags, add to list in Clips). (ii) give assign another letter (for example `m` for move) and keep `a`. The owner asked for `a` for assign.
- **`+` and `-`:** the shared table has no `+` or `-`. Encoder uses them for job priority, but that is another module. In the Library, `+` is already a **glyph** in the Clips pane (a clip already on the export list), so a `+` key and a `+` marker mean different things on one screen. Easy to change, they were picked as "add" and "remove".
- **`?`:** not used today. `F1` is the help key, and many terminal users expect `?` to be help. `Ctrl+F` is free (in some terminals it opens the terminal's own find).
- **`/`:** free in the Library.
- **`Space`:** free in the Library. Zmag manager and Encoder use it to mark, so marking is consistent. In Logging it is play / pause with the player focused, a different module.
- **`Shift+↑` / `Shift+↓`:** not used anywhere today.
- **`z`:** free in the Library and the Project manager. On the Dashboard it opens the Zmag manager, which is a different screen.
- **Project manager:** existing keys are `n e a m c r d`. `a` there means approve a temp, `m` merge a temp. `z` is new and free.
- **Logging:** existing keys `1`-`5` (rating), `m` slow motion, `t` tags, `c` complete, `v` revert, `]` `[` unlogged, `Ctrl+Z`, `Space`. Quick-pick keys must not collide with these (open question 10).
- **The shared convention says** "Module-specific actions use single letters" (line 814). `+`, `-`, `/`, `?`, `Space` and `Shift+arrows` are not letters, so that sentence would need a small change if they are accepted.
- **Rules from the rulebooks that this proposal obeys or relies on:** one write path through serve (§13), a CLI command for every TUI action (§20), a schema change needs a version bump, a migration and a docs update (§15), and every file format has a version line (§17). Closed phases are stable contracts for the database schema (§8), so P3 and P7 are a deliberate schema change, not a refactor.

### P10. Open questions

1. **Unassigned proxies.** Should Unassigned mags get their 320p proxy straight away so the wrangler can preview while sorting? Suggested: yes (a proxy is made once per mag). If not, the wrangler sorts blind, and lines 605, 931 and 1367 stay as they are.
2. **Are temp projects still needed beside Unassigned?** Temp projects (ingest `n`, `(T)`, producer approval) and Unassigned both mean "not sorted yet". Keep both for now. If Unassigned replaces them, "Offline temp project" and "Temp project names" mostly go away. If both stay, do temp mags still go unencoded while Unassigned mags are encoded (question 1)? That looks inconsistent.
3. **How exports name files.** This proposal keeps original names in bins (line 978) and puts the readable name only in `exportcard.txt`. Should the bin also get renamed copies or a sidecar with readable names for editors? A second project's name matters for a mag in two projects.
4. **Keys `+`, `-` and `?`**, and the **Library `a` clash** (P9): which keys, and is the key pane-dependent. Also the key that switches the Library tab.
5. **MagNN when a mag is copied into a second project.** Proposed: it gets that project's **next** number (the counter in `projects.next_mag_number`), so a mag has a different number in each project. Is a different number per project acceptable, or should the number be the same everywhere (then it is global and no longer "per project")?
6. **Are Behaviour and Location worth keeping?** They are optional and only add typing for the logger. They are useful for search (`hunting`, `Mana_Pools`). Keep, or leave them out of the first version?
7. **Free-text camera.** Line 1261 says there is no free-text camera in the database. The display name wants the typed camera when there is no profile. Either the mag stores a `camera_label` (changes line 1261), or the name uses `Unknown` for every mag without a profile. Which?
8. **What counts as "logged".** Should the logged / unlogged marker and `logged` count (`4/11`) mean "has a readable name" (Content plus Animal or Person) or "any field filled" (as the code does today)?
9. **Who may press `z` in the Project manager.** `zmag-copy` is admin only, and the producer's login has no write path to it. Options: `z` shows only for the admin login; or a producer request for "send project to zmag" that serve checks. The data wrangler's job is admin anyway.
10. **Keys for the one-key quick picks in Logging.** Letters conflict with typing in Animals. The sketch shows digits `1`-`6` that only work while a picker field has focus and its text box is empty. Digits `1`-`5` already set the rating when no field has focus. Acceptable?
11. **Camera short name.** Add an optional `short_name:` to `.cam` (P2). Shipped profiles need one. Is `id:` as the fallback acceptable?
12. **Clients.** Does the client Library get the By mag tab and search? They need new gate answers, and the logged data is not cached on a client today. Proposed: server first, clients later.
13. **Species spelling.** Which list is the source (the SpeciesNet wildlife database on eagle), and are underscores used in the stored value (`African_Wild_Dog`)?
14. **Learned values for People and Location** have no quick picks in `logging.conf`. Should the file get optional `people:` and `locations:` lines, and should the Settings "most used values not in the quick picks" list cover them?


### P11. Editor workflow (added 2026-12-12)

Editors do not get a separate module. They use the Library (and Export bins).

- The Library is the editor's main screen: browse by project or by mag, quick and advanced search, preview 320p proxies, and build an export list.
- Export bins is the read-only view of finished exports.
- On the client Library an editor can search, browse, add to an export list, see export status, and pull finished bins (or request a cold pull).
- Admin functions (Zmag manager, Settings, Key module, Profile Editor, etc.) stay hidden from a normal editor login. This can be a role/filter on the dashboard later; the screens themselves do not change.
- Export bin folders and the mag subfolders inside them use the human-readable mag name. Files inside the bin stay the original camera filenames.

This keeps one set of screens and one data model. An editor is a user of Library + Export bins.


### P12. Workbee (added 2026-12-12)

A workbee is a machine (or the server itself) that runs jobs one at a time. It does not own the database or the mags.

- The server keeps the job queue (`encoder_jobs`, later `ai_jobs`).
- A workbee has a schedule manager. It claims the next job it is allowed to run, executes it, writes the result, and marks the job done. It does not take more than one job at a time.
- It connects over SSH (restricted key). It pulls the source it needs and pushes the result (proxy, transcript, species tags). No shared filesystem is required.
- A workbee can run on the server or on a separate machine. The schedule manager is the same in both cases: one job at a time, no pile-up.
- Encoder jobs first. The same claim-and-run loop can later take SpeciesNet, transcript, or other AI jobs.


### P13. Transcripts (added 2026-12-12)

Transcripts live in the main database. They are not written to the magcard or the mag folder.

- A `transcripts` table holds the result (clip_id, text, language, model, created_at, and any later fields).
- Library queues a transcript job. A workbee claims it, runs the transcription, and writes the row.
- Schema version bumps when the table is added. No change to mags or clips.
- One database keeps joins, backups, and migrations simple. The data volume is not a concern at Magvault scale.


### P14. Database on dedicated ZFS dataset (added 2026-12-12)

The database lives on its own ZFS dataset. Snapshots are the backup and recovery method.

- `path.conf` `db` root points at a dedicated dataset (example: `tank/magvault-db` mounted at `/magvault/db`).
- The only file required is `magvault.sqlite`. The dataset holds nothing else.
- Magvault does not create the dataset. The operator creates it before `magvault init`.
- Snapshots are taken by ZFS (manual or a simple cron/systemd timer). Magvault does not manage the snapshot schedule.
- Restore is a ZFS rollback or clone of a snapshot, then restart. No Magvault-specific restore tool.
- The dataset uses `recordsize=16K` (or 8K) and `compression=lz4`. `sync=always` is optional if the pool is already safe.
- The mag folders remain the source of truth. The database is only the index. A bad database can be rolled back without touching media.


### P15. Dashboard database and mag counts (added 2026-12-12)

The dashboard shows a database block and mag counts.

**Database block**
- Schema version
- File size of `magvault.sqlite`
- Last ZFS snapshot name and time on the database dataset (read from `zfs list -t snapshot`)
- Simple health: ok / locked / missing

**Mag counts**
- Total mags
- Hot mags (online, on disk)
- Cold mags (on zmag only)

Counts come from the database. Snapshot info comes from ZFS. Both are read-only. No write from the dashboard.


### P16. Dashboard ZFS block (added 2026-12-12)

The dashboard shows a ZFS block for the Magvault datasets.

- Lists mounted Magvault datasets (mags, db, proxies, bins, telemetry, etc.)
- Shows used / available space per dataset
- Flags problems: degraded pool, faulted drive, scrub errors, snapshot failure, dataset not mounted
- Data comes from `zfs list` and `zpool status`. Read-only. No write from the dashboard.
- The block is server-only. The client dashboard does not show it.


### P17. ZFS-only server storage (added 2026-12-12, updated)

All Magvault storage on the server lives on ZFS. No other filesystem is used for Magvault data.

**Pools**
- Datasets may live on different pools and may be spread across pools.
- The operator names one or more pools. The first is the primary. Additional pools are spill-over pools.
- Spill-over pools are used only when the primary pool is full or when a specific root is explicitly placed on them.
- Magvault records the pool list in `path.conf` (or a small companion file).

**Setup**
- On first run (or from Settings / a dedicated ZFS screen) the operator names the pools.
- Magvault lists the required datasets (`mags`, `db`, `proxies`, `bins`, `telemetry_disk`, `logs`, etc.).
- Existing datasets on any of the named pools are adopted.
- Missing datasets are created on the primary pool (or on a spill-over pool if the operator chooses).
- Other datasets on the same pools that are not Magvault datasets are ignored.
- The resulting mountpoints are written into `path.conf`.

**ZFS maker screen (optional path)**
- A screen that can create a pool from raw drives, then proceeds to the dataset step above.
- Creating a pool is a destructive action and requires explicit confirmation plus sudo.

**Rules**
- Magvault refuses to start if any configured Magvault root is not a ZFS dataset on one of the named pools.
- Client machines are not required to use ZFS. This rule is server-only.


### P18. All config on ZFS datasets (added 2026-12-12)

All Magvault config lives on ZFS datasets. The only file that does not live on a Magvault dataset is the pointer that tells the program where the config dataset is.

- The pointer file is the existing one (`~/.config/magvault/config-dir` or `/etc/magvault/config-dir`). It contains one absolute path: the mountpoint of the config dataset.
- Everything else (`path.conf`, `magvault.conf`, encoding profiles, camera profiles, keys, etc.) lives on the config dataset.
- The database lives on its own dedicated dataset (P14). It is not the same dataset as the config.
- Both datasets are created or adopted during setup (P17).
- Magvault refuses to start if the path in the pointer does not resolve to a ZFS dataset.


### P19. Portability rationale (added 2026-12-12)

The ZFS-only design exists so the entire library and database can move to a new server, or survive an OS rebuild, by moving the drives.

- All Magvault data (mags, database, config, proxies, bins, logs) lives on ZFS datasets.
- The only file outside those datasets is the pointer that names the config dataset.
- Moving the pool to another machine and updating the pointer is enough to resume. No Magvault-specific export or import is required.
- ZFS checksums and snapshots provide the integrity and recovery guarantees. Magvault does not re-implement them.
- The operator is not offered choices that break this. The program decides the layout. This is intentional.


### P20. Encryption (added 2026-12-12)

ZFS native encryption is allowed if the operator enables it on a dataset. Magvault does not manage keys or require encryption.

- Magvault does not encrypt or decrypt data itself.
- Large-scale encryption is not a goal for the current phases.
- If a dataset is encrypted, Magvault treats it like any other ZFS dataset once it is mounted and unlocked.


### P21. Deploy (SSH push of the whole client) (added 2026-12-12, updated)

Deploy is started from the Client terminal on the server. The operator does not SSH into the client.

**How it works**
- Operator installs Ubuntu Server on the remote machine.
- In the Client terminal the operator selects Deploy client.
- Operator enters the IP address, username and password.
- The server connects and pushes the Magvault binary, required packages, the client key, the config, and the WireGuard client config.
- The server creates the `magvaultclient` user, installs the public key into the forced-command gate, applies the security rules, writes the pointer file, and starts the WireGuard tunnel.
- Nothing is downloaded or executed on the client. The client only receives files and configuration.

**Rules**
- Deploy does not install a desktop environment.
- Deploy does not open any ports beyond SSH.
- Deploy does not create root logins.
- After deploy finishes, the remote machine can run `magvault` as a client and talk to the server over the WireGuard tunnel.


### P22. WireGuard deploy tool (added 2026-12-12, updated)

A two-part tool for deploying a WireGuard gateway and managing clients.

**Part 1 — Deploy gateway**
- Operator installs Ubuntu Server on a VPS.
- In the Client terminal the operator selects Deploy gateway.
- If there is already an active gateway (talking and pinging, not just assigned), the tool asks the operator to change the DNS address first.
- Operator enters the IP address, username and password.
- The tool:
  - Installs WireGuard.
  - Generates the gateway key pair.
  - Writes a minimal hardened config (no password auth, key-only, appropriate firewall rules).
  - Starts the interface, backs up the config to the ZFS dataset, and prints the gateway public key and endpoint.
- A key rotation switch is available in case of a leak. It regenerates the gateway key pair, updates the config, backs it up, and restarts the tunnel.

**Part 2 — Client management**
- From the Magvault server (or a management machine) the operator can:
  - Generate a client key pair.
  - Add the client to the gateway (allowed IP, optional name).
  - Deploy the client (SSH push of the whole client, including WireGuard config).
  - List connected clients and their last handshake.
  - Revoke a client (remove peer, regenerate keys if needed).

**Rules**
- The tool does not open any ports beyond the WireGuard UDP port and SSH.
- Client configs are written once and not stored in cleartext after the operator has copied them.
- Magvault itself does not depend on WireGuard. The tool is optional and separate.
- WireGuard is almost config-free. By default the gateway is reached by domain name, not by IP.
- The operator can still set a server IP and port when WireGuard is not used.
- The gateway WireGuard config is backed up to the ZFS dataset after every change.
- A last-known-good copy is kept.
- An alive check runs after a new config is applied. If the tunnel dies, the gateway auto-reverts to the last-known-good config.
- Moving the VPS is: change the IP on the domain, point the install tool at a fresh Ubuntu install, and give it the logins. The config is restored from the dataset.


### P23. Client config and WireGuard backup (added 2026-12-12)

Clients are not required to use ZFS. Their local config and WireGuard files must still be backed up.

- The remote terminal setup tool (P21) and the WireGuard tool (P22) write the client’s config directory and WireGuard files to a known location.
- Client pairing is SSH only. There is no USB key copy.
- The setup tool (P21) installs the client’s SSH public key into the server’s forced-command gate over the existing SSH session.
- WireGuard configs (if used) are written on the client and are not copied by USB.
- Restoring a client is: install Ubuntu, run the setup tool over SSH, and the keys are re-established. No offline key transfer is required.
- The server does not store client private keys.


### P24. Client terminal (added 2026-12-12, updated)

A TUI module that lists and manages clients. A client is a key pair plus a WireGuard slot. It is not a physical machine.

**What it shows**
- Each active client: label, connected or not, and its ping.
- Connection status is polled slowly. There is no continuous flood of checks.
- Optional detail: last handshake, allowed IP, fingerprint.
- When WireGuard is not used, the operator can set the server IP and port for that client.
- WireGuard clients default to a domain name for the access point.

**Submenu**
- Clients (list, add, revoke, re-pair, deploy client).
- Gateway (deploy gateway, key rotation, status).

**Actions**
- Add a new client (generates the key pair and the WireGuard slot).
- Revoke a client (removes the peer and the key).
- Re-pair a client over SSH (re-runs the key install). No USB export.
- Deploy client (shown next to each client name).
  - Operator enters IP address, username and password.
  - Allowed only on a supported Ubuntu Server version or a supported LTS desktop.
  - Deploy is an SSH push of the whole client, including the WireGuard client config. Nothing is downloaded or executed on the client.
  - On a server: the deployed machine boots straight into the Magvault UI.
  - On a desktop: the deployed machine opens a terminal running Magvault.

**Rules**
- The module is server-only.
- It uses the same key conventions as the other modules (`Esc` back to dashboard, etc.).
- Adding or revoking a client is logged.
- Ping and status checks are slow and low-frequency.
