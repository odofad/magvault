# Magvault Planning Document

The design, the decisions and the roadmap. Builds on the README and NOTES.md; `docs/architecture.md` says how the code is laid out. Where the work stands is in `STATUS.md`, on one page. This file is the record of what was decided, when and why. "Decisions at a glance" below lists every decision.

## Decisions at a glance

Every decision (D1–D73, in "Decisions 2026-12-12" below) and where it stands on 28 December 2026. **Built** means in the code; a phase means decided and waiting for it; **moved out** means a sister project's (`docs/project-scope-features.md` in `odofad/MagStudio`).

| D | What | Stands |
|---|---|---|
| D1 | Names on screen | Phase 7, closed 22 December |
| D2 | Mag display names | Phase 7, closed 22 December |
| D3 | Projects are folders of mags (many-to-many) | Phase 7, closed 22 December |
| D4 | Unassigned and temp projects | Phase 7, closed 22 December |
| D5 | 320p for every committed mag | Phase 7, closed 22 December |
| D6 | Project manager (server): right pane | Phase 7, closed 22 December; its `z` went with D63 |
| D7 | Library sorting and finding | mostly replaced by D35; `m` `c` `x` stay (Phase 8a); marking built 25 December |
| D8 | Shared keys | built 26 December, but for the digits (dropped the same day) |
| D9 | Logging | fields and names replaced by D39; numbers, Complete, pickers built (Phase 8) |
| D10 | Logging setup (admin) | dropped as a screen of its own (D64); the lists are kept in Settings and the Project manager |
| D10a | Command line names | built (Phase 5) |
| D11 | Export bins folder names | replaced by D35 |
| D12 | Editors | moved out (the Library sister project) |
| D13 | Workbees | moved out |
| D14 | Transcripts | moved out |
| D15 | The database dataset | Phase 9 |
| D16 | Dashboard blocks (server) | Phase 9 |
| D17 | ZFS on the server | Phase 9 (the main-pool rule follows MagStudio's layout) |
| D18 | Config and system files | built (Phase 9), the copy as a record (D69) |
| D19 | Moving the pool to a new server | built (Phase 9, D69) |
| D20 | Encryption | the operator's (ZFS native or LUKS); nothing to build |
| D21 | Packaging | Phase 9 |
| D22 | Clients and Connections | moved out |
| D23 | Everything is a file | a principle |
| D24 | Hard rules, on purpose | a principle |
| D25 | Fixed with this work | built (dashboard arrows 18 December, the clip name with Phase 8) |
| D26 | Phases | the phase table |
| D27 | Locked text to edit when a phase is built | the process |
| D28 | Still open | nothing; the species list is D61 |
| D29 | Event files | built (alongside Phase 5) |
| D30 | Pictures | Phase 8b, settled by D40 |
| D31 | Imports | built (26 December 2026) |
| D32 | One system user per key | Phase 10 |
| D33 | Zmags of 2–12 drives | built (Phase 4) |
| D34 | The health file | built 18 December |
| D35 | The basic Library | built (Phase 8a) |
| D36 | Read access for other programs | built (Phase 8a) |
| D37 | Location, camera (and kind) in the mag folder name | Phase 7, closed 22 December |
| D38 | Samba: only the export drop folder | built (Phase 8a); tested on hardware 25 December |
| D39 | Logging: the absolutes | built (Phase 8); its last step waits for a hardware test |
| D40 | Photos | built (Phase 8b) |
| D41 | The client dumps and logs | built (Phase 8); the real MagPlay not tried yet |
| D42 | Inboxes in the event folder, request v2, lists for clients | built (Phase 8a; the lists for clients with Phase 8) |
| D43 | Test stages | in effect |
| D44 | The About page and the rhino | built 19 December |
| D45 | Answers: refused or failed; a busy database waits | built 19 December |
| D46 | The catalogue copy is a full copy; no change counter | decided 20 December; the counter retired |
| D47 | A widened compliance measure is recounted, then ratcheted | in effect |
| D48 | Schema 6: projects.merged_into; the unused seq columns dropped | built 20 December |
| D49 | Project names match without letter case, everywhere | built 20 December |
| D50 | magvault.conf is checked whole when it is loaded | built 20 December |
| D51 | Profile changes are requests serve applies | built 20 December |
| D52 | The root helper refuses the other side's verbs (role file) | decided 20 December; Phase 9 |
| D53 | One command and key requeue every 320p job | decided 20 December; built now, with D58 |
| D54 | Every audio channel becomes its own mono AAC stream | decided 20 December; built now, with D58 |
| D55 | The encoder is split out later, after Phase 8 | decided 20 December; after alpha (D62) |
| D56 | Logging and MagPlay: no close event; a decode failure is reported | built (Phase 8); the real MagPlay not tried yet |
| D57 | Half interlaced frame rates are read again at serve's start | decided and built 21 December |
| D58 | Proxies follow MagPlay's proxy sheet; a gap is filled by repeating a frame | decided and built 24 December; tested on the test server's card (`aca7d76`, the gap fix at `d90502e`) |
| D59 | `main` is for the public; work, tests and design documents are on `dev` | in effect |
| D60 | The Logging screen, settled on its mockup | built (Phase 8); its last step waits for a hardware test |
| D61 | The species catalogue: the Painted Dog species list | built 25 December |
| D62 | The road to alpha | in effect |
| D63 | Fewer choices: what the design review settled | decided 26 December; Logging's and Ingest's parts built |
| D64 | The user workflows: what the owner settled | decided 26 December; "Ready for the field" built the same day; the rest with 8b, Phase 9 and Phase 10 |
| D65 | The look of the screens | decided 26 December, reviewed 27 December; built |
| D66 | A cold mag back with one key, and the damaged mag screen | decided 27 December, in alpha; drawn and reviewed on Forgejo issue 53 |
| D67 | The one window on a desktop: it fills the screen, and closing it ends everything safely | decided 27 December. Built (Phase 9, D71) |
| D68 | A new server is set up on a screen, by the package; how it is built | 27 December. Built (Phase 9); the client's packages: D71 |
| D69 | A pool moved to another server: its record, and whose files they become | 27 December. Built (Phase 9) |
| D70 | What the server asked of the admin, and does by itself now | 27 December. Built (Phase 9) |
| D71 | A client's one window and its two packages | 27 December. Built (Phase 9) |
| D72 | One account per person: how D32 and D64 are built, and in what order | 28 December. Being built (Phase 10) |
| D73 | What the client decides about itself: "This computer" shows facts and one pick | 28 December. Built |
| D80 | Proxies are 8-bit 4:2:0, H.264 or H.265, and nothing else | decided and built 29 December |
| D81 | The update of an older server leaves it whole | 29 December. Built |
| D82 | HQ proxies are H.264 too; a file for people may be of any format | decided and built 29 December |
| D83 | A record names the person, then the computer | 29 December. Built |
| D84 | A player that ends by itself is started again once | 29 December. Built |
| D85 | Setup looks at everything that can stop it before it asks for the words | 30 December. Built |
| D86 | A field set is read and sent from every login, and added to only from its own | 30 December. Built |
| D87 | The virtual machine host is production; the old one is set up with the owner, then takes planned tests until the staff sessions end | 2 January 2027 |

## Goal

Archive system for camera media mags. Not an editor and not a media library. It keeps raw mags safe, verified and findable, logs the absolutes about them (D39), and hands out whole mags as ingested (D35). Finding and watching footage, clip lists and editors belong to the Library sister project, which reads what Magvault publishes (D36).

Terminal-first, file-based, Ubuntu 26.04+ reference, open source. A mouse-first desktop client, if any, is a sister project. Designed so the archive remains understandable and fixable by hand if the database disappears. Fully portable: point a new install at the config directory and it continues.

## Directory layout (locked)

All roots are configurable. The program is pointed at a config directory (via argument, environment variable, or setup). Every other path is read from the files inside it. Defaults below can be overridden so the entire set lives on durable ZFS datasets.

```text
config/                            # location supplied at startup
  path.conf                        # all roots only: mags, incoming, proxies, bins, db, logs, cameras, encoders,
                                   # custom_encode; optional events (D29), imports (D31)
  magvault.conf                    # non-path settings
  encoding.conf                    # ffmpeg presets and proxy rules (or replaced by encoder profile files)
  ...                              # additional files as needed

db/
  magvault.sqlite                  # single database file

mags/                              # flat, no subfolders
  <YYYYMMDD>_<mag-uuid>/           # shoot day (operator-confirmed) + UUID; from Phase 7
                                   # <YYYYMMDD>_<Location>_<Camera>_<Kind>_<mag-uuid> (D37, D40)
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
  hq/                              # optional full-res, lower bitrate (H.264)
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

events/                            # optional (D29): event files for outside scripts, 2750, kept 30 days
  <YYYYMMDDTHHMMSSZ>-<seq>-<event>.txt

imports/                           # optional (D31, with Phase 8): import files from outside tools, 3770
  <source>--<mag folder>.txt       # deleted when applied in Logging, or after 30 days
```

No project folders on disk. All project relationships live in the database.

## Mag rules (locked)

- One physical card = one mag, unless explicitly split later.
- One camera only. No mixing sources, cameras, or formats inside a mag. A card whose live media names more than one camera is never ingested silently: ingest warns and asks; `--yes` refuses unless `--mixed-ok` is given, and the mag card then records every model (`mixed_cameras`).
- A card with no clips (licence files, a card the camera only formatted) is never ingested silently either (owner, 21 December 2026, after the FX6 PMHOME image in the retest at ec03615): the summary says only its files would be kept, ingest asks, and `--yes` refuses unless `--allow-empty` is given. The client TUI asks the same before a pull. Photo-only cards count as media from Phase 8b (D30).
- Folder name: `<YYYYMMDD>_<mag-uuid>`. Date is the **shoot day** (guessed from camera date-modified or earliest media date, confirmed by operator). Never renamed after creation. From Phase 7 the name also carries the shoot location, the camera and the kind: `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<mag-uuid>` (D37, D40).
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

## Hashing, staging and copies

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
- It holds card uploads only (D42): requests and answers are in the event folder. An install without `event_folder:` keeps them here, in hidden folders, as before.

### Copy method

All file copies in Magvault use `rsync` (whole directory or file as appropriate). This includes:
- Ingest (card → staging → server)
- Zmag manager (mag ↔ zmag)
- Cold pull (zmag → server)
- Any future export or restore path

Progress is reported from rsync. Verified copies still run the ASC MHL / hash check after rsync finishes.

## SQLite schema

Single file `db/magvault.sqlite`. Files on disk remain the source of truth for manifests; the database is the index. The tables owned by each store module are in `src/db/schema.rs`; this is the shape as built (**schema 9**, 20 December 2026). A schema change means a version bump, a migration and an update here (rulebook §15). Phase 7 changes `projects` and `mags` (D3: `mag_projects`, display names); D30 adds `clips.kind`.

Projects, mags and clips are identified by UUID. Names are labels. The database can be rebuilt from the files on disk if it is lost (D23 says what is lost with it).

**Projects**
- `projects`: id, name, season_or_year, notes, status (open / closed), kind (temp / real, schema 3), requirements (`fps=25 res=HD gop=intra`; FPS from the card with video, empty for photos only, D79), approved_at / approved_by, merged_into (schema 6: the real project a merged temp went into), next_mag_number (schema 7: the next mag's number, never lowered), created_at, updated_at, seq (the project's place in the order). `kind` is temp, real or unassigned (schema 7: the one fixed Unassigned project, D4). Closed projects are hidden from ingest and only shown in the Library.
- `project_log`: the project's log (requirement warnings, merges): project_id, mag_id, at, level (INFO / WARN / ERROR), message.
- `mag_projects` (schema 7, D3): mag_id, project_id (key together), mag_number (unique per project), added_at, added_by, removed_at (null while linked), removed_by. A link is never deleted. A mag's first project is the one it joined earliest (D1).

**Mags and clips**
- `mags`: id, folder (`YYYYMMDD_<uuid>`, unique), shoot_date, camera_profile_id, file_format, gamma, gamut, status (ingesting / online / cold / pulling / failed), logging_complete, logging_edited (schema 16: its logging changed after it was marked complete), size_bytes, file_count, source_label, ingested_by, ingested_at, notes, updated_at, mixed_cameras (schema 9: a card of several cameras, `Mixed` in its name, D2), taken_in_by and taken_in_on (schema 20: the person and the computer it came from, as the server knows them, D83).
- `clips`: one media file each: id, mag_id, relative_path (unique in the mag), original_filename, size, checksum (SHA-256), duration_ms, fps, width, height (`fps` as ffprobe gives it, `25/1i` for interlaced video), audio_streams, audio_channels, proxy_status and hq_status (none / pending / ready / failed), created_at, updated_at; since schema 15 (D39) clip_number (fixed, unique in the mag), recorded_fps (from the camera's sidecar; null when it is not known) and the logging fields: clip_type, shot_size, location (empty: the mag's), description, rating 1–5, slow_motion_set (auto / yes / no) and slow_motion (what it comes to).
- `files`: every file of the mag as on the card (the manifest): mag_id, relative_path, size, mtime, sha256, role (media / sidecar / other), clip_id.
- `clip_movements`, `clip_people`, `clip_animals` (schema 15, D39): clip_id, position, and a movement, a person's id or an animal's id. They replaced `tags`, `clip_tags`, `people` and the old `clip_people`.
- `notes` (schema 15, D39): id, mag_id, clip_id (null: on the mag), at, by, text. Only ever added.
- `clip_field_times`: when and by whom each logging field was last changed.

**Zmags and copies**
- `zmags`: id (`zmag-NN`), role (primary / backup), pool_guid, station (`local`, or a remote station's name), capacity_bytes, created_at, last_seen_at, notes.
- `placements`: one per mag and zmag: copy_number, status (copying / complete / failed / suspect), copied_at, verified_at (the last time every hash was right), error, notes; since schema 14 check_asked (the admin asked for a check that is still to come).
- `copy_jobs`: the zmag worker's queue (kind, mag, zmag, status, bytes, attempts, requested_by, times, error).
- `failing_drives` (schema 4): serial, said, seen_at, seen_by. A drive the helper refused because SMART calls it failing, remembered through a `drive-failing` request; shown red and never marked or chosen.

**Exports**
- `exports`: id, name (the bins folder, unique), project_id, created_by, created_at, updated_at, notes, removed_at (schema 13, D38: its folder was deleted from the bins). The folder and its `exportcard.txt` are the record.
- `export_mags` (schema 11, D35; replaced `export_clips`): export_id, mag_id, state (queued / pulling / checking / copying / done / failed; `checking` since schema 12, 22 December 2026), error, added_at, done_at; since schema 13 (D38) changed (how the copy in the bins differs), hash_error (what the last full check found), check_asked.
- `cold_pull_requests`: mag_id, zmag_id, export_id, requested_by, status (pending / dock_needed / pulling / complete / failed / cancelled), error, times, notes.

**Encoder**
- `encoder_jobs`: id, type (320p / hq / custom), mag_id, profile_id (the profile it last ran with), priority, status (queued / running / done / failed / cancelled), cancel_requested, clips_total, clips_done, progress, output_root, attempts, requested_by, created_at, started_at, finished_at, error.
- `encoder_job_clips`: job_id, clip_id, status, error.

**Events** (schema 5, D29)
- `event_outbox`: seq (only grows; never given out twice), at, event, body (the event file's fields). Recorded in the step's own transaction; serve writes each row out as a file in `events/` and deletes it.

**Other**
- `meta`: schema_version. (A database from before 20 December 2026 also holds `catalog_seq`, unread since D46.)

## Soft lock (used on a production)

Not built. Moved out of Phase 8 to after alpha (owner, 26 December 2026). A mark runs out after 30 days (D60, "Settled while building step 4").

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
- Stored as `projects.requirements` (`fps=25 res=HD gop=intra`). Set when the project is created in the Project manager. Ingest `n` creates a temp project only (its frame rate from the card, D79). An existing real project keeps its values; ingest cannot change them.
- The card is compared with one value per card (the clips' frame rate, resolution class 4K / HD / SD, intra or long-GOP from the codec). 23.976 counts as 24, 29.97 as 30, 59.94 as 60. A mixed card fails when any clip differs. A value the card does not report is not a mismatch ("not checked").
- The project log is the `project_log` table; `magvault project-log <project>` shows it. The mag card gets `requirements_warning: …`. The server re-checks every client upload against its own requirements and logs the mismatch.

## Project open / closed rule

- **Open** projects can receive new mags and are shown in the ingest project list.
- **Closed** projects are finished (typically moved toward cold storage). They are hidden from ingest and only appear in the library.
- Closing or re-opening a project is a deliberate action. It only changes the flag; files on disk never move.
- Default view everywhere except the library shows only open projects.


## Profile updates

Not built; it comes in Phase 9 with the PPA (placed 16 December 2026).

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
short_name: A7SIII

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
- `short_name` (D3, Phase 7): the camera in a mag's display name and folder name (D37). Letters, digits and `-`, at most 12 (was 16; owner, 21 December 2026, so it fits the folder name whole). Without it the `id` is used. Every shipped profile has one (built 20 December 2026). The other generic profiles D3 names (`generic-handycam`, …) are added once real cards of those cameras have shown their layouts.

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
audio_bitrate: 48k  # per channel
# every channel kept, one mono stream per channel — not stored, not editable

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
audio_bitrate: 48k
container: mp4
notes: Library proxy on the GPU. Same proxy rules as default-320p.
```

**HQ example**
```text
name: default-hq
id: default-hq
type: hq
codec: libx264
height: source
rate_control: bitrate
bitrate: 40M
preset: medium
audio_codec: aac
audio_bitrate: 192k # per channel
container: mp4
```

**Rules enforced at encode time (not editable)**
- A proxy is H.264, 8-bit 4:2:0, with AAC sound in MP4 (D82). A file for people (`type: custom`) may be of any format.
- Aspect ratio preserved.
- Frame rate = source exactly, constant; a keyframe every second.
- Every audio channel kept, each as a mono stream of its own (no downmix).

**Required minimum**
- `name`, `id`, `type`
- `codec` (a proxy: `libx264` or `h264_vaapi`; D82), `height`
- `rate_control` (`crf`, `bitrate` or `qp`) + its matching value; a file for people may leave it out. `crf` and `preset` are for libx264 only; a VAAPI profile that sets them is refused when profiles load.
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
- Events (the events folder, a write problem; D29)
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
- Edit the nine `path.conf` roots (mags, proxies, bins, db, logs, cameras, encoders, custom_encode, event_folder). `event_folder` is not set on an install from before D42; once set it stays set.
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

Files on disk remain the source of truth. The module reloads the relevant folders and the server serves the updated lists. Normal operators never see the Profile Editor. A save or delete is a request serve applies (D51).

Built in Phase 5 (16 December 2026), with `magvault profiles`:
- A save is checked by the same parse every reader uses (so a saved file is a file serve and ingest load), and is blocked while a check fails. Camera: every `default_*` must be in its list.
- A save changes only the lines of the changed keys; comments, unknown keys and their order stay.
- The id is the file name, fixed once made: duplicate (`c`) to give a profile another id.
- Encoder: frame rate, aspect and audio channels show as "source (locked)" and are never written. A warning names the queued or running jobs, and the 320p profile of magvault.conf, that use the profile.
- Saves and deletes are logged under `profiles`.

## User model (no Magvault accounts)

**From Phase 10 this section is replaced by D32** (one system user per key, flags as Unix groups, no shared `magvaultclient` account on the server). Until then it describes what is built.

Magvault has no internal user database. Access is the system user plus SSH keys.

- **Server user** (`magvault`): admin. Can open the Profile Editor and any other admin-only module. Runs the server process.
- **Client user** (`magvaultclient`): shared username for all clients. Each client is identified by its own unique SSH key. Can use Ingest, Logging, Dashboard, Encoder, etc. Cannot open admin-only modules. A producer key may edit the Job card on an open project. It cannot create real projects from the client.

- **Outside scripts** (D29, D31): an account of the admin's choosing, in group `magvault-scripts`. It reads the events folder and writes the imports folder, nothing else. It is never in the client spool group (`magvault-spool`, which may write mag files), and never runs inside Magvault.

**Producer key** (optional) — Phase 2.
- Most clients use a normal key. They cannot create projects.
- A key is a producer key when its label is listed in `producer_keys:` in magvault.conf (the Key module has no toggle for it; from Phase 10 it is the `magvault-producers` group, set in the Key module, D32). That flag only affects the client Job card.
- Server Project manager access is a separate login: user `magvault-producer`. The database is group-readable for it, not writable. The database stays in rollback-journal mode; `magvault-producer` opens it read-only. Every producer write goes through a producer spool that `serve` checks and applies: create, merge, rename, approve, edit requirements, close and reopen. Admin writes go through `serve` too, so there is one write path. The admin's requests go to their own spool (`inbox/admin/` in the event folder, 0700; D42); admin-only actions are taken from there only, never from the shared producer spool, whoever owns a file in it, and a request that is not a plain file with one link is refused (security review 2026-12-12, S2). `magvault ui` as that account shows only the Project manager and a read-only dashboard. It is not the admin `magvault` user and not a gate key.
- This is not sudo. It does not grant ZFS, Prepare, or any root helper rights.
- On the client it only edits the Job card on an open project. It cannot create a real project. Real project work is done by SSH to the server, not through the gate.
- The Job card stays read-only for normal keys.
- The gate checks the key label. Job card edits are logged with that label. Creating a real project is logged with the server account that ran the Project manager.
- `ingest --project <name>` resolves in order: open real project, then a known temp project (client-created or listed by the server), then a new temp. Names match in any letter case (D49). A new temp needs `--require-fps`. It never creates a real project. `n` refuses a name that already exists (real or temp). Two offline clients can both create a temp with the same name; the producer merges them. The server project list to clients includes open temps, marked as temp.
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

> **From Phase 7 (`magvault-magcard/2`, D3):** the `project_uuid:` and `project_name:` lines are a `# projects` section after the header, one line per project the mag is in: `project_uuid | project_name | mag_number | display_name`.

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
   - Assigns to an existing open real project, or creates a temp project (frame rate from the card, D79). Never creates a real project. From Phase 7: **Unassigned** is listed first, for mags sorted later in the Library (D4).
   - Adds any mag-level notes.
5. System performs verified copy into `mags/<shootday>_<new-mag-uuid>/`:
   - Exact card contents, original filenames and sidecars preserved.
   - SHA-256 hashed on the way in; destination verified.
   - Only proceeds to commit if verification passes.
6. Write complete-manifest magcard.txt and ASC MHL inventory into the dump folder.
7. Insert records in SQLite, with the `mag-committed` event for outside scripts in the same transaction (D29).
8. If the mag is assigned to a real project, queue a 320p job. Temp mags are not encoded. From Phase 7: every committed mag gets its 320p job, whatever its project (D5).
9. Mag is now online and linked. Server encodes when it has capacity; a finished job writes `proxies-done` (D29).

Per-file shot logging is not part of ingest.



## Time display

- Always 24-hour clock, in local time: `17:22`.
- One date form on every screen: `27 Nov 2026` (D65; the settings `date_format` and `time_format` are gone). A date a person types may also be `27/11/2026` or `2026-11-27`. Stored values (magcard, database, logs) and file names stay ISO / UTC.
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
- There is no switch for it (D63, 26 December 2026; before, `staging_autoclean: no` turned it off). A client file that still says `no` gets one warning at start.
- If staging is the only copy, it is never auto-cleaned.
- The server confirming a mag is one backup. Staging + server alone keeps the staged copy; staging + server + field set removes it. `magvault staging` lists every staged mag with its state; `magvault staging clean <mag>` removes one server-confirmed mag by hand (asks first when the server is its only backup). A pending mag is never removed.

## Card dump status

On the card detect screen, each card shows whether it has already been dumped:

- Red: not dumped here. No Magvault copy from this card.
- Yellow: dumped here, but keep the card; or the files match a mag from another volume.
- Green: **the card may be formatted.** Magvault dumped it, and the mag is on both drives of a field set or on the server (owner, 26 December 2026; before, green meant on the server only, and the SOP allowed yellow).

The line says it in words, "safe to format" or "keep the card", so nobody has to know what a colour means.

Status comes from hashes / mag identity, not from the volume label. Phase 1: the client records each mag it ingests with a fingerprint of its card (relative path, size and mtime of every file) in `<config>/dumps.txt`; a detected card with the same fingerprint is dumped. Staging is a convenience buffer, not archive management: a mag in staging alone never makes a card safe to format. A card counts as dumped only when its volume identity matches too (this client ingested this card); files that match a mag ingested from another volume are yellow with a note, never green. Ingesting a dumped card again warns "already dumped"; `--yes` refuses unless `--force`, and the re-ingest is logged.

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
- One line for each clip that has anything logged: its path, its readable name, type, size, movements, people and animals (names, with the ids in brackets), location, rating, slow motion (as it comes to) and description.
- A `# notes` section holds the notes of the mag and its clips: when, by whom, the clip's path (empty: the mag) and the text.
- Built so on 25 December 2026 (`magvault-magcard/3`, D39, D60); a `/2` or `/1` card is still read, and `reconcile` writes it again as `/3`.

### Prepare

Prepare formats the selected USB drive.

- Filesystem: ext4 (default).
- Clear warning that all data on the drive will be destroyed.
- Sudo password required.
- After format, Magvault writes its manifest and the drive is ready for ingest staging.
- Mac compatibility is not a goal for field USBs. A Mac that needs the data uses a network pull or a separate export.

## Logging module

Separate from ingest. Per-clip (or per-asset) logging. Original filenames and sidecars stay untouched. Log data lives in the database (and can optionally be written into a sidecar or the mag card).

- Available on both **client** and **server**.
- Client logging works against local staging, USB backups, or recently synced mags. Changes sync to the server database when connected. Offline logging is supported on local media.
- Server logging has full access to all online mags.
- Playback uses proxies (see Media playback). Camera raws are not opened for casual viewing.

### Logging fields (locked)

Built on the server on 25 December 2026 (D39, D60). D39's table is the list of fields: Type, Shot (a size and any movements), People, Animals, Location, Description, Rating, Slow motion and Notes. Everything but the free texts is picked from a list, and a clip keeps the lists' ids.

### Logging screen behaviour

Settled in D60; `docs/mockups/logging.md` draws it.

- **Layout**: the mag list on the left, above the clips. The mag's facts, the clip and the player's state are beside them.
- **Save**: a value is saved the moment it is set, a text when its field is left. The mag card is written on leaving the clip, the mag or the screen. The save state is always on the screen.
- **Mark complete**: `c`, only when every clip is logged. The screen offers it with the last clip. `v` opens the mag again.
- **Undo**: `Ctrl+Z` takes back the last change in the mag, on every clip it was made on, then the one before. There is no way back to an older mag card.
- **No clip-list filter.** The logged markers and `n`, the next unlogged clip, are enough.

## Dashboard (landing screen)

The dashboard is the first screen after launch. It shows status and is the way to enter other modules.

**Server (or standalone) dashboard**
- Full status read live: encoder queue depth + active job progress from the database, ZFS health for both working datasets and zmags, simple counts (open projects, online mags, pending requests), recent events.
- ZFS section shows:
  - Working mounts (the datasets that hold mags, proxies, bins, db, etc. from path.conf): pool/dataset name, mountpoint, state (ONLINE / DEGRADED / FAULTED / UNAVAIL), used/available.
  - Mounted zmags: same health view as before (overall state + any non-ONLINE drives).
- Module menu (left-hand list): Ingest, Logging, Library, Export bins, Zmag manager, Profile Editor (admin), Logs, Settings.
- From Phase 8 the menu moves with `↑↓` and opens with `Enter` (D8, D25). From Phase 9 it shows the database, mag count and ZFS blocks (D16).
- Reads the database (read-only), serve's heartbeat and light local checks (`zfs list`, `zpool status`). There is no telemetry file (dropped 18 December 2026, see "Telemetry").

**Client dashboard**
- Thin status: server connection state (online/offline/syncing), simple queue depth number when connected, local USB/staging status.
- Module menu: Ingest, Logging (local-capable), and a status summary from the gate (from D35 the client has no Library; it was: local proxies + export requests) (queue depth, free space, serve heartbeat). The client key cannot open a server screen.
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
| `PgUp` / `PgDn`, `Home` / `End` | Ten rows up or down in a list; its first or last row (Phase 8) |
| `F1`, `?` | Help for the current screen (`?` where no text is typed) |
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
| `n` | New temp project (name; frame rate from the card, D79) |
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

### Becoming cold

A mag becomes cold only by an explicit operator action (evict / mark cold).

- Allowed only if the mag has at least two complete placements on different zmags.
- Once cold, the working copy may be removed from the server.
- The placements remain in the database so the mag can be pulled back later.
- Decided 2026-12-10: any two different zmags count, whatever their roles; the copies are not checked again (each was verified when it was made, and one may be offsite). Evicting keeps the folder: the mag is **warm & cold** and sits in the Zmag manager's recycle bin until it is cleared there (typed `yes`; serve checks the database again: cold, two complete copies, no copy or pull under way). A warm & cold mag goes back online at once (`u`), and a cold-pull request for it completes without a copy.
- Clearing (fixed 2026-12-10 after the 664d23e test): the camera folders inside a mag belong to the client account, so serve cannot delete them. serve renames the folder in one step to `<mags>/.clearing-<folder>` (nothing is ever half-deleted; Magvault sees the mag cleared), and the root helper (`zmag-clear`, sudo password) deletes only such folders, and only in the caller's own mags folder (a real folder the calling account owns; security review 2026-12-12, S7).
- Copies that are not there do not count: a pool created again under a known name, a copy whose folder is missing from its mounted zmag, and every copy on a zmag the admin forgets (gone for good: `x` on a zmag not plugged in, its name typed) are marked suspect. Only complete copies count toward the two. Magvault cannot tell a destroyed zmag from one on a shelf, so a zmag destroyed outside Magvault (or whose drives are wiped or lost) must be forgotten; until then its copies still count. A mag pulled back from a zmag gets the client spool's group (`.incoming/.clients`, `magvault-spool`) and group-writable modes, like a committed mag.
- A damaged copy does not count either (25 December 2026, found by the full test on the test server): when a cold pull does not match the stored hashes, the zmag's own files are read again, and if they are wrong that copy is marked `suspect`. The request then goes on with another zmag that holds the mag. Copying the mag to that zmag again puts it right: rsync alone would leave a file with the same size and date as it is, so it is copied whole again, but only when the server's own files are right.
- **Checked again when the admin asks** (owner, 25 December 2026; `zmag::check`, schema 14): `v` in the Zmag manager checks one copy, `V` every copy on the zmag, `magvault zmags check <zmag> [<mag>…]` the same. serve reads every file on the zmag and compares it with the hash stored at ingest: one mag at a time, after the copies and pulls, so those never wait for more than one mag. The checks asked for survive a restart of serve, and wait for a zmag that is not plugged in. `V` again (or `--stop`) drops those still to come. A wrong or unreadable copy is marked `suspect`; copying the mag there again puts it right. A zmag is not ejected while checks of it wait. It never starts by itself.

### Zmag manager (keys; the module is "Zmag manager" below)
| Key | Action |
|-----|--------|
| `c` | Copy whole mag to selected zmag |
| `e` | Evict the selected mag to cold (needs copies on two different zmags) |
| `b` | Recycle bin: warm & cold mags (`u` back online, `x` clear after a typed `yes`) |
| `i` | Import the zmags on attached drives (sudo) |
| `x` | Eject the selected zmag (`zpool export`, sudo); on a zmag not plugged in: forget it (its name typed) |
| `n` | New zmag from 2 to 12 raw drives (D33; `l` chooses the layout) |
| `f` | Cycle project filter |
| `←` / `→` | Switch zmag |
| `s` | Snapshots screen: `h` hold / release, `x` destroy (asks, sudo) |
| `p` | Pool / drive health screen (local only): `b` scrub, `n` new drive in the selected one's place, `t` SMART self-test, `m` refresh SMART |
| `Esc` | From secondary screens → main two-pane; from main → dashboard |

The dashboard is the landing screen. Every other module returns to it with `Esc`.

## Media playback

> **Moved out of Magvault on 18 December 2026 (D35)** to the Library sister project (`docs/project-scope-features.md` in `odofad/MagStudio`). The Library plays nothing; Magvault keeps making the 320p proxies for outside programs. The Logging screen gets a player: MagPlay, its own project (D39).

Was: not built; it was to come in Phase 8.

- **Player**: mpv (orchestrated by Magvault via IPC). Handles 320p and HQ proxies, exact frame rate, original audio channels.
- **Audio**: system audio server. PipeWire on a normal Ubuntu 26.04 desktop; ALSA fallback for barebone/minimal systems. Magvault does not implement its own audio path.
- **Video**: kitty graphics protocol or sixel when the terminal supports it. Over pure SSH without graphics support, audio + status line only.
- **Proxy preference**: logging prefers server-generated 320p proxies. Client can pull them when ready. Explicit fallback to quick temporary local proxies for a single mag when offline or server proxies are not yet available.
- Camera raws are never used for casual playback.

**Desktop client:** moved out to a sister project on 18 December 2026 (`docs/project-scope-features.md` in `odofad/MagStudio`). It drives Magvault through the command line and the gate; the terminal version stays complete on its own.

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
- `proxies/hq/` — optional full-resolution lower-bitrate H.264 (D82; 30-60 Mbps). Same naming. Generated only when requested.
- A 320p job is created only when a mag is assigned to a real project (ingest into a real project, or Project manager assignment). Temp mags are not encoded. Jobs already queued in Phase 0/1 for real projects stay queued. From Phase 7 this changes: every committed mag gets its 320p job when serve commits it, real, temp or Unassigned (D5).
- Per-asset (or whole-mag) toggle in the encoding stage decides what also goes to `hq/`. Noted for later.
- NLE-specific proxies (Resolve etc.) are created with bin exports and live with the bins, not here.

### Proxy encoding rules (locked, all proxy types)

- Resolution may change, but aspect ratio must be preserved.
- Frame rate must match the source exactly. No conversion, no pulldown, no approximation. The proxy's rate is constant: where the source has a gap, the frame before it is repeated, so picture and sound stay in step (D58).
- Interlaced sources (ffprobe `field_order`) are deinterlaced one frame per frame, so 1080i25 becomes a 25p proxy with the same frame count (`deinterlace_vaapi=mode=bob` on the card, which holds no reference frames back, `bwdif=mode=send_frame` on the CPU paths). Their frame rate is stored and shown as `25i` and meets a 25 fps requirement (the test server retest 5a74744).
- Audio channels must never be downmixed. Every channel of the source is kept, in its order, as a mono stream of its own (D54). Codec or container may change; channels may not be collapsed.
- A keyframe every second and closed groups, square pixels in the shape the source is shown in, colour tags with the range always limited, and the source's timecode (D58).

## Library module

> **Replaced by D35 (18 December 2026):** the Library is a basic file manager: whole-mag exports by the admin into a named folder, a basic search over logged fields, no playback, no client Library. The text below is the design it replaces; the parts moved out are in the Library sister project (`docs/project-scope-features.md` in `odofad/MagStudio`).

Available on both server and client.

**Server**
- Project → Mag → Clips → Player + Export list.
- “Add to list” updates `exportcard.txt` immediately.
- Export action starts the media copy (not built; Phase 8). If any clip is cold, a cold-pull request is created for the Zmag manager.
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

> **Replaced by D35 (18 December 2026):** an export is whole mag folders, exactly as ingested, copied into `bins/<folder name>/<mag folder>/` by the admin. No per-owner folders (D32's `bins/<owner label>/` is dropped), no clip lists, no in/out points. The text below is the clip-list design it replaces.

Path configured in path.conf. Default suggestion outside the magvault tree (e.g. separate ZFS dataset).

Each export is a folder whose name is assigned by the operator at creation time.

```text
bins/
  <operator-assigned-name>/
    exportcard.txt
    exportcard.txt.backup          # single previous version only
    <YYYYMMDD>_<mag-uuid>/         # original mag folder name, recreated (until Phase 8)
      <original clip names + sidecars>   # copied, never linked
```

- Only original media and matching sidecars. No proxies of any kind.
- Copies, not symlinks or hardlinks. Space saving left to ZFS dedup or the operator.
- Folder names and clip names are immutable and match the originals. From Phase 8 (D11): clip file names still match the originals; each mag folder is named with the mag's display name in the export's project when it is made, is never renamed after that, and holds an unchanged copy of the mag card. `exportcard.txt` `/2` records each clip's folder.
- Multiple source mags produce multiple original-named subfolders.
- Magvault discovers exports by walking the bins path and reading the cards. Folders are the record; a full export table in the database is optional.

### exportcard.txt

> **Replaced by D35:** the card lists the folder's mags and their copy state (`magvault-exportcard/2`); the clip lines move out with the clip lists.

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

> **D35:** it stays, read-only, and shows each export's mags with their copy state (cold, pulling, copying, done) and the files on disk.

Read-only viewer for existing exports.

- List of export folders under `bins/` (name, project, date, status).
- Open one → show the export card (clips, optional in/out) and the on-disk files.
- Status per mag and per export: waiting / cold / copying / done ("waiting" was "warm" until 26 December 2026: warm is a mag's word).
- No editing and no delete in this screen.
- `Enter` opens the export's project in the Library.

**Status rules**
- Export status is `cold` if any clip is cold.
- Export status is `done` when all clips have been copied (and verified if verification is on).
- Date column shows the export card’s `created` date.
- On-disk listing includes original clips and their matching sidecars (names come from the source mag).


## Zmag manager

A **zmag** is a set of 2 to 12 drives in one ZFS parity group (mirror, raidz1, raidz2 or raidz3, allowed by drive count, D33) used for server-side cold storage. Zmags made before D33 are 4 drives in raidz1, and stay valid.

**Creation**
- Operator selects 2 to 12 raw drives and one of the layouts allowed for that count (D33).
- Command creates the pool with:
  - `recordsize=1M`
  - `compression=lz4`
  - `atime=off`
  - `primarycache=metadata`: ZFS keeps no footage in memory, so the hash check after a copy reads the drives (26 December 2026; an older zmag gets it when it is imported)
  - `magvault:type=zmag`
  - human name `zmag-01`, `zmag-02`, …
- Only pools with that property (or matching name pattern) are ever imported or mounted. All other zpools are ignored.
- Drives are named by `/dev/disk/by-id` (a multipath map by `dm-uuid-mpath-…`), never `sdX`.
- Multipath safe (decided 2026-12-09): paths are grouped by WWN and each disk is listed once; a multipath device is preferred over its paths when one exists; two paths to the same disk can never be marked (the helper refuses it too).
- Mixed drive sizes (decided 2026-12-09): as ZFS does, each drive is used at the smallest drive's size (the helper passes `-f` only for that, after its own raw-drive checks); the usable figure is worked out from the smallest drive.

**Create flow** (opened with `n` from the Zmag manager)
1. List available raw drives.
2. Operator marks 2 to 12 and picks one of the layouts allowed for that count (`l`); marking a drive goes back to that count's default (D33).
3. Confirm auto-generated name (`zmag-NN`) and the fixed properties above.
4. Sudo password required.
5. Create the pool and mount it.
6. New zmag appears in the right pane.

**Local operation**
- Plug in drives → `i` (with the sudo password) imports and mounts only recognised zmags: pools named `zmag-NN`, by their by-id paths; one without `magvault:type=zmag` is exported again at once (decided 2026-12-10: sudo asks every time, so import cannot run unattended; no command is typed).
- A docked zmag is untrusted input (zmags travel; security review 2026-12-12, S1). The helper imports it **without mounting anything** and off the boot list (`zpool import -N -o cachefile=none`), checks the type and that every dataset is a file system mounting at `/mnt/zmags/<name>` or below (no volumes), sets `setuid`, `devices`, `exec`, `sharenfs` and `sharesmb` off on every dataset, mounts each with `nosuid,nodev,noexec`, and only then puts it on the boot list. A pool that fails any check is exported again with the reason. New zmags are created with the same five properties off. The import has no time limit, and a failed export is reported, not fatal.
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

**Remote zmag station:** moved out of Magvault to a sister project on 21 December 2026 (owner; `docs/project-scope-features.md` §8 in `odofad/MagStudio` keeps the design). Magvault keeps `zmags.station` and shows a remote station's zmag as status only; copies, imports, ejects and pool actions are local to this server.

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

`magvault keys` (Phase 5) does the same from the command line: `list`, `add <label> <public key>`, `generate <label> [--out <file>]` (the private key printed once or written to a new file, never kept; not handed over, it is revoked), `revoke <label>`. It has no USB option: `--out` writes to a mounted stick as to any path, and the screen's `u` goes in Phase 10.

Private keys generated on the server are not stored long-term after they have been handed over. Only the public keys and a label (client name) are kept.

Database tracks every placement (mag UUID, zmag id, copy number, date, status). Backup view shows which mags have zero, one, or two-plus copies.

## Telemetry

Dropped on 18 December 2026. The telemetry file (live numbers in `/dev/shm`, a disk copy every 30 minutes, keys `telemetry_live` and `telemetry_disk` in `path.conf`) was never written: every number it was to hold has a source already (the database, serve's heartbeat, `zpool status`), and drive or path trouble already goes out as `problem` events (D29).

- The server dashboard reads those live. From Phase 9 its ZFS blocks (D16) read `zfs list` and `zpool status` when it draws, as the Zmag manager's health screen does.
- What is wrong in Magvault right now goes to monitors through the health file (D34). Machine health over time (ZFS, SMART, load, memory, failed services, logins, updates), for the Magvault server as for any other machine, is Vitalstatistix's job (`odofad/Vitalstatistix`), a sister project (`docs/project-scope-features.md` in `odofad/MagStudio`).
- `path.conf` files written before still hold the two lines; they are read and ignored without a warning. `magvault init` no longer writes them, and Settings shows eight roots.

The server dashboard must show (the ZFS rows come with D16's dashboard blocks, Phase 9):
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
- Server line includes the client label, for example: `WARN client field1  server committer down; ingest waiting`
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
- Outside tools are not modules either, and never run inside Magvault. They read event files (D29) and offer import files that a person applies (D31). Clients and Connections, workbees, transcripts and the desktop client are sister projects (`docs/project-scope-features.md` in `odofad/MagStudio`).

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
- Scripts that react to Magvault (SpeciesNet, a message when a drive fails) do not drive the CLI: they watch the events folder (D29). Their results come back as import files (D31).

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
- Outside scripts (an account in `magvault-scripts`; D29, D31)
- Other apps that read the archive (an account in `magvault-readers`; D36)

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
| A docked zmag is hostile (zmags travel: offsite, other stations; security review 2026-12-12, S1, S3, S4, S8) | Imported without mounting and off the boot list, its type and every mount point checked, mounted with setuid, devices and exec off. serve never follows a link on a zmag (temp files, `mags/`, mag folders), and a pull refuses more than 256 MiB beside the hashed media. Media is always checked against the stored hashes. |
| A local account sends admin-only requests (security review 2026-12-12, S2) | Admin-only actions (encoder, settings, keys, zmag) come only from the admin's own inbox (`event_folder/inbox/admin/`, 0700). Only serve can change `inbox/` itself, so nobody can put another folder in its place. The producers' inbox is sticky (3770). A request that is a link is refused. A file a client uploads is never read as a request (D42). |
| An outside script is broken or hostile (D29, D31) | It never runs inside Magvault and never writes the database or mags. It reads event files (0640 in a 2750 folder) and writes only the imports folder (sticky 3770). Magvault never reads the events folder back. An import file is strict (one error refuses it all), size-capped, read like a request (plain file, one link), checked by serve on arrival and again when applied, carries only fields the database has (animals from `species.txt` only), and is applied by a person, adding values and never replacing them. Read access to mags for scripts is open (D29). |
| Another app on the server reads the archive (D36) | Read-only by ACL (`magvault-readers`: `r-x`, never an owner, never in a writing group; the helper refuses such accounts). It reads a published catalogue, never the live database, so it cannot block serve. Writes come back only as imports (D31). See `docs/app-access.md`. |
| A reader key is stolen, or the program that holds it is hostile (D36) | The key runs only the gate in reader mode: `rrsync -ro` in the folders on its own line, one copy at a time, with a limit if the admin set one. No shell, no forwarding, no terminal, an empty environment. The account reads as a local reader does, so the kernel refuses writes, uploads, the database, the logs and the config even if the gate were wrong. It writes only its mailbox: lines serve reads as text, limited per minute. It can copy what it was given, with the names in `magcard.txt`; revoking the key ends that at the next login. |
| A stolen or misused client key changes mags it uploaded (D36) | Each mag folder in `mags/` is serve's own (0750), made before the upload is checked; the uploaded files are moved into it, and an upload with a hard link is refused. The upload account cannot enter it. Left: a process of that account that still has a file open as the commit starts. |
| Export lists across clients (security review 2026-12-12, S12) | Closed: exports are the server admin's (D35), and since 28 December 2026 the gate does not list them. The catalogue names the exports a mag is on. |
| The clients' account reads the whole database (Phase 5 hardware test, 19 December 2026) | Closed on 28 December 2026: the gate opens no database. It answers from the published catalogue (D41) and lists, and a client's `magvault mags` reads the client's own copy. A new server gives the account no right on the database, and an older one takes it back when it is brought up to date. |
| One client deletes another's uploads | A client's key runs only the gate, and the gate roots `rrsync -wo` in that client's own folder. The folders themselves all belong to the one account `magvaultclient`: someone who gets a shell as that account on the server could delete every upload that is not committed yet (the test server, 23 December 2026), and nothing else. Known and accepted: the clients keep a mag until it is committed. |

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
- A temp project is called **from the field** on every screen, in every answer and in what a command prints; on the computer that made it **made here**, until the server has it. A list shows that after the name (`Night · from the field`); in a sentence the name stands alone. The words temp, `(T)` and real project are only in stored values, file names and the log file (Forgejo issue 100, 2 January 2027; before, a `(T)` suffix).
- Operator sets a project name and FPS (other requirements optional). Once mags are assigned to a temp project, edit and delete are locked until those mags have synced to the server. Delete always asks first.
- Dumping and uploading are unhindered. Approval only gates the encode pipeline, not the copy.
- Dump proceeds as normal and gets a UUID. Copy can go to staging and/or the field set.
- When the server is reachable, the mag is pulled up.
- It does not enter the encode pipeline.
- It sits in waiting until the Project manager assigns it to a real project.
- Anyone can create a temp project. It is not in the final archive until a producer approves it in the Project manager and assigns it to a real project.


### Project manager — Phase 2

Server-only. The producer reaches it by a normal SSH login to the server (separate from the client gate key), then runs `magvault ui`. The client does not show the Project manager.

- Create a real project (name, requirements from the fixed lists, FPS required; optional since D79).
- List open, closed, and temp projects.
- Merge a temp into an existing real project, or assign a new name.
- Edit requirements. A change only affects the incompatibility warning on later ingests. Old mags are not rewritten.
- Job card is the client view of an open project's requirements.


**Encoder backend**
- `magvault.conf`: `encoder: gpu|cpu` (default gpu), `default_profile_320p: default-320p`, `default_profile_320p_gpu: default-320p-gpu`, `vaapi_device: /dev/dri/renderD128`.
- `gpu`: AMD VAAPI (`h264_vaapi`) with the GPU profile. If the render device is not usable at start, use the CPU profile and log WARN once.
- Offload all the card takes; the CPU is the last resort (decided 2026-12-13 after the test server run: 4K50 at about 5 fps with CPU decoding). Per clip, in this order:
  1. Decode, scale and encode on the GPU (`-hwaccel vaapi -hwaccel_output_format vaapi`, `scale_vaapi=…:format=nv12`). Frames never leave the card.
  2. If that fails, decode on the CPU and still scale and encode on the GPU (`format=nv12,hwupload,scale_vaapi`). The card is tried once per video format (codec and profile, such as `h264 High 4:2:2 Intra`) while serve runs, logged once as INFO (a fixed limit of the card, not a fault); later clips of that format, in any job, start here. A restart tries the card again (a new driver or card).
  3. If that fails too, that clip alone runs on the CPU profile, with a WARN. The job keeps the GPU profile.
- A render device that cannot be opened during a job sends the rest of that job to the CPU profile, with a WARN. If the CPU run also fails, the clip fails with the CPU error.
- The job's end line names the clips that fell back ("fell back: 2 decoded on the CPU, 1 on the CPU profile default-320p").
- `cpu`: libx264 with the CPU profile.
- Server setup: `magvault` in group `render`. Check with `vainfo`.
- Every camera ends up 8-bit 4:2:0 (nv12). Width is computed from the probed source and passed to `scale_vaapi`.


**Phase 2 schema (before coding)**
- `projects.kind`: `temp` or `real`. Default `temp` for ingest `n`.
- `projects.approved_at`, `projects.approved_by` for the producer merge.
- Merges are recorded in `project_log`. Existing projects migrate as `real`.
- `projects.requirements`: FPS required (optional since D79); other fields optional. GOP not format.

### Phase 2 decisions

- Encode runs on the server. Clients do not encode. `magvault.conf`: `encoder: gpu|cpu`, `default_profile_320p` (CPU), `default_profile_320p_gpu` (GPU). CPU profile is `default-320p` (libx264, CRF, preset). GPU profile is `default-320p-gpu` (h264_vaapi on AMD, its own rate control). With `gpu`, use the GPU profile if it works. If there is no GPU, use the CPU profile and log WARN. (Fallback within a job: "Encoder backend" above.)
- A 320p job is created only when a mag is assigned to a real project. Temp mags are not encoded. (Replaced from Phase 7 by D5: every committed mag is encoded.)
- Status on day one: queue depth, disk free, serve heartbeat (read live; there is no telemetry file, see "Telemetry").
- Temp projects: ingest `n` always creates a temp project. FPS is required. No auto-merge by name. Client refuses a name already in use locally. Producer merges or renames in the Project manager.
- Real projects are created only in the Project manager on the server. A producer reaches it by a normal SSH login to the server (not the gate), then runs `magvault ui`. The client stays thin: `n` creates a temp project. The producer key on the client only edits the Job card.
- Key manager in Phase 2 is a TUI.
- Clean: field does not manage archive copies. Server ZFS is the primary defence. USB may be wiped once synced.

### Phase 2 – Proxies, encoder, dashboards, projects, keys
- 320p encode worker. Jobs start only on assignment to a real project.
- GPU decoding (13 December 2026, after the test server run): decode, scale and encode on the card; CPU decoding, then the CPU profile, only for what the card cannot take ("Encoder backend").
- Encoder module (queue + ad-hoc to custom_encode/).
- Server dashboard (landing) and client dashboard. Library is a stub only. Full Library is Phase 3.
- Telemetry file. **Not built**, and dropped on 18 December 2026 (see "Telemetry").
- Project manager: create real projects, set requirements, merge or rename temps, Job card on the client.
- Key manager TUI: generate, accept, revoke, producer flag.

- Producer key and Job card are Phase 2, not deferred.

### Phase 3 – Logging & Library
- Logging module (fields written to magcard # logging section).
- Library on server and client (local proxy cache, pull proxies).
- Export card updated on add.
- Cold-pull request generation.
- **Not built** (16 December 2026): the media copy into the export's bin folder, and playback in the Library and Logging. The screens say "comes in a later pass". Both come in Phase 8 (see "Features placed on 16 December 2026" under Phase 5).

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
- Status (13 December 2026): hardware tests passed (`docs/tests/zmag-*`: create, copy, evict, recycle bin,
  cold pull, multipath, replace and failover; last `zmag-rerun-6116c92`, `zmag-recheck-6562fcb`); security review fixed (`docs/audits/phase4-security-review.md`, all but S9,
  deferred to Phase 7, and S12, accepted); the first run on the test server passed (`f0afe7e`) and its findings fixed.
- **Closed 16 December 2026** (`docs/tests/serval-closeout-9b5eca9-20261216.md`, `a6e31e8`): the producer
  refusal (an admin-only request and a linked request refused, nothing applied) and a 2-drive mirror zmag on
  real drives (D33): create with a wrong then the right password, a one-mag copy verified, eject, import. Its
  non-blocking findings are fixed after it.

### Phase 5 – Remaining modules

**Closed on hardware on 22 December 2026** (the test server; the status line at the top names the runs). The table below is the status on 16 December 2026 (checked against the code):

| Module | Status |
|---|---|
| Export bins browser (read-only, shortcut to Library) | Built |
| Key module (admin, generate or accept, USB export, discard on leave) | Built. USB export is removed in Phase 10 (D27). |
| Logs viewer (file-based, 30-day default) | Built |
| Settings (admin on server, client-relevant on client) | Built (the server's `path.conf` roots; the client's settings). `event_folder` among them (D42). |
| Sudo helper (single root-owned binary, password every time) | Built |
| Event files for outside scripts (D29) | Built 13 December 2026 (`482fd4c`) |
| Profile Editor (admin) | Built 16 December 2026: the screen (dashboard `p`, the Encoder's `e`) and `magvault profiles` |
| CLI for the screens since Phase 3 (G7–G13) | Built 16 December 2026: `magvault bins` (G9), `settings` (G10), `logs` (G11), `zmags` (G13), `keys` (G12), `logging` (G7), `mags` and `exports` (G8) |

Phase 5 is built; its hardware test on the test server and its security review close it (phase gate).

**Features placed on 16 December 2026.** Each was designed in this plan but was in no phase until a check against the code on 16 December 2026. The owner locked their phases the same day:

| What | Designed in | Phase |
|---|---|---|
| CLI for the screens built since Phase 3 (gaps G7–G13 in `docs/tui-cli-parity.md`: Logging, Library and exports, bins, Settings, logs, keys, zmags), named as D10a says, each sending the same request as its screen | "CLI and scripting" (every TUI action has a CLI) | **Phase 5**, before Phase 7 adds more screens |
| Copying an export's media into its bin folder (`export_clips.copy_status`, the `export-done` event, the client pulling the finished files). Without it an export never finishes. | "Library module", "Export bins (locked)", D29 | **Phase 8**, changed by D35 on 18 December 2026: whole mag folders copied into the export's named folder, verified against the MHL; `export-done` when the last is in. No client pull of finished files |
| Playback: mpv over IPC on the 320p proxy, kitty or sixel video, audio through PipeWire or ALSA, quick local proxies when offline | "Media playback" | **Moved out** on 18 December 2026 (D35) to the Library sister project |
| Soft lock (a mag used on a production warns before reuse; an admin clears it, D32) | "Soft lock" | **After alpha** (owner, 26 December 2026) |
| Telemetry file (`telemetry_live`, `telemetry_disk`): serve writes the live numbers to RAM and a copy to disk every 30 minutes | "Telemetry" | **Dropped** on 18 December 2026: the dashboard reads live; machine health is Vitalstatistix's |
| Profile updates (new `.cam` / `.enc` files from the package or a profile repository, local edits kept unless the operator confirms) | "Profile updates" | **Phase 9**, with the PPA (D21) |

### Phases 7–10 – Projects, Library and Logging, pictures, ZFS, users per key

Locked on 12 December 2026: see "Decisions 2026-12-12" (D26) at the end of this file. Phase 4 closed on 16 December 2026; Phase 5 carries on alongside; Phase 6 comes last.

- Phase 7 – Card version guard, many-to-many projects, Unassigned, mag names, 320p for every mag; the new ingest facts (D37, D39, D40).
- Phase 8a – The plumbing: the event folder and inboxes (D42), read access (D36), the basic Library (D35), Samba exports (D38). Split from Phase 8 on 18 December 2026, so each is a size one hardware test can cover.
- Phase 8 – Logging (D39) on the server and on the client (D41), Logging setup; imports into Logging (D31); shared keys. (The soft lock: after alpha, 26 December 2026.)
- Phase 8b – Pictures (D30): photo mags, previews and Logging for photos. Its own phase, decided 16 December 2026, so Phase 8 stays a size that one hardware test can cover; it ends with a test on a real photo card. Numbered 8b so Phases 9–11 keep their numbers.
- Phase 9 – ZFS on the server: install, database dataset, system-file copy, dashboard blocks, PPA packaging with profile updates.
- Phase 10 – One system user per key (D32).
- Phase 11 – none (workbees and transcripts moved out to sister projects, 18 December 2026).
- Phase 12 – none (remote zmag stations moved out to a sister project, 21 December 2026).

### Phase 6 – Polish
- Split function.
- HQ proxy toggle.
- Docs.
- Remote zmag stations moved to Phase 12 on 16 December 2026, then out to a sister project on 21 December 2026; the desktop client moved out to a sister project on 18 December 2026. (Packaging moved to Phase 9, D21.)

## Borrowed ideas

See NOTES.md. Main ones in use:
- Verified SHA-256 full-card copy from BitMatch.
- Camera detection seed list from BitMatch.
- Keep original names + sidecars.

## Open points

- The points still open from 12 December are in "Decisions 2026-12-12", D28. D29 to D44 list their own; "Decisions at a glance" at the top says where each stands.
- Exact terminal UI details still open in some mockups (truncation at 120×36, a few key letters).
- Card-layout detection completeness and fallback.
- Failure and retry semantics for every copy path.
- Details of the later split UI.

## Decisions 2026-12-12: projects, names, Library, Logging, ZFS, clients (locked)

**Status: LOCKED** on 12 December 2026 by the owner. This section replaces the proposal of 11 December (P1–P24). It came out of the design session of 11 December (`NOTES.md`, "Design session 2026-12-11"), the review of 12 December, and the owner's answers to it. Each decision below was checked against `docs/design-philosophy.md`.

- Where this section disagrees with locked text earlier in this file, **this section wins**. The earlier sections changed in the same commit say so. The rest are listed under "Locked text to edit when the phase is built" (D27), and are edited in the commit that builds that phase (coding rulebook §8).
- D29–D33 were added on 13 December 2026, D34–D43 on 18 December, D44 on 19 December. Built so far: D29 (event files), D33 (zmags of 2 to 12 drives), the server dashboard's arrows (D25), the health file (D34) and the About page (D44). The phases are D26.
- Terms as in `docs/glossary.md`.

### D1. Names on screen

- The operator should never have to read a UUID. A UUID shows only in the **details line of the selected item** and in logs. Never in a list, a popup, a project name, a mag name or a clip name.
- Every screen that lists mags (Library, Logging, Project manager, Zmag manager, Encoder, Export bins) shows the mag's **display name** (D2), as it reads in the project that is in context (the project being viewed, filtered on, or the export's project). With no project in context: its first project (the one it joined earliest).
- Clips show their readable name (D9); the camera file name moves to the details line.
- Folders on disk, `magcard.txt`, `exportcard.txt` and logs keep UUIDs and original names. **Display only.** Camera files are never renamed (`docs/design-philosophy.md` §1).
- Names contain no spaces: words are joined with `_`. Anything other than letters, digits, `_` and `-` becomes `_`; runs of `_` collapse.
- `(T)` marks a temp **project** name only. It is not part of a mag's display name.

### D2. Mag display names

`YYYY_MM_DD_Project_Camera_MagNN`, e.g. `2025_05_20_Lions_At_Home_FX6_Mag03`.

| Part | Rule |
|---|---|
| `YYYY_MM_DD` | The confirmed shoot day (the date in the folder name). |
| `Project` | The project label, spaces as `_`. `Unassigned` for the Unassigned project (D4). |
| `Camera` | The camera profile's `short_name:` (D3). `Mixed` for a mixed-camera mag (`mixed_cameras`). `Unknown` for an old mag with no profile. |
| `MagNN` | The mag's number in that project (D3): at least two digits, wider past 99 (`Mag100`). `New` until serve has committed the mag (an offline client). |

- **Worked out, not stored.** Only the number is stored (D3). The name is built from its parts each time it is shown, so renaming a project or changing a profile's `short_name:` never leaves a stale name.
- **The mag card holds a snapshot** of each project's name as it was when the card was written (D3), so a folder still explains itself. The database is the truth.
- The mag folder stays `<YYYYMMDD>_<mag-uuid>` and is never renamed.
- **The server's names win** (owner, 20 December 2026, after the hardware test at 80f08bb: the test server's profiles had no `short_name:`, so one mag was `…_sony-vg20_…` on the test server and `…_VG20_…` on the client's cards). A client names mags with the server's short names: serve publishes each camera's short name in `magvault-cameras/2` (its id when it has none), and the client gives its own profiles those names before it writes a card (ingest, pull-back). At start, serve adds the shipped `short_name:` to an installed camera profile that has none, when a profile of that file ships with the build; the admin's own profiles are left alone. A cut name gives up its shoot day first (`Lions_At_H…Mag03`), since the project and number tell mags apart.
- **Inside a project, the project drops out** (owner, 21 December 2026, Phase 5 close run 827ecb7, finding 8). Where one project is in context and the list has no column of its own for the day or camera (the Library, the Zmag manager filtered on a project), a mag reads `2026_11_27 A7III Mag13`; a cut one keeps its number and cuts the camera (`util::cut_in_project`). Lists of several projects keep the rule above. Every list of mags is in display-name order: day, project, camera, number.
- **Built 20 December 2026 (Phase 7 step 3b):** `mag::names` works the name out (`display_name`, `word` for D1's rules, `camera_part`), and `Names::load` reads every mag's name in each of its projects for a screen. `mags.mixed_cameras` (schema 9) comes from the card's `mixed_cameras` at commit. A profile no longer installed shows its id.

### D3. Projects are folders of mags (many-to-many)

A project is a database grouping, shown as a folder of mags. A mag may be in **several** projects; its data exists once. Line 93 ("No project folders on disk") stays true.

- **Shared by the mag, not the project:** logging, proxies, the 320p encode, zmag placements, the mag card.
- **A mag always has at least one project.** Removing its last one puts it in Unassigned (D4).
- **Closed projects never take mags.** A mag already in a closed project stays there. (A hard rule on purpose: `docs/design-philosophy.md` §6.)
- **Removing a mag from a real project asks first.** The prompt says how many of its clips are on that project's export lists.
- **Numbers.** Each project counts its mags: the next mag to join gets the next number (`projects.next_mag_number`, never lowered). A mag that leaves and later rejoins the same project **gets its old number back**: link rows are never deleted, only marked removed. A mag in two projects has a number in each.
- **Merge** of a temp project into a real one links each of the temp's mags to the real project (next numbers, in shoot-day order, then ingest order), unlinks them from the temp and closes the temp. A temp project left with no mags closes on its own.
- **Soft lock** records the project the mag was used from, beside the production name.
- **Exports** name one project: the one being browsed when the export was made (from the By mag tab: the mag's first project).
- **Zmags:** one placement per mag per zmag, whatever the number of projects. The project filter shows a mag under each of its projects.
- **Search** matches a mag by any of its names.
- **Log lines** name a mag by UUID and by its name in the project in context.

**Schema** (version bump and migration, coding rulebook §15):
- `mags.project_id` is removed.
- New `mag_projects`: `mag_id`, `project_id` (key together), `mag_number` (unique per project), `added_at`, `added_by`, `removed_at` (null while linked), `removed_by`.
- `projects.next_mag_number` (starts at 1).
- `projects.kind` gains `unassigned` (D4).
- Migration: one link row per mag, numbered per project in `ingested_at` order. It is run on a copy of the alpha server's database first, twice, and the numbers must come out the same both times.
- **Built 20 December 2026 (Phase 7 step 2a), schema 7:** `mag_projects`, `projects.next_mag_number` and the `unassigned` kind (`projects` is rebuilt with foreign keys off, as SQLite's procedure says, and checked before the commit). Links are numbered per project by `ingested_at`, then folder. A new mag is linked at insert; a merge links the temp's mags in shoot-day, then ingest order and unlinks them from the temp (`projects::store::link_mag`, `unlink_mag`). Step 2b (schema 8, the same day): every read goes through the links (a mag's first project where one is needed, D1), and `mags.project_id` is gone; `mags` is rebuilt as `projects` was. The links live in `mag/store/links.rs`; a project's next number comes from `projects::store::take_mag_number`. Tested twice on copies of a hand-made schema-5 database (`schema_7_links_each_mag_to_its_project_numbered_the_same_way_every_time`); **the run on a copy of the alpha server's database is still to do** (the alpha server is out of the workspace's reach). On real hardware (test at 80f08bb, 20 December 2026): the test server's database went from schema 5 to 9 under serve, and the migration run on four copies of its pre-test backup gave the same links and numbers as the live database every time (P03, P04). That is one data set; the alpha server's is still owed, before the alpha server is upgraded.

**Mag card** `magvault-magcard/2`: the single `project_uuid:` / `project_name:` lines become a `# projects` section, one line per linked project: `project_uuid | project_name | mag_number | display_name`. Readers accept `/1` (one project, no number). Reconcile compares the list; the database wins, the old card is backed up first.

- **Built 20 December 2026** (Phase 7, step 4a): every card written is `/2`. The `# projects` section comes after the header, the mag's projects in the order it joined them. A card is written with `MagNew` and no number until serve commits the mag; the commit puts the number on the staged card in the same transaction, before the folder moves into `mags/`. `project_status:` and `project_kind:` leave the card with `project_uuid:` and `project_name:` (they describe one project; the database has them, and nothing read them from the card but the pull-back's comparison). A `/1` card is read as its one project with no number, and any rewrite makes it `/2`; serve takes a `/1` upload from a client not yet updated. Reconcile compares the list (projects, order and numbers; the names too when the camera profile is installed) and rewrites the card from the database, backup first. A client names a card's projects with its own copy of the camera profiles. Phase 8's new logging columns and D30's clip kind, written as `/2` in D9 and D30, come in the next version, `/3`: `/2` is now taken, and the version guard needs every addition to raise the version.

**Version guard (before any `/2` card exists):** every program that rewrites a card (mag card, export card, `logging.conf`) refuses one whose format version is newer than it knows, and says so. Today the mag card reader skips sections it does not know, so an older client doing assignment pull-back would drop `# projects` and write the card back as `/1`. The guard ships to the server and every client first (D26, Phase 7).
- **Built 20 December 2026** (Phase 7, step 1): `textfile::newer_version` tells a newer version of the same format. `MagCard::parse` refuses a newer mag card, so serve refuses such an upload; reconcile reports it as a problem and never replaces it; the rewrite after a merge or approve and the client's assignment pull-back refuse it and say so; `ExportCard::write` never writes over a newer export card. Each says `… is magvault-magcard/2, newer than this build writes (magvault-magcard/1): not changed; update Magvault on this machine`. `logging.conf` does not exist yet; it is written with the guard when Phase 8 makes it.

**Assignment pull-back** sends mag UUID → list of (project, number). The client rewrites only cards whose list differs (old card backed up first, project lines only), as today.
- **Built 20 December 2026** (Phase 7, step 4b): `magvault-assignments/2`, a line for each project of each mag: `mag_uuid | project_uuid | mag_number | project_name | kind`, in the order it joined them, Unassigned among them (so clients learn it, D4). An older server's `/1` (and a list with no version line) is still read, one project a mag with no number. The client compares the card's projects, order and numbers with the list, and writes the list with each name made from its own camera profiles; the new-temp keys go once the mag is in no temp.

**Camera profiles:** `.cam` gains an optional `short_name:` (letters, digits, `-`; e.g. `FX6`, `A7SIII`). Without it the profile's `id:` is used. Every shipped profile gets one. Generic profiles are shipped for cameras without their own (`generic-avchd`, `generic-handycam`, …). There is still no free-text camera (line 311 and "Schema notes" stay as they are).

### D4. Unassigned and temp projects

- A fixed project **Unassigned** always exists. It cannot be renamed, closed or deleted. It has a fixed id, the same on every machine, so an offline client can use it.
- It is listed **first** at ingest, above the open real projects. Camera, format, gamma, gamut, shoot day and FPS stay required.
- It has no requirements, so it never shows a requirements warning.
- Mags are sorted out of it in the Library (D7).
- **Built 20 December 2026 (Phase 7 step 2a):** the fixed id `00000000-0000-4000-8000-000000000000`, made at every start (`projects::store::ensure_unassigned`). serve refuses to rename, close, approve or merge it, and no project may take its name. Server ingest finds it by name. It is listed first in the Project manager, and left out of the lists for clients and the Library until clients know it (step 3) and mags can be sorted (Phase 8a).
- **Temp projects stay** (ingest `n`, `(T)`, approve or merge in the Project manager). Temp means "named, not approved yet"; Unassigned means "not sorted yet". Both are kept.

### D5. 320p for every committed mag

- Every mag gets its 320p proxy job when serve commits it: real, temp or Unassigned. A proxy belongs to the mag, so it is made once, whatever project the mag ends up in.
- Joining or leaving a project queues nothing.
- This replaces "a 320p job is created only when a mag is assigned to a real project; temp mags are not encoded" (edited below in "Ingest flow", "Proxies", "Phase 2 decisions" and the shipped encoder profile note).
- **Built 20 December 2026** (Phase 7, step 5): the commit queues the 320p job for every mag with clips, server ingest and upload alike, in any project. A merge or approve queues a job only for a mag that has none: a mag committed before D5, when temp mags were not encoded. Its message names the jobs only when it queued some (`Night (T) merged into Night: 2 mag(s)`). The texts that said temp mags are not encoded now say they wait for a producer to merge or approve them. The shipped `default-320p.enc` note and the glossary say so; an installed copy keeps its old note until it is replaced.

### D6. Project manager (server)

- Sets projects up: create, edit, close and reopen real projects; approve or merge temps; requirements. Unchanged.
- The right pane lists the selected project's mags, read only: display name, camera, FPS, shoot day, logged count (`4/11`). No assigning here; that is the Library.
- *Gone since D63 (backup is always on; `magvault zmags project` stays):* `z` sends the project to a zmag: a popup of **mounted** zmags only, each with free space and how many of the project's mags are already there (`zmag-03  1.8 TB free  3 of 12 here`). Free space is checked for the whole set first. Enter queues the missing mags; cold mags are skipped and counted. With no zmag mounted, it says so and points to the Zmag manager.
- `z` is **admin only** (the `magvault` login). The producer's login does not show it.
- **Built 20 December 2026** (Phase 7, step 6a): the right pane lists the selected project's mags by their number there, under its details: display name in that project, camera (the name's camera part), frame rates (`25 fps`, `25/50 fps`), shoot day and logged clips (`4/11`, the Logging screen's rule, `mag::store::project_mags`). A mag not on the server's disk shows its state (`cold`). Nothing is assigned here.
- **Built 20 December 2026** (Phase 7, step 6b): `z` (the admin's; the producer's keys line does not show it and the key does nothing there) reads the zmags and opens a popup of those mounted here: `zmag-02   1.8 TB free   3 of 12 here`. Enter checks the whole set of missing mags against the free space; if it fits it asks (`Copy 9 mag(s) of Lions to zmag-02 (1.2 TB)? 1 cold mag(s) skipped.`) and sends one `zmag-copy` request a mag, as `c` in the Zmag manager; if not, it says so and queues nothing. A copy already queued or running there counts as on its way, neither here nor missing. With no zmag mounted it says so and points to the Zmag manager. The counting is `zmag::view::on_zmags`; `magvault zmags project <project> [<zmag>]` lists and sends the same way.

### D7. Library: sorting and finding

> **Mostly replaced by D35 (18 December 2026).** Stays in Magvault: the project popup and `m` (move), `c` (copy to), `x` (remove from a project) and `z` (push to zmag), admin only, one request each; Unassigned; the D3 rules. Moved to the Library sister project: the two tabs, the clip-level advanced search (`f`), `a` (add a clip to an export list), and "clients search on the server". The `/` search becomes D35's basic search.

The Library is where footage is sorted and found, on the server and (browse, search, export lists) on the client. Editors use it (D12).

**Two tabs**, switched with `[` and `]`:
- **By project:** projects as folders, Unassigned first, then open, then closed. Open one to see its mags, then clips, player and export list as today.
- **By mag:** every mag once, newest shoot day first: shoot day, camera, FPS, project(s) (`Lions_At_Home +1`), logged count, status (warm / cold / warm & cold).

**Selection:** `Space` marks one mag, `Shift+↑` / `Shift+↓` extend a range. The footer says `4 mags selected`.

**Keys** (with the shared set, D8):

| Key | Action |
|---|---|
| `a` | Add the clip to the export list (unchanged). |
| `m` | **Move** the marked mags to a project: out of Unassigned, or out of the project being viewed (By mag: asks which project to move out of when there are several). |
| `c` | **Copy to** a project: the mags stay where they are and also join the chosen project. |
| `x` | **Remove** from this project (asks first). A mag whose last project goes returns to Unassigned. |
| `z` | **Push to zmag:** the marked mags, or the whole project if none are marked, through the D6 popup. |
| `/` | Quick search: filters the list as you type (display name, project, camera, shoot day, notes; words ANDed). `Esc` clears. |
| `f` | Advanced search (find): a form over logged data (D9 fields, description words, tags, camera, project, date range, minimum stars, slow motion; `OR` / `AND`). Results are per clip; `Enter` plays the 320p, `a` adds to the export list, `g` goes to the clip's mag. |

- The project popup (`m`, `c`) lists open real projects and Unassigned, with a filter box. Temp projects are not targets (they are approved or merged in the Project manager). Enter confirms with one line: `Move 4 mags from Unassigned to Lions_At_Home?`
- `m`, `c`, `u` and `z` are **server, admin only**. Clients browse, search and build export lists. From Phase 10 (D32): `m`, `c`, `u` need the producer flag, `z` the administrator flag.
- Several mags in one action are **one request**, applied all or nothing.
- **Built 25 December 2026** (marking, for D35's Library): `Space` marks a mag in the Mags pane, `Shift+↑↓` marks on, `Esc` takes the marks away first, a marked mag has a `*`, and the strip says `4 mags selected`. `m`, `c`, `u` and `z` send one request with a `mag:` line for each mag; none is changed when one is refused. `e` exports the marked mags as `E` does the project: one `export-add` a mag, so one refused mag does not hold back the others. With nothing marked every key works as before. `magvault mags move|copy|remove` take several mags too.
- **One request for several mags on an export** (owner, 25 December 2026): `exports add <export> --all` and `e` with marked mags send one `export-add`, all or none. With one request per mag, serve could finish the first mags, show the export and write `export-done` before the rest was asked for.
- **Push to zmag** copies each missing mag once per zmag. Mags added to the project later are not pushed on their own; the project shows `2 mags not on zmag-03`.
- **Clients search on the server:** the client sends the search through the gate and shows the answer. It never holds a copy of the logging data.
- Advanced search only finds what was logged.

### D8. Shared keys

The same keys mean the same thing on every screen. These are the conventions most terminal tools use (file managers, htop, lazygit, k9s, less):

| Key | Meaning |
|---|---|
| `Tab` / `Shift+Tab` | Next / previous pane. |
| `↑↓`, `PgUp` / `PgDn`, `Home` / `End` | Move in a list or menu (the Dashboard menu too). |
| `Enter` | Open / confirm. |
| `Esc` | Back / cancel; clears a search first. |
| `Space` | Mark. |
| `Shift+↑↓` | Extend a marked range. |
| `/` | Filter or search as you type. |
| `F1`, `?` | Help. |
| `1`–`9` | Jump to that numbered pane. |
| `[` `]` | Previous / next tab. |
| `q` | Quit (Dashboard only). |

- A screen's own actions are letters that are easy to remember and always shown on its key line.
- A test fails when a screen gives one of the shared keys another meaning.
- In "Shared key convention", "Module-specific actions use single letters" stays; the shared set above is added to it.

### D9. Logging

> **The fields, clip names and "logged" rule below are replaced by D39 (18 December 2026).** Clip numbers, Complete as a manual sign-off, pickers and the species list stay, as D39 restates them.

**Clip numbers and names**
- Each clip gets a fixed number in its mag at ingest, in manifest order (`clips.clip_number`, never changed or reused). Existing mags get numbers at migration.
- A clip that is not logged shows `Clip_014`. The camera file name is in the details line.
- A **logged** clip shows `<Content>_<Subject>_<ShotType>_<NNN>`: `Animal_Lion_Wide_014`, `Interview_John_Smith_Medium_003`, `Landscape_Mana_Pools_Drone_021`.
  - Content: the first content picked.
  - Subject: the first animal (Animal); the first person (Presenter, Interview, Voice_over); the location (Landscape, optional); none (BTS).
  - ShotType if set. Missing optional parts are dropped.
- The name is **worked out** from the fields and the number, and written into the mag card's `# logging` line as a snapshot.
- Search results and export lists put the mag display name in front: `2025_05_20_Lions_At_Home_FX6_Mag03_Animal_Lion_Wide_014`.

**What "logged" means**
- **A clip is logged** when it has a readable name: Content set, plus the subject that content needs (an Animal for Animal; a Person for Presenter, Interview or Voice_over). BTS and Landscape need no subject.
- The **logged count** (`4/11`) is logged clips over all clips.
- **Complete** (`c`, undo `v`) stays a manual sign-off on the mag, and is allowed only when every clip is logged.
- The markers, the counts, search filters and the CLI all use this one rule.

**Fields** (beside the locked ones: description, tags, rating, slow motion, technical note, shot type, camera operator, director / producer):

| Field | Kind |
|---|---|
| Content | Several allowed, order kept: Animal, Landscape, Presenter, Interview, Voice_over, BTS. |
| Animals | From the fixed species list only (`species.txt`). Several, order kept. A name not on the list is refused. |
| People | Typed; new names allowed; earlier names are offered (case-insensitive). Several, order kept. |
| Behaviour (optional) | Hunting, Feeding, Resting, Playing, Mating, Moving. |
| Location (optional) | From the locations list only (`locations.txt`, D37), the same list ingest uses; a name not on the list is refused. Empty means the mag's location. (Was: typed, learned values; changed 18 December 2026 to keep the database tight.) |
| Shot type | Gains Extreme_close, Drone, Timelapse, Macro, Tracking, POV beside Wide, Medium, Close, Aerial. |

**Pickers:** every picker field works the same way. When it gets focus a short list opens with the quick picks first; typing filters it, `↑↓` chooses, `Enter` picks. No digit keys (they stay the rating keys).

**`config/logging.conf`** (`format: magvault-logging/1`) holds the quick picks for content, animals, behaviour and shot type, in order. **`config/species.txt`** (`format: magvault-species/1`) is the fixed species list: shipped, spelled as in the SpeciesNet list, stored with `_` for spaces (`African_Wild_Dog`). Both are owned by the server, synced to clients, and reloaded by serve when they change. Removing a value never touches clips that use it.

**Schema** (same migration as D3): `clips.clip_number`, `clips.location`; `clip_content`, `clip_animals`, `clip_people` (with `position`), `clip_behaviour`; `logging_values` (learned People values with use counts; Location uses the list, D37). The mag card's `# logging` section gains the new columns (`magvault-magcard/2`).

### D10. Logging setup (admin)

> **D64, 26 December 2026:** no screen of its own. The lists are kept where they are used: Settings and the Project manager.

> **D39:** Type and Shot values are fixed in Magvault, so there are no quick-pick lists to edit. The panel keeps: the species catalogue additions, the people list, the locations list, and each project's expected species.

A panel in Settings, admin only:
- edit the quick-pick lists (content, animal quick picks, behaviour, shot type);
- search, add and remove species;
- learned People values: rename or merge one on every clip (`Jon` → `John`), or promote one to a quick pick;
- the locations list (D37): add, and retire a name (hidden from pickers; never renamed once a mag folder carries it);
- "most used values not in the quick picks".

Every change is a request to serve, which rewrites `logging.conf` or `species.txt`. Nobody has to edit them by hand (but they stay plain files).

### D10a. Command line names

The CLI keeps the convention it already has, which is the one `git`, `docker` and `apt` use: a plural noun, then a verb (`magvault encoder pause`, `magvault usb prepare`, `magvault projects …`), long options with `--`, `--yes` for no questions, `--help` on every command. A mag is named by its display name or its UUID.

| TUI action | Command |
|---|---|
| Move (`m`) | `magvault mags move <mag>… --to <project> [--from <project>]` |
| Copy to (`c`) | `magvault mags copy <mag>… --to <project>` |
| Remove (`x`) | `magvault mags remove <mag>… --from <project>` |
| Push to zmag (`z`) | `magvault mags push <mag>… --zmag <zmag>`, or `magvault projects push <project> --zmag <zmag>` |
| Quick and advanced search | `magvault search <words> [--camera <c>] [--project <p>] [--since <date>] [--until <date>] [--min-stars <n>] [--slow-motion] [--mags]` (`OR` / `AND` in the words; like `apt search`) |
| Logging setup | `magvault logging picks list\|add\|remove <kind> <value>`, `magvault logging species list\|add\|remove <name>`, `magvault logging values list\|rename <kind> <old> <new>` |
| Install | `magvault install [--adopt]` |

Every command sends the same request the TUI sends, and prints the same answer.

### D11. Export bins: folder names

> **Replaced by D35 (18 December 2026):** the admin types the folder name; the mag folders inside keep their names as ingested (`YYYYMMDD_<uuid>`), never renamed.

```text
bins/
  <export name>/                       # typed by the operator, as today
    exportcard.txt                     # magvault-exportcard/2
    exportcard.txt.backup
    <mag display name in the export's project>/
      magcard.txt                      # copied unchanged, a snapshot
      <original clip names + sidecars>
```

- Each mag folder in a bin is named with the mag's display name **in the export's project**, as it reads when the folder is made. **It is never renamed** after that (NLE projects link to these paths), even if the project is renamed later.
- The same mag exported under another project gets another folder, named in that project.
- Clip files and sidecars keep their original names. They are never renamed.
- The mag card is copied in unchanged, so the bin says where the footage came from.
- `exportcard.txt` `/2` gains a `bin_folder` column on each clip line. Magvault reads the export card; it never works out a mag from a folder name.
- If the folder name is already taken by another mag, the first six characters of its UUID are added. It never overwrites.

### D12. Editors

> **Moved out of Magvault on 18 December 2026 (D35)** to the Library sister project (`docs/project-scope-features.md` in `odofad/MagStudio`): browsing, searching, playing and clip lists for editors are its job. In Magvault, a client key ingests and syncs; it does not export.

- An editor is **another client key**, using the client's Library and Export bins. No login and no role system. Admin screens are server only, as today.
- On a client an editor browses, searches, plays 320p proxies, builds export lists, sees export status, and pulls finished bins (or requests a cold pull).

### D13. Workbees

Moved out of Magvault on 18 December 2026, with its design, to a sister project (`docs/project-scope-features.md` in `odofad/MagStudio`). Magvault's encoder stays local on the server. A sister's workers start from event files (D29) and return results only as import files (D31).

### D14. Transcripts

Moved out of Magvault on 18 December 2026, with its design, to a sister project (`docs/project-scope-features.md` in `odofad/MagStudio`). Magvault has no `transcripts` root, and its search does not find words spoken in a clip.

### D15. The database dataset

- `magvault.sqlite` lives alone on its own dataset (with its `-wal` and `-shm` files). `recordsize=16K`, `compression=lz4`.
- *Changed on 26 December 2026 (D62, gap 2): Magvault copies the database itself, every day and before each upgrade, and puts the copies on the zmags too. `magvault database restore` brings one back and lets the newer mag cards win; it takes the place of `reconcile --after-restore`. Snapshots of the dataset may still be taken beside this.*
- Backups are ZFS snapshots, taken by ZFS (a timer), not by Magvault.
- **Restore** is a rollback or clone of a snapshot, then `magvault reconcile --after-restore`. After a restore the database is older than the mag cards, so this mode lets a card that is newer than the database win (the normal rule is that the database wins). Without it, reconcile would overwrite newer logging with the older snapshot.

### D16. Dashboard blocks (server)

- **Snapshots of mags and proxies** (D36): the space they hold, amber when the pool runs low, with Free snapshot space.
- **Database:** schema version, file size, newest snapshot of the database dataset and its age, health (ok / locked / missing). Magvault does not take snapshots, so "snapshot failure" means "too old": amber when the newest is older than **2 hours**, red when older than **25 hours**. The install sets up a ZFS timer for the database dataset: hourly snapshots, 48 hourly and 30 daily kept (the database is small).
- **Mags:** total, online, cold, warm & cold.
- **ZFS:** each Magvault dataset with used / available, and problems (degraded pool, faulted drive, scrub errors, a dataset not mounted).
- All read only, from the database, `zfs list` and `zpool status`. Server only.

### D17. ZFS on the server

- All Magvault data on the server lives on ZFS datasets. Clients do not need ZFS.
- Roots may be on different pools. There is **no spill-over** in the program: growing a pool is ZFS's job (add drives), and zmags take the cold overflow.
- **Install** is a TUI screen, like the rest of Magvault: `magvault` on a server with no config opens it, and Settings (admin) reaches it later. `magvault install` does the same from the command line (coding rulebook §20). It:
  - creates a pool from raw drives with the zmag safeguards (drives chosen by serial, `/dev/disk/by-id` paths, drives SMART calls failing refused, the drive list typed back to confirm, sudo through the helper), or adopts an existing pool;
  - creates the datasets Magvault needs, or adopts existing ones (others on the pool are left alone);
  - writes `path.conf` and the pointer file;
  - adopts a moved pool (D19).
- serve refuses to start if a configured root is not a ZFS dataset, except with a test switch (`/etc/magvault/allow-non-zfs`, root owned, for the test suite).

### D18. Config and system files

- **On the system, as the OS expects** (D21): binaries, the helper, systemd units, the sudoers rule, `/etc/magvault` (the pointer file and the helper's own settings, root owned). The root helper only ever reads its settings from `/etc/magvault`.
- **On the config dataset:** everything else (`path.conf`, `magvault.conf`, profiles, `logging.conf`, `species.txt`).
- *Since D69 the pool keeps a record of its server in place of this copy.* **A copy of the system files** is kept in the pool (`system-backup/` on the config dataset) with a sha256 manifest and the numeric user and group IDs. It is refreshed whenever one of them changes. It is only read by `magvault install` when restoring.

### D19. Moving the pool to a new server

1. Install Ubuntu, add the PPA, install Magvault.
2. Import the pool, then `magvault install --adopt`: checks the system-file copy against its manifest, puts back what the package does not make, and **resets ownership** on the datasets where the new machine's IDs for `magvault`, `magvaultclient` and `magvault-spool` differ from the recorded ones.
3. Start serve.

No Magvault export or import step. ZFS checksums and snapshots carry the integrity.

### D20. Encryption

- ZFS native encryption is allowed on any dataset; Magvault does not manage its keys. An encrypted dataset must be unlocked before serve starts.
- Whole-disk encryption (LUKS) is the operator's choice when installing Ubuntu.
- Passwords belong to the OS. Magvault has no passwords of its own.

### D21. Packaging

- Magvault is installed from the owner's own package site, **`ppa.painteddog.tv`** (owner, 28 December 2026; before: a PPA on Launchpad), and follows the Debian / Ubuntu packaging rules:
  - binaries in `/usr/bin`, the helper in `/usr/lib/magvault/`, systemd units in the package, `/etc/magvault` for system settings;
  - users and groups made by the package's install script;
  - dependencies (rsync, ffmpeg, zfsutils-linux, smartmontools, …) from the OS package manager.
- The site builds from source with no network, with its own tool (`ppa-build`): that tool puts every Rust dependency into the source package (`cargo vendor`) and tells the build its commit. `debian/` is what the tool needs and nothing more: a version with a Debian revision (`0.1.0~alpha1-1`), and `debian/copyright` written in the build from the crates that are there. There is no second way to make the packages.
- Supported: Ubuntu 26.04 LTS (server or desktop). The site builds for 26.10 too.
- **Two parts of the site.** `experimental` gets what is on `dev`, built each night when `dev` moved; `main` is stable, and a version goes there by the owner's hand or with their yes. So:
  - a merge into `dev` raises the version in `debian/changelog`: the site never replaces a version it has;
  - only tested code reaches `dev`, never `dev2` straight to the site;
  - the install manual names the stable part only. The test server alone reads `experimental`, and takes a new build only when a test plan says so, so that the report names the build;
  - Magvault is not updated without a person: the upgrade screen (D68) goes with a new version. The manual says that a computer needs the internet for an update;
  - the site's signing key arrives with the first install, in one step that the manual gives;
  - packages hold no machine's name or address, and nothing from the tests. The computer where Magvault is developed has no key to the site.

### D22. Clients and Connections

Moved out of Magvault on 18 December 2026, with its design (client deploy and hardening, the WireGuard gateway, key rotation), to a sister project (`docs/project-scope-features.md` in `odofad/MagStudio`). It needs root on the server and every client, which Magvault's one sudo helper is not for. A client is still set up by hand (`docs/phase2.md`), and `magvault keys` takes its public key. The Key module's USB export still goes in Phase 10 (D27): `magvault keys generate --out` is the handover.

### D23. Everything is a file

If the database were lost tomorrow, nothing that cannot be worked out again may be lost with it. Every new feature says which row it is in.

| Data | Where | If the database is lost |
|---|---|---|
| Mags, manifests, logging, projects and numbers | mag folder (`magcard.txt` `/2`, ASC MHL) | rebuilt from the cards |
| Exports | `exportcard.txt` in each bin | rebuilt from the cards |
| Zmag copies | the manifest on each zmag | rebuilt when each zmag is seen again |
| Config, profiles, `logging.conf`, `species.txt` | config dataset | not affected |
| Clients, gateway config, system-file copy | config dataset | not affected |
| System users of Magvault's keys (D32, from Phase 10) | `users.txt` on the config dataset, and the system-file copy (D18) | not affected; adopt recreates the accounts with the same user IDs |
| Drives SMART calls failing | `failing-drives.txt` on the config dataset, and the database | not affected |
| Learned People values, use counts | database | counted again from the clips |
| The locations list (D37) | `locations.txt` on the config dataset | not affected |
| Job queues (encoder, copies) | database | queued again from what is missing |
| Who did what | daily log files | the logs are the record |
| Import files from outside tools (D31) | `imports/` folder, transient: deleted when applied or after 30 days | not affected; what was applied is logging (mag cards) |
| The catalogue and `share.txt` for other apps (D36) | `event_folder/readers/` and `library/`, rebuilt by serve | rebuilt from the new database |
| Events for outside scripts (D29) | `events/` files; pending ones in `event_outbox` | the files stay; events not yet written are lost |

### D24. Hard rules, on purpose

The fixed species list and "closed projects take no mags" are hard rules, not warnings. They keep the data consistent, so they come under "opinionated where it matters" (`docs/design-philosophy.md` §6), not "safety through process" (§9).

### D25. Fixed with this work (seen at `6562fcb`)

- The Dashboard menu moves with `↑↓` and opens with `Enter` (D8). Built 18 December 2026 (the server's; the client's already did).
- The Logging clip pane shows `clip <uuid>`; it shows the clip's readable name (D9).

### D26. Phases

Phase 4 closed on 16 December 2026 (its display fixes, its security review and the test server close-out). Then, each a working system with its own hardware test (`docs/design-philosophy.md` §10):

| Phase | Content |
|---|---|
| 7 | Card version guard (D3) on the server and every client. Many-to-many projects, Unassigned, mag numbers and names, 320p for every committed mag, `magvault-magcard/2` (D1–D5), Project manager right pane and `z` (D6). Ingest from 18 December 2026: location, camera and kind in the folder name, the locations list (D37, D40); the people list, camera operator and primary project at ingest (D39); the test mags wiped and the raw test cards ingested again. |
| 8a | The plumbing (split from Phase 8 on 18 December 2026): the event folder with inboxes and answers and `magvault-request/2` (D42); read access for other programs, the catalogue copies, reader keys and pull requests, snapshots of mags and proxies with Free snapshot space (D36); the basic Library (D35): whole-mag exports into a named folder with the verified copy, basic search, move / copy / remove / push to zmag (D7), the clip-list export and the client Library removed; Samba for exports only (D38). MagStudio's layout and event folder were locked on 22 December 2026 (MagStudio `a6951e9`). **Order** (owner, 22 December 2026): the basic Library (D35) and Samba (D38) first, as they need no event folder; then the inboxes (D42) and read access (D36). Exports go in one shared Samba share with a folder per program (MagStudio `docs/server-layout.md` §4, decided 22 December 2026). |
| 8 | Logging (after 8a, which it builds on): the absolutes (D39: fields, names, species catalogue, carry-forward, MagPlay), Logging setup (D10); the client dumps and logs, with the catalogue copy, proxy cache and claims (D41); imports into Logging (D31); shared keys (D8); soft lock. Needs the Logging mockup, MagPlay at its M4 and the species catalogue. |
| 8b | Pictures (D30, D40): photo files as media, RAW + JPEG pairs as one photo, one numbering with video, JPEG previews for every committed mag, photo fields with bursts and EXIF, photos shown with ratatui-image, photos exported with their mag (the Library filter moved out, D35). Tested on a real photo card. |
| 9 | ZFS on the server: the Install screen and `magvault install`, the database dataset and restore mode, system-file copy, adopt, dashboard blocks, packaging and the PPA (D15–D21). Profile updates (placed 16 December 2026). |
| 10 | One system user per key (D32), after a security review of its design. The Key module's USB export is removed. No per-owner export folders (D35). |

Clients and Connections (D22), workbees (D13), transcripts (D14) and the mouse-first desktop client were moved out to sister projects on 18 December 2026 (`docs/project-scope-features.md` in `odofad/MagStudio`); Phase 11 went with them. Remote zmag stations followed on 21 December 2026 (its §8), and Phase 12 with them.

Added 13 December 2026: event files for outside scripts (D29) were built alongside Phase 5. Imports into Logging (D31) come with or after Phase 8. Pictures (D30) are Phase 8b, their own phase after Phase 8 (decided 16 December 2026).

Phase 5 (remaining modules) carries on alongside. Phase 6 (polish) comes last.

### D27. Locked text to edit when the phase is built

Edited in this commit (each marked "from Phase N" where the code does not do it yet): "Ingest flow" steps 4 and 8, "Proxies", "Phase 2 decisions", "Export bins (locked)", "Dashboard", the Roadmap, "Open points", `docs/design-philosophy.md` (§6, §9, new §11).

Edited when the phase is built:
- Phase 7: the encoder profile note (the CPU example's `notes:` line under "Encoder profiles" and `share/encoders/default-320p.enc`: "Queued only after assignment to a real project"), "SQLite schema" (`projects`, `mags`), "Mag rules" (project link), "Mag card format", "Conflict handling", "Soft lock", "Assignment pull-back", "Temp project names", "Offline temp project", "Project manager — Phase 2", `.cam` schema (`short_name:`), `docs/formats.md`, `docs/glossary.md` (Project, Unassigned, display name), the mockups.
- Phase 8: "Library module", "Export bins (locked)", "exportcard.txt", "Export bins browser" (D35), "Logging module", the Phase 5 commands `magvault logging`, `exports` (whole mags, D35) and `mags` (Phase 8 adds subcommands: D10a; `mags pull` goes), "Logging fields (locked)", "Logging screen behaviour", "Logging on the mag card", "Shared key convention", "exportcard.txt", `docs/mockups/library.md`, `docs/mockups/logging.md`, `docs/tui-cli-parity.md` (a CLI command for every new action: move, copy to, remove from project, push to zmag, search, Logging setup).
- Phase 9: "Directory layout (locked)" (config dataset, `system-backup/`), "Implementation defaults", "Threat model" (install), `docs/architecture.md`.
- Phase 10: "User model", "Key module" (no USB export), `magvault keys` (the sudo step, `--producer` / `--admin` as groups, revoke locks the account, the label rules of D32), "Threat model" (S12 fixed by D32; the deploy and gateway rows go to the sister project), "Export bins (locked)" and "Export bins browser" (owner folders), "Sudo (no root)" (the admins group), `docs/design-philosophy.md` §5, `docs/architecture.md` (accounts), `docs/glossary.md`, every place the code names `magvaultclient` (29 today).
- With D31: "Logging module", "Logging screen behaviour", `docs/formats.md` (`magvault-import/1`).
- With D30: "Directory layout (locked)" (photo previews), "SQLite schema" (`clips.kind`), "Mag rules" (photos are media), "Proxies", "Library module", "Logging fields (locked)", "Media playback" (showing a picture), the `.cam` files (photo layouts), `docs/formats.md`.

### D28. Still open

- Nothing now. The species list was settled on 25 December 2026 (D61).

Settled on 12 December after the first lock: Install is a TUI screen with a CLI command (D17); the snapshot ages and the hourly timer (D16); the workbee lease (D13); the command names (D10a).

### D29. Event files: connectors for outside scripts (decided 2026-12-13)

At key points in its pipelines Magvault writes a small **event file**. Scripts of other parties (SpeciesNet on the CUDA machine, a message when a drive fails) watch the folder and run on their own. Magvault never runs a script, never waits for one, and never reads anything back from the events folder: the core stays within its own job (`docs/design-philosophy.md` §6), and a powerful outside script never touches Magvault.

- **Where:** `event_folder/events/` (D42), or on an install without an event folder the `events:` root in `path.conf`. Neither: no events. serve creates it 2750; the admin gives it the group `magvault-scripts` and puts a script's account in that group (the same group writes the imports folder, D31).
- **How:** the step records its event in the database **in the same transaction** where it can (table `event_outbox`, schema 5), so an event exists only for a step that is fully done. serve writes the pending events as files every 2 s and removes the rows. Recorded in the step's transaction, an event commits or fails with its step; recorded after a step (an encode or copy that has ended), a failure to record is a WARN and the step stands.
- **File:** `<UTC time>-<seq>-<event>.txt`, one per event, written atomically, mode 0640, format `magvault-event/1` (`docs/formats.md`). `seq` only grows. Files older than 30 days are deleted by serve.
- **Events now:** `mag-committed` (ingest or client upload in `mags/` and the database), `proxies-done` (an encode job done), `mag-logged` (a mag signed off Complete), `zmag-copy-done` (copied and verified), `mag-pulled` (a cold mag is online again, D36), `export-started` (an export started, its cold pulls queued), `problem` (`kind:` `encode-failed`, `copy-failed`, `integrity`, `drive-failing`, `path-down`).
- **Later:** `mag-projects-changed` (Phase 7), `export-done` (when media are copied into bins). A sister project's workers may turn events into jobs (D13 moved out).
- **What comes back** comes only through the imports folder (D31), applied by a person in Logging.
- **Read access** for a script that reads the mags: D36 (proposed 18 December 2026) gives it a read-only ACL through the group `magvault-readers`. Was open: mag files are group-writable for the spool group (`fe4ff51`), so that group is never a script's.
- D23 gains the row "Events".

### D30. Pictures (owner's plan 2026-12-13, fitted to D5, D9, D24 and D29)

**Photos are mags.**
- A photo card is ingested like a video card: one card is one mag folder (`YYYYMMDD_<uuid>`), the originals stay exactly as they were on the card, and the card is copied, hashed and written to ASC MHL as today.
- Photos and video from the same card live in the same mag. There is no separate photo store; the mag is the unit.
- Ingest counts photo files (JPEG, HEIF; RAW such as `.ARW`, `.CR3`, `.NEF`, `.DNG`) as **media**, read with exiftool (OS package) where video is read with ffprobe. Today they are kept and verified as "other" files, with no number, preview or logging.
- Every item, video clip or photo, gets its fixed number in the mag (D9), in manifest order, in one sequence. `clips` gains `kind` (`video` / `photo`); the magcard records it (`magvault-magcard/2`, D3).

**Previews.**
- A small JPEG preview for every photo, made by the same encoder job as the mag's 320p video proxies. Like the 320p (D5), it is made for **every committed mag**, not only for mags in a real project.
- From a RAW file, the preview the camera embedded is used where there is one (no decoding); a JPEG or HEIF is scaled down.
- It lives under the proxies tree at the original's relative path (`<name>.jpg`, as video proxies are `<name>.mp4`). The original is never touched.

**Logging.**
- The same screen for photos and video; the fields shown depend on the item's kind. Photos take the same tags, rating, notes and D9 fields; the slow-motion tick is video-only.
- Animals, from SpeciesNet or by hand, go in the **Animals field from the fixed species list** (D9, D24), not in free tags.

**Library.** (D35: the filter, previews and players are the Library sister project's. In Magvault a photo is part of its mag, so it is exported with the mag.)
- One clips list per mag, with a filter on the clips pane: All / Video / Photos (default All). The filter is only a view.
- Selecting a photo shows its preview; selecting a video plays its 320p. Export lists can mix photos and video.

**Scripts (replaces the post-encode hook in the owner's draft).** D29 covers it: `proxies-done` comes after the mag's video proxies **and** photo previews are made, with the mag and proxies paths. A script outside Magvault (SpeciesNet on the CUDA machine) reacts to it; it decides from the event's `project_kind` / project whether it wants the mag. Magvault runs no script and has no script path setting. Its answers come back only as an import file (D31), which a person applies in Logging, within the species list.

**Not changing:** the mag folder layout, hashing and ASC MHL, field backup sets, the gate rules, the database as the index with the files the source of truth.

**Settled by D40** (18 December 2026): the preview size, RAW and JPEG pairs, a photo's names and fields, and how photos are shown. Phase: 8b, its own phase after Phase 8 (decided 16 December 2026).

### D31. Imports: outside data into Logging (decided 2026-12-13)

The way back in for outside tools (SpeciesNet, WorkerBee, anything), the mirror of D29's events. An outside tool keeps its own database; Magvault never opens it. To offer its results, the tool writes an **import file** in a strict format. A person applies it in Logging, into the fields Magvault already has, and the file is then deleted. Magvault keeps no index of outside data, so searches never wade through machine tags.

**The folder.** `event_folder/imports/` (D42; no event folder, no imports). serve creates it 3770 (sticky, group `magvault-scripts`): a script writes its own files and cannot touch another's. Writers write a dot-named temp file and rename it; dot files are ignored.

**The file** (`magvault-import/1`). Name `<source>--<mag folder>.txt`; a newer file of the same source and mag replaces the older. Anything that breaks the syntax refuses the **whole file**: nothing of it is applied.
- Header, in this order, each once: `format: magvault-import/1`, `source: <name>` (`[a-z0-9-]`, 1–32, and the same as in the file name), `mag: <mag folder>` (the same as in the file name; the mag must exist), `created: <UTC ISO time>`.
- Then one item per line, exactly four tab-separated columns: `<path in the mag>` `<field>` `<value>` `<confidence>`.
  - Path: a media file in that mag's manifest, as written there.
  - Field, only what the database holds: `animal` (a name from the species catalogue, D24). (D39: `behaviour` and `tag` are no longer Magvault fields; they go to the Library sister project.)
  - Value: one value, no control characters, within the field's length limit.
  - Confidence: `0.00`–`1.00`, or `-`.
- Limits: 1 MiB per file; no line over 1 KiB; at most 20 values per item. Only plain files (no links, one hard link), read the way serve reads requests.
- serve checks each new file once. A refused file is renamed `.refused` with the first reason in the daily log (WARN); a good one is listed, with its counts, where the Logging screen can read it (the screen never reads the imports folder itself).

**Applying it** (Logging, server).
- A mag with an import says so: `Import: speciesnet · 143 values for 37 items`. A key (to be chosen with D8) opens a preview: per item, what would be **added**, a minimum confidence (default 0.80), and items to leave out.
- Apply is one Logging request, all or nothing. It carries the file's SHA-256: if the file changed after the preview, serve refuses and the preview is shown again. serve checks every value again.
- Values are only **added**, never replacing or removing what a person logged; a value already there is skipped. Animals keep the species-list rule. The log and the clip's history say `by <operator> (import speciesnet)`. What is applied is ordinary logging: it counts towards "logged" (D9) and goes on the mag card.
- Then the file is deleted. Files not applied are deleted after 30 days, refused ones too.

**When:** with or after Phase 8, which brings the Animals and Behaviour fields (D9). Client Logging does not apply imports (server only).

### D32. One system user per key (decided 2026-12-13; built in Phase 10)

Replaces the shared `magvaultclient` account on the server and the separate `magvault-producer` account. Every person who connects is an ordinary system user that Magvault creates, so each has their own home, their own exports and remembered preferences, and a compromised session reaches one account, not every client's. Magvault still has no user database: the system user is the account (`docs/design-philosophy.md` §5).

**Accounts**
- Adding a key (Key module, or `magvault keys add`) creates the user `mg_<label>`: `mg_john`, `mg_field1`. The prefix keeps it clear of other accounts on the server (a personal `john`) and marks it as Magvault's. The label is cleaned to the Linux rules (lowercase letters, digits, `_`, `-`; at most 32 characters with the prefix): "John Smith" becomes `mg_john_smith`.
- The name is fixed when the account is made and **never used for another person**: a revoked user's home, files and exports stay theirs, so a second John is `mg_john2`. The label is the person's name in Magvault: in the account's description, the client file and every log line.
- The user ID comes from a fixed range kept for Magvault. Every account is listed in `<config>/users.txt` (`magvault-users/1`: name, user ID, label, groups, active or locked, key fingerprint), which is part of the system-file copy (D18). Moving the pool (D19): adopt recreates each account with the **same user ID** before the pool is used, so file ownership in mags, homes and bins stays right.
- Accounts are created, locked and given their groups only through the root helper (new verbs, sudo password, every argument checked by the helper: the name pattern, the ID range, a fixed shell and home).
- **Homes:** a `homes` dataset with one child dataset per person (`homes/mg_john`), mode 2750: the person writes, serve (group `magvault`) reads. Preferences and draft export lists live there.
- **Revoke:** the account is locked, its key removed and its sessions ended; the home is kept.

**Flags are Unix groups** (set in the Key module), **independent**: a person has neither, one or both.
- **Producer:** group `magvault-producers`. Projects: the Project manager, creating real projects, requirements, approving and merging temps, closing and reopening; in the Library, moving, copying and removing mags between projects (`m`, `c`, `u`, D7). The database is readable by this group.
- **Administrator:** group `magvault-admins`. The system and everything destructive: the Zmag manager (create, import, eject, forget, evict to cold, clearing the recycle bin, drive replace, destroying snapshots), purging a mag, pushing to a zmag (`z`, D7), Settings, the Key module, the Profile Editor and clearing a soft lock. An administrator is **not** a producer unless given both flags.
- Neither flag: a client key (ingest, sync, Library, Logging through the gate).
- The admin-only request spool (S2) becomes `.admin/`, writable by `magvault-admins` and sticky (so no admin moves another's request); admin-only actions are still taken only from there. serve keeps running as `magvault`, the first administrator.

**Logging in**
- sshd maps the key to the user: the key is served only for that user. SSH login is **key only** (no password login).
- The forced command follows the groups: a client key runs `magvault gate`. A producer or administrator key runs `magvault` and nothing else: with no command the TUI opens (`ssh -t`), with one it runs that Magvault CLI command (`ssh server magvault encoder status`). Magvault parses the command itself; no shell is started. Each screen and command checks the person's groups; one they lack is not shown, and serve refuses its request.
- **sudo:** an administrator account also has a password, used **only** by sudo for the root helper (`%magvault-admins ALL=(root) /usr/lib/magvault/magvault-helper`, password every time). It never logs in over SSH.

**Exports**
- Exports: dropped by D35 (only the admin exports, into `bins/<folder name>/`, so there are no owner folders). Was: exports in the owner's folder, `bins/<owner label>/<export>/`, read-only to others (S12).
- Exports made before Phase 10 move to the folder of the label that made them (`created_by`), or the admin's when that is not a key.

**Not changing:** the gate still limits a client key to its verbs; clients never write directly into `mags/`; keys are still served by `AuthorizedKeysCommand` from the Magvault-managed file; field sets, hashing and the request model.

**Before building:** a security review of this design (D26). The sshd changes are made only on the owner's go. On a client machine, the local account for Magvault (made by hand, or by the Clients and Connections sister project) gets its own name, so the two are never confused.

**Open:** the user ID range; how a person's preferences are chosen and shown (which settings follow the person).

Revised the same day (owner): names `mg_<label>` instead of `maguser_NN`; producer and administrator independent, the administrator holding the zmags and the destructive work.

### D33. Zmags: any drive count with true parity (decided 2026-12-13)

Replaces "a set of 4 drives in ZFS RAIDZ1". A zmag may have 2 to 12 drives, as long as it survives the loss of **any one** drive.

- **One parity group (vdev) only.** No stripes, no single drive, no pool of several groups, no cache, log or special devices: a zmag travels as one set and is imported elsewhere, so it stays simple.
- **Layouts by drive count:**

| Drives | Layouts offered | Survives the loss of | Usable |
|---|---|---|---|
| 2 | mirror | 1 drive | 1 drive |
| 3 | raidz1, 3-way mirror | 1 (mirror: 2) | 2 drives (mirror: 1) |
| 4–6 | raidz1, raidz2 | 1 or 2 | N−1 or N−2 drives |
| 7–12 | raidz2, raidz3 | 2 or 3 | N−2 or N−3 drives |

- Above 6 drives raidz1 is not offered: rebuilding a wide raidz1 of large drives takes long enough for a second failure to be a real risk (`docs/design-philosophy.md` §6, opinionated on purpose).
- **Create:** the operator marks 2 to 12 drives; the confirm pane shows the layouts allowed for that count, each with its usable size and how many drives it can lose. The default: a mirror of 2, raidz1 of 3 to 6, raidz2 from 7 (owner, 28 December 2026: rather 4 drives in raidz1 and a second set than two-drive parity; until then raidz2 from 4) (`l` chooses another; marking a drive goes back to the default). Usable size is worked out from the smallest drive, as today.
- **The helper** takes the layout and the drives and checks the count against this table itself (`src/shared/zmag_rules.rs`, compiled into both binaries), as it checks every other argument.
- **Unchanged:** the fixed and safe properties, the safe import ("Local operation"), the multipath and SMART-failing checks, drive replace, and the evict rule: a mag goes cold only with complete copies on two different zmags. A zmag's own parity is against a dead drive; the two-zmag rule is against a lost zmag.
- Existing 4-drive raidz1 zmags stay valid as they are.
- **When:** built before Phase 4 closes, so its last hardware check covers it: the test server's two spare disks as a 2-drive mirror zmag (create, eject, import, a one-mag copy), on top of or instead of four spares.
- Built 13 December 2026: the shared rules (`ZLayout`, `layouts_for`), the helper's `zmag-create <name> <role> <layout> <disk>…`, the create screen, and the texts above, the glossary, the architecture, the README and the mockup.

### D34. The health file: Magvault's state for outside monitors (decided 2026-12-18)

Agreed with the Vitalstatistix (stix) team on 18 December 2026. The stix side is locked as "Stix app health specification", `docs/app-health.md` in `odofad/Vitalstatistix` (commit `7e05177`); the correspondence is `stix-reply-app-checks.md` in `odofad/database`. It replaces the dropped telemetry file for the one thing a monitor needs from Magvault: is anything wrong right now.

- **The file.** serve rewrites `/run/magvault/health` every 60 seconds, atomically (write, then rename), even when nothing changed: its modification time is how a reader knows serve is alive. Format `app-health/1`, owned by stix and shared by every app it watches (an outside format in `docs/formats.md`, not a `magvault-*` one): the first line `format: app-health/1`, then `at:` (UTC, for people), `state: ok|problem`, then at most 5 `problem:` lines, most serious first. Mode 0644; it names mags, zmags and drive serials, nothing secret.
- **The folder.** serve's systemd unit creates `/run/magvault` (`RuntimeDirectory=magvault`, `RuntimeDirectoryMode=0755`), so others can pass through to the file, and it goes when serve stops: a missing file reads as not updating.
- **One judge.** serve decides what is a problem, from what it already sends as `problem` events (D29): not accepting commits, a failed encode or zmag copy, an integrity error, a zmag pool not ONLINE, a drive marked failing, a missing root. A problem lasts while it is true; a failed copy lasts until it is retried, a failed encode too, or for 7 days (changed 26 December 2026, D62: a warning about a mag's safety never goes away by itself).
- **Lines.** Plain ASCII, at most 120 characters, the broken thing first, and the same problem prints the same line on every run: no times, counts or percentages (stix matches problems by their text and turns any non-ASCII byte into `?`). For example `serve not accepting commits`, `zmag-02 drive 314AKTRKFWCC failing`, `encode of 20261127_f695903c failed`. Writing the file adds nothing to Magvault's logs.
- **Readers, all from this one file:**
  - `magvault status --check`: the problem lines, exit 0 (ok), 1 (problems) or 2 (unreadable). A file missing or older than 5 minutes gives `serve not running` and exit 1.
  - a read-only gate request `health`, which prints the file, and the same 5-minute rule, to a client or another machine's key.
  - stix, through the registration `/etc/stix/apps.d/magvault` (root, mode 644): `health=/run/magvault/health` and `max_age_minutes=5`. Stix reads the file as `nobody` and runs nothing of Magvault. A missing or stale file shows in stix as `MAGVAULT <host> not updating` within about 15 minutes (5 minutes plus up to one 10-minute collector cycle); that catches a hung serve, which a failed-unit check cannot. Magvault's own readers say `serve not running` for the same case, on purpose.
- **Not a telemetry file:** no numbers and no history. Machine health over time stays stix's.
- **Built** on 18 December 2026 (`src/health.rs`, before the Phase 5 test server run finished, on the owner's go): the file, `magvault status --check`, the gate's `health`, a Health row on the dashboard, and D38's check that no archive dataset is shared. Integrity problems are known to serve only as `problem` events, so it remembers them, in the database since 26 December 2026, until the mag is found right again. Setup lines: `docs/formats.md` "The health file".
- **When (as planned):** a small item before Phase 7, after the Phase 5 test server test. The registration is installed by hand on the test server for the first trial (once stix's collector step, between its phases 3 and 4, is built), and shipped by Magvault's package from Phase 9. First trial: a healthy Magvault gives `app_magvault=ok`; a failed copy gives its record; stopping serve gives `not updating` within 15 minutes; starting it again clears it.

### D35. The basic Library (decided 2026-12-18)

The owner's decision on 18 December 2026: Magvault's Library becomes a simple file manager for whole mags. Finding and watching footage, clip lists and editors go to a Library sister project that ties in with Magvault (`docs/project-scope-features.md` in `odofad/MagStudio`, which holds the moved designs).

**What the Library is**
- **Browse:** projects (Unassigned first, then open, then closed) → a project's mags, with each mag's state (warm, cold, warm & cold, pulling), camera, shoot day, FPS and logged count. A mag's clips are listed read-only.
- **Basic search:** a word (or several, ANDed) matched against what Logging holds (description, tags, technical note, people, animals, location, shot type: the D9 fields as they are built) and the mag's name, camera and project. The results are **mags**, each with its project and how many of its clips matched. Nothing beyond what was logged.
- **Move, copy to, remove from a project, push to zmag:** as D7 has them (`m`, `c`, `u`, `z`), admin only, one request each.
- **No playback** and no clip-level selection.

**Export: whole mags, as ingested, by the admin**
- The admin exports one mag, or every mag of a project, into a folder they name: `<bins>/<folder name>/<mag folder>/`. Magvault suggests the project's name for a project export; the name follows the existing rule for export names.
- Each mag folder is copied **unchanged**: its media, sidecars, `magcard.txt` and the ASC MHL, under its name as ingested (`YYYYMMDD_<uuid>`), never renamed. No proxies.
- Exporting more mags into an existing folder adds them; a mag already there is skipped if it still checks out against its MHL, otherwise copied again (people may delete from the drop folder, D38).
- An export is copied into a hidden `<bins>/.exporting-<folder name>/` and renamed into place when every mag is verified, so the Samba share only ever shows complete exports. Adding mags to an existing export copies each into a hidden `.exporting-<mag folder>` inside it, then renames it.
- **Verified like every copy:** each file is hashed against the mag's MHL; a mag counts as exported only when every file matches (design philosophy §3). A cold mag is pulled back from its zmag first, as today (cold-pull request, the Zmag manager's copy).
- **The copy** is a block clone (`cp --reflink`, OpenZFS block cloning) when `bins` and `mags` are on the same pool: seconds, no extra space, still a separate copy an editor can change without touching the original. Otherwise a full copy. Never a hard link or a symlink.
- **Who:** the admin (whoever has the server's admin account), from the Library or `magvault exports`. Clients and producers do not export; the gate no longer takes export requests.
- `exportcard.txt` (`magvault-exportcard/2`) lists the folder's mags and their copy state; the Export bins screen and `magvault bins` show it read-only. `export-started` stays an event; `export-done` comes when the last mag is in (D29).

**What goes**
- The clip-list export (export cards with clip lines and in/out points, `export-add` per clip, `magvault exports add <export> <mag> <clip>`), and the export requests through the gate.
- The client Library (browse through the gate, the 320p proxy cache and `p` pull, `magvault mags pull`, offline export lists).
- Playback (mpv), the advanced search form, the two tabs, the photo filter, editors (D12).
- D11's display-name bin folders and D32's per-owner export folders.
- These designs move to the Library sister project, which reads Magvault's files and events, and the published catalogue (D36, D41). (The gate's read-only `library-*` answers went on 28 December 2026: they opened the database for the clients' account, and the catalogue holds the same.)

**What stays for outside programs:** the 320p proxies (and photo previews, D30) are still made for every committed mag and kept in `proxies/`, for the sister project and other tools to read.

**Existing exports:** the clip-list exports made in tests on the test server and the alpha server are cleared when this is built (there are no production exports yet): their bins folders by hand, their rows by the schema migration.

**When:** Phase 8a (owner, 22 December 2026: with D38, before the event folder). Until a step is built, the built Library stays as it is.

**Build steps** (Phase 8a, written 22 December 2026 from the code as it is; each step is a working system, the fast suite and the full suite pass after each):
0. **What goes, first** (moved ahead on 22 December 2026, so the steps below change less): the client Library (its screen, `p` pull and `magvault mags pull`, its export requests). The gate refuses export requests and queues the refusal for the server log; `magvault exports` is the server's only. A client keeps `magvault mags` and `mags show`, read-only, through the gate's `library-*` verbs. The gate's read-only proxy download and the client's `proxy_cache` setting stay: Phase 8's client proxy cache (D41) uses them.
1. **Exports are whole mags.** *Built 22 December 2026.* Schema 11: `export_mags` (export, mag, state `queued` / `pulling` / `copying` / `done` / `failed`, error, bytes, times) replaces `export_clips`, whose rows the upgrade drops with their exports (D35, "Existing exports"; their bins folders are cleared by hand). `export-create` keeps its fields (the project is optional: a single mag's export has none); `export-add` takes a `mag:` instead of a `clip:` and queues that mag's copy (a cold mag: its cold-pull request, state `pulling`); `export-start` goes. Admin only (`Group::Library` joins the admin's actions); the gate refuses export requests. `exportcard.txt` becomes `magvault-exportcard/2`: the folder's mags with their state; the gate's `library-export` answer `/2`. `export-started` is one event per mag added. `magvault exports add <export> <mag>…` or `--all`; the Library's `a` adds the selected mag (its screen changes in step 3).
2. **The export copy.** *Built 22 December 2026.* serve's export worker (`library::export`, its own thread; `serve --once` copies the queue after its pass) takes one queued mag at a time. A cold mag is pulled back first (the cold-pull request, as today); a queued mag that went cold gets its pull, and one whose pull ended without it (failed or cancelled) fails, to be added again. A warm one is copied file by file into a hidden `.exporting-…` folder with `std::fs::copy`, which is a block clone where OpenZFS allows it (`copy_file_range`, OpenZFS 2.2+) and a full copy otherwise; never a link. A new export is hidden from its creation (`<bins>/.exporting-<name>/`, its card in it) and its mags are built inside it; once every mag on it checks out the export is renamed to `<bins>/<name>/`. A mag whose copy failed is added again with `export-add` (its copy queued once more). A mag added to an export already shown is built in `<bins>/<name>/.exporting-<mag folder>/`. Every file is checked against the mag's stored SHA-256 (`files`, the hashes of its MHL, as a zmag copy is), then the folder is renamed into place. A mag already in the folder that still checks out is skipped; one that does not is copied again. Files 0640 (the source's time kept), folders 0770, so the bins folder's default ACL entry for `magvault-bins` (set by init in step 5) gives that group read and delete (D38). A copy cut short by serve stopping is queued again at the next start. Events `export-started` (at the add) and `export-done` (when the last mag is in, D29); a failed copy is a `problem` event (`copy-failed`). `magvault exports` (list, `show`, `new <name> --project …`, `add`) on the server. An export always has the project it was made from (Unassigned for an unassigned mag), so `e` on one mag needs no `--mag` form.
3. **The Library screen, basic.** *Built 22 December 2026:* browsing, `e`, `E`, `/` (`magvault mags search` on the server), and `m`, `c`, `u` as the requests `mag-move`, `mag-copy`, `mag-remove` (`magvault mags move|copy|remove`; a move out of a mag's primary project makes the target its primary, as a merge does). `z` sends the whole project through the Project manager's popup; marking several mags (D7's `Space`) is not built (the Details pane in place of the Player; `export-add` of a mag already on the export queues it again once done or failed, and answers without a change while it waits). Projects (Unassigned, open, closed) → mags (state, camera, shoot day, FPS, logged count) → clips read-only, with the Player pane as details. `e` exports the selected mag, `E` every mag of the project (a name prompt that offers the project's name); `m`, `c`, `u` and `z` with the project popup (D7), admin only; `/` the basic search (words ANDed over the logged fields and the mag's name, camera and project; results are mags with their count of matching clips). The export list pane and `a` go.
4. **What else goes.** *Built 22 December 2026.* The clip-list remnants in the CLI, serve's client Library spool and the docs. serve read a client key's `library/` folder and applied what it found there without the admin check (the gate refused export requests, but a key's upload (`rrsync -wo`) could put a request file there): that queue is gone, and a `library/` folder in a client's spool is never read. The gate's read-only `library-*` answers stay for the Library sister project.
5. **Export bins and Samba (D38).** *Built 22 December 2026:* an export being built is listed (dim, `hidden until every mag is in`); `magvault bins grant` makes the group `magvault-bins` when run as root (Phase 9's install will) and otherwise says to make it with `sudo groupadd`, then sets `group:magvault-bins:rwx` and its default entry on `bins` with `setfacl`. After the Phase 8a Library test (22 December 2026, finding 9) it grants the exports already there too (folders `rwx` with the default entry, files read), and exits with an error saying what to do when the group, the tool or ACLs are missing. Not in `magvault init`: init's output would depend on the machine. `docs/sop/samba-exports.md` describes the family's one share. The removed / changed states of D38 (an export or mag deleted from the share) were built on 25 December 2026. The Export bins screen and `magvault bins` read-only, with each export's mags and their state. `magvault init` (and Phase 9's install) makes the group `magvault-bins` and sets the bins folder's ACL. `docs/sop/samba-exports.md` matches the family's one share (MagStudio `docs/server-layout.md` §4).
6. **Hardware test on the test server** (`docs/tests/plans/phase8a-library-serval-20261223.md`, written 22 December 2026; run 22 December, PASS with 12 findings, all fixed the same day: the Details pane follows an export on its way and lists every project a mag is in, search results drive Clips and Details, one rate order, the producer's keys hidden, three texts cut at 120x36, an old `/1` card named, a mag only re-checked logs `checking` and writes no event, `exportcard.txt` 0640, the worker's start line, and `bins grant` above), then the Phase 8a plan's next part (D42, D36). The fixes retest (`docs/tests/plans/phase8a-fixes-serval-20261223.md`, run 22 December, PASS, 7 findings) led to: `bins grant` giving files `r--` and 0640 (its `rX` had given `r-x`, 0650) and skipping folders without an export card it reads; the state `checking` (schema 12) while a mag there already is checked; the Library reading again with every refresh (an export made in another TUI shows); Unassigned listed last among a mag's projects; no mag shown when a search finds nothing; the old-card line wrapped in Export bins. The second retest (`docs/tests/plans/phase8a-fixes2-serval-20261223.md`, 23 December, PASS, nothing skipped) found one more: files copied after a grant inherited the group's `rwx`, held to read only by the mask alone; the worker and the card now set the group's entry to `r--` where the folder has the default entry.

**Player for Logging:** MagPlay (D39), not the Library's playback.

### D36. Read access for other apps (2026-12-18; parts decided)

The owner's request on 18 December 2026: other apps may read the database, the archives and the proxies, through files and safely, and only Magvault writes. The full specification is `docs/app-access.md`. In short:

- **Readers** are apps under their own system account in the group `magvault-readers`, added by the admin (the Access screen, `magvault readers`, the helper with the sudo password). The helper refuses root, serve's account, client accounts and any account in a group that writes.
- **Read-only by the kernel:** a POSIX ACL `group:magvault-readers:r-x` (and a default entry) on `mags/`, `proxies/` and `bins/` (ZFS `acltype=posixacl`). `.incoming`, `db/`, config, logs and a mag's `.magvault/` carry an entry that gives readers nothing.
- **The database is read as a catalogue**, never live: serve publishes `event_folder/readers/catalogue-1.sqlite` (schema `magvault-catalogue/1`: projects, mags, files with SHA-256, clips and logging, proxies, copies, exports), rebuilt within 10 s of a change (SQLite's `data_version` says one happened, D46) and replaced atomically. Readers open it `mode=ro&immutable=1`, so they take no locks. `share.txt` (`magvault-share/1`) says where everything is.
- **Copying** a mag is pointing at its folder and copying; verify against the SHA-256; a block clone on the same pool where ZFS allows. Media, sidecars and the MHL never change after commit; `magcard.txt` and proxies are replaced only atomically.
- Results come back only as imports (D31).
- **Snapshots** (owner, 18 December 2026): daily snapshots of `mags` and `proxies`, 7 kept, by the install's timer. The dashboard shows the space they hold; **Free snapshot space** (admin, with the sudo password; `magvault snapshots clear`) shows what each choice frees, then destroys only `magvault-auto-…` snapshots of those two datasets, never the database's. Never automatic. Details in `docs/app-access.md` §9.
- **Apps on another machine** (owner, 18 December 2026): read-only rsync over SSH with **reader keys**, in the Keys module, on one shared account `magvaultreader` (one account per key from Phase 10, D32). Per key: the folders it may read (catalogue, mags, proxies, exports, events), whether it may send imports and pull requests (both off by default), one transfer at a time, and an optional bandwidth cap. Never Samba or NFS (D38). The `Match User magvaultreader` block in sshd is made only on the owner's go. Phase 8. `docs/app-access.md` §10a.
- **Pull requests** (owner, 18 December 2026): an app with the right may ask for a cold mag to be pulled back. The request is a `mag-pull` request in the app's own folder in the inbox (D42; the first plan had a folder `requests/` and a format of its own). serve checks it (cold mag, the right, at most 20 waiting per asker, room on the pool) and queues it like an export's cold pulls; the Zmag manager and dashboard say which zmag to dock; the admin can cancel; requests expire after 7 days; the event `mag-pulled` (new, D29) tells the asker. `docs/app-access.md` §10b.
- **Sealing mags at commit** (owner, 22 December 2026): serve moves each upload into a mag folder it owns (`docs/app-access.md` §10, option c). At commit serve makes `mags/<folder>/` as its own account, moves the uploaded camera folders and files into it with `rename` and removes the empty upload folder; the upload account cannot enter the new folder. No root, no password, no second write. Mags already uploaded get the same move once, by serve. Not the no-password helper verb (a), not a copy (b).
- **Names of people** (owner, 23 December 2026): a new reader gets the mags, the proxies, the exports and the general catalogue. The fuller catalogue is a yes of its own for each program (group `magvault-library`). The names in a mag's `magcard.txt` are open to every reader: the card is part of the mag.
- **When:** Phase 8a, after D35 and D42.

**Build steps** (23 December 2026, from the code as it is):
1. **The catalogue and `share.txt`.** *Built 23 December 2026.* In `event_folder/readers/` (general) and `event_folder/library/` (fuller): D42 and MagStudio's event folder came after this section and replace its `share:` root. A server without an event folder publishes none. It holds what the database holds now; D39's logging fields, the species tables, claims and photos are added within `/1` with the features that fill them.
2. **Sealing at commit** (option c), and once for the mags already uploaded. *Built 23 December 2026.* serve seals an upload before it checks it, so what is checked is what is committed. A mag pulled back from a zmag is sealed too: it got the upload group before.
   - Hardware test of steps 1 and 2 on the test server, 23 December 2026: passed, no step failed, 8 findings (`docs/tests/phase8a-readaccess1-serval-a8159dc-20261223.md` on its branch). Fixed the same day; the readers' groups (finding 4) come with step 3. One mag to a zmag from the Library waits for D7's marks; `magvault zmags copy` does it.
3. **Readers on this machine:** the group's ACL on mags, proxies and exports, `magvault readers`, Settings → Apps with read access, the helper's verbs. *Built 23 December 2026.* The helper sets the entries itself (no `setfacl`), below open folders, following no link. What readers must not enter gets an entry that gives nothing, since a folder's mode may let everyone in: a fresh install's `db/` did. `magcard.txt` stays readable with the mag, and it holds names (`docs/app-access.md` §3). A `magvault-readers` account in the system-file copy waits for D18. *Tested on the test server 23 December 2026 (2be32cc): access held everywhere; the findings were wording and screens, and `logs/`, which any account could read. serve now closes it at its start (2750, the database folder's group).*
4. **Snapshots** of mags and proxies, and Free snapshot space. *Built 23 December 2026.* The install is Phase 9, so the timer is set up from the Dashboard (`f`, then `s`) or with `magvault snapshots setup`; the install will run the same helper verb. The helper writes `/etc/magvault/snapshots.conf` (the datasets, root's alone) and the two systemd units (`share/systemd/`), and takes the first snapshots. The nightly run and the clean-up touch only what that file names. The choices are older than 3 days, older than 1 day, and all; the command takes any number of days. The database's hourly snapshots (D16) stay with the install. *Tested on the test server 23 December 2026 (6c5fe20), destructively: a mag deleted, a file damaged, mags cleared and pulled back, serve killed five times, a full disk. No mag was lost and no snapshot of others went. 21 findings, fixed the same day. The worst: an export cut off by full bins was marked done.*
5. **Reader keys** for apps on another machine. The sshd block only on the owner's go. *Built 23 December 2026:* `docs/app-access.md` §10a says what was made of it. Tested on the test server on 23 December 2026 with an sshd of its own (report of `2638d60`); what it found was fixed on 24 December. The owner decided on 24 December 2026: the block goes into the test server's own sshd; tested there the same day (`61c51dd`: 38 steps, all passed; 19 findings, fixed the same day); the alpha server gets it when a program on another machine is ready to use it. Choices made while building: one account whose events access is an entry of its own (it joins no group that writes); everything a key may do is on its line for sshd; a label or a key is never both a client's and a reader's; the names of people need a yes for the account and one for the key.
6. **Pull requests** and the event `mag-pulled`. *Built 24 December 2026, tested on the test server the same day (b1b6f1a):* `docs/app-access.md` §10b says what was made of it. Choices made while building: a local program's right is its own folder in the inbox, which only the root helper can make, so there is no list to keep in step; a program may send `mag-pull` and nothing else; asking twice for one mag is one request; every mag a pull brings back writes the event, whoever asked; the admin's cancel works on an export's pull too, and the export's mag is then marked failed.

### D37. Location and camera in the mag folder name (decided 2026-12-18)

The owner's decision on 18 December 2026: the mag folder name carries more readable parts, and only parts that are fixed and correct at ingest, with no exceptions.

- **The name:** `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<mag-uuid>`, e.g. `20250520_Maasai-Mara_FX6_video_4f1c9a2e-…`. `<Kind>` is `video`, `photo` or `mixed`, decided by Magvault from the card's content at ingest (D40, added 18 December 2026). The date stays first (folders sort by shoot day), the UUID last (no two mags ever clash). Parts are separated by `_`; inside a part only letters, digits and `-` (a space becomes `-`). Location at most 24 characters, camera at most 12. **Never renamed**, as before.
- **Camera:** the camera profile's `short_name:` (D2), chosen at ingest and now required. `Mixed` for a mixed-camera card (`mixed_cameras`). A later correction of `short_name:` changes the screens, not the folder.
- **Location:** where the card was mainly shot. Each clip keeps its own Location in Logging.
- **Locations come only from the server** (*changed on 28 December 2026, D75: a camera person may type a place that is on no list*)**.** One list, `locations.txt` on the config dataset (`magvault-locations/1`), one spelling per place, already in folder form. It is added to on the server only. Clients get the list from the server whenever they connect, like the project list, and keep a copy for offline work. Ingest offers a **picker only**: typing filters the list and never makes a new name. The CLI's `--location` must match a name on the list exactly; `--yes` without it refuses. An operator cannot misspell a location.
- **The SOP:** a shoot's locations are confirmed on the server and synced to every client **before the team heads out**. The client shows when its list was last synced and how many locations it holds, so the check is part of leaving. A location missing on an offline client is a breach of the SOP: ingest refuses, with a message saying to connect and sync. The card stays on its SD card until then.
- **Ingest shows the full folder name** before the operator confirms, because it cannot be changed afterwards. A wrong pick stays in the folder name for good; the database and the screens can be corrected, as with the mag card's name snapshot (D2).
- **Reading names:** code takes the date from the front and the UUID from the end, never the middle, so `<YYYYMMDD>_<mag-uuid>` folders stay valid. Everything that names a mag folder follows: the mag card, field backups, zmag copies and their manifests, events (D29), import file names (D31), exports (D35) and the catalogue (D36).
- **Who adds locations** (owner, 18 December 2026): admins and producers, on the server only. An admin in Settings → Logging setup (D10), a producer in the Project manager (through the producer spool, applied by serve). Every addition is logged with the account. A name is never renamed once a mag folder carries it: a correction is a new name, and the old one is retired (hidden from pickers, still valid for the mags that have it).
- **Logging uses the same list** (owner, 18 December 2026): a clip's Location (D9) is picked from `locations.txt` too, so the database holds one spelling per place. No learned location values.
- **The SOP ships with the program** (owner, 18 December 2026): `docs/sop/field-shoot.md`, installed with the package (`/usr/share/doc/magvault/sop/`, D21). The Ingest help (`?`) names it.
- **Test mags** (owner, 18 December 2026): when Phase 7 is built, the test mags on the test server and the alpha server are wiped (with their test exports, D35) and the raw test cards ingested again under the new rules. The raw cards are kept.
- **When:** Phase 7, with names and projects (D1–D4).
- **Owner, 21 December 2026:** a camera's `short_name:` is at most 12 characters, the camera's room in the folder name (it was 16; every shipped one is 6 or fewer). A card ingested with nothing on it (`--allow-empty`, or yes to the question) is of kind `video`. The camera operator is optional at ingest (D39): picked from the people list when the person is on it, else left empty and said in Notes for a logger to set.
- **Owner, 21 December 2026:** The test server's test data can be cleared for the step 7 test, with no backup of the test mags, proxies, exports or database.
- **Built** (21 December 2026, step 7a): the locations list. `magvault locations` on the server lists every name with its state; `add` and `retire` are requests serve applies (`location-add`, `location-retire`, not admin-only) and logs with the account. serve publishes the list (`.results/locations.txt`, gate `locations`). A client reads it on `magvault sync` and `magvault locations`, keeps it as `locations.cache`, and shows how many names it holds and when it last synced. Still to build: the pickers (ingest, step 7d; Logging setup and the Project manager, step 7e).
- **Built** (21 December 2026, step 7c): the folder name's rules. One reader, `shared::rules::mag_folder`, takes the date from the front and the UUID from the end and checks the parts between (location at most 24, camera at most 12, letters, digits and `-`; kind `video`, `photo` or `mixed`); `<YYYYMMDD>_<uuid>` stays valid. Every reader of folder names goes through it: the gate, serve's commit check, staging, field sets and their backup file, the pull-back, the Zmag manager and the root helper. The kind comes from the card's files: clips by extension, photos as still images (JPEG, HEIF, RAW) in the card's `DCIM` folder, where every stills camera writes them; a still elsewhere is a video camera's thumbnail (`THMBNL/C0001T01.JPG`). Ingest uses the new name from step 7d.
- **Built** (21 December 2026, step 7d, first part): schema 10. `mags` gains `location`, `kind`, `camera_operator` (a person's id) and `primary_project_id`; the upgrade sets each mag's primary project to its first project and leaves the rest empty. A merge moves the primary project to its target. The mag card's header gains `location:`, `kind:`, `camera_operator:` and `primary_project:` (still `magvault-magcard/2`: an older build keeps keys it does not know); reconcile compares them, so it rewrites each older card once, keeping a backup. Ingest records the kind; the location, the operator and the new folder name follow.
- **Built** (21 December 2026, step 7d, second part): ingest names the mag `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<uuid>` and shows the whole name, the location, the operator and the kind before the operator confirms. `--location` must be a name in use on the list (asked for when not given; `--yes` refuses without it); `--operator` a name or id on the people list (asked for when not given, with "not on the list" as the last choice; unset under `--yes`). The camera is the profile's `short_name:` (`Mixed` for a card of several cameras); a profile without one is refused. A client picks from its synced copies; with no copy it says to connect and sync, and an offline list says when it was synced. serve's commit check also compares a new name's location and kind with the card. The client TUI's 4 Details has Location and Operator rows that pick from the synced lists (a list never synced says so), Pull needs a location, and the pull bar shows the folder name without its UUID.
- **Built** (21 December 2026, step 7e): the server TUI's lists popup, `l` in the Project manager (producers and the admin) and Ctrl+L in Settings (the admin; D10's Logging setup takes it over in Phase 8). Tab switches Locations and People; `a` adds a name, `r` retires a location after asking, `c` corrects a person's name. Each is a request serve applies and logs, as `magvault locations` and `magvault people`. `docs/sop/field-shoot.md` matches what is built, and the Ingest help (the client TUI's F1, `magvault ingest --help`) names it. The `Sony-FDR-AX3` image is detected as an FDR-AX53 because its clip sidecar says so: the camera's firmware writes that model, so detection is right and the image's name is the owner's label (no change). Next: the hardware test, `docs/tests/plans/phase7-step7-serval-20261221.md` (the test server's test data cleared, the eight images ingested again). **Owner, 21 December 2026, after the rerun (9cf7dc3):** serve, ingest, reconcile, the encoder worker and zmag copies refuse to start without a database and point to `magvault init`; only init makes one. The test server's duplicate test mags (each image ingested more than once) stay for the next phase. The owner chose to fix all 19 findings of the rerun before Phase 8; all are fixed (21 December 2026). Fixed after its first run (21 December 2026, stopped at S04.1): serve now gives `locations.txt` and `people.txt` the config folder's group (it wrote them in its own, so producers could not read them), also for lists already there when it starts; and a schema upgrade is logged.

### D38. Samba: only the export drop folder (decided 2026-12-18)

The owner's decisions on 18 December 2026. Samba is how Windows and Mac machines reach the server; it is always used. The archive is never on it.

- **Shared:** only `bins`, Magvault's export drop folder (D35), as one Samba share. Low risk: everything in it is a verified copy.
- **The family's one share** (owner, 22 December 2026; MagStudio `docs/server-layout.md` §4, locked): the share is "Exports", `/srv/exports`, with a dataset per program. Magvault's `bins` is `/srv/exports/magvault`, outside `/srv/magvault`; Phase 9's install makes that dataset and Settings' `bins` root points there. Until Phase 9, `bins` stays where path.conf says.
- **Never shared:** `mags`, `proxies`, `db`, config and `share` (D36), not over Samba and not over NFS. People get footage as exports (Magvault's whole-mag exports, or the Library sister project's own drop folder). Apps read the archive through D36. serve checks `sharesmb` and `sharenfs` are `off` on those datasets; one that is on is a problem (health file, D34, and the dashboard). Built 18 December 2026 with D34 (ZFS roots only; before Phase 9 a root not on ZFS is not checked). A share written in `smb.conf` is the admin's; `docs/sop/samba-exports.md` says never to point one at the archive.
- **Who:** people in the group `magvault-bins`, each with their own account and Samba password. Samba is set up by the server's admin, outside Magvault (root work, like Clients and Connections, D22); `docs/sop/samba-exports.md` is the guide, with the share block. A Samba account is never one of Magvault's accounts (serve's account, the upload account `magvaultclient`, the `mg_*` users from Phase 10). Magvault creates the group and sets the permissions; the admin adds people to it.
- **What they may do:** copy exports out, and **delete** an export, or a mag in it, when done (owner: read and delete). They cannot change a file: files are 0640, owned by serve's account. Folders carry `group:magvault-bins:rwx` (an ACL, with the default entry), which is what deleting needs. It also lets someone add or rename files there. That is accepted for a drop folder. Magvault ignores anything that is not an export.
- **Magvault copes with deletions:** an export is built hidden (`.exporting-…`) and appears only when complete and verified (D35). The Export bins screen and `magvault bins` read the folders when shown, and every 10 minutes. An export whose folder is gone is **removed** (logged, event `export-removed`). One with a mag missing or a file changed against the MHL is **changed**. Adding a mag again copies it again.
- **How it looks** (owner, 24 December 2026; built 25 December, `library::watch`): the names, sizes and dates of the copied files are compared, not their hashes, which would read every export every 10 minutes. A **full check** reads every file's hash, only when the admin asks: `v` in Export bins or `magvault exports check <export>` (`export-check`); copies go before it. What it finds stays until the mag is exported again. Files people add are ignored.
- **A deleted export** (owner, 24 December 2026) stays listed as `removed`. Exporting under the same name again brings it back, with the mags exported then: the mags it had before are not copied again on their own. Its folder put back by hand makes it an export again.
- **macOS:** the share stores Mac metadata in extended attributes (`vfs_fruit`), and vetoes `.DS_Store`, `._*` and `.exporting-*`, so Macs leave no junk and never see an export being built.
- **The Library sister project** (`docs/project-scope-features.md` in `odofad/MagStudio`): its end users get clips through its own drop folder and its own Samba share. Its server side reads the archive through D36, on this machine directly or from a remote machine over read-only SSH (on the owner's go). Its client and server split is not planned yet.
- **When:** the group, the ACLs, the hidden build and the removed / changed states with D35 in Phase 8. The `sharesmb` / `sharenfs` check with D34.

### D39. Logging: the absolutes (decided 2026-12-18)

The owner's decisions on 18 December 2026. Magvault's logging records the **absolutes**: a small set of fixed facts per mag and per clip, picked from lists, so the database stays tight and a logger's time goes on looking, not typing. Everything open-ended (free tags, behaviour, transcripts, advanced search) belongs to the sister projects. Replaces D9's fields, clip names and "logged" rule, and the built field table ("Logging fields (locked)").

**Where logging happens.** Basic logging stays in Magvault, on the server and on clients. The preferred way: the field ingests with the mag's facts and puts unknowns in Notes; **loggers log the clips at base**, on a **Linux workstation** running the Magvault client and MagPlay. They log the server's mags through the gate, with the 320p proxies fetched into a local cache for playback. How the client does it: D41.

**Mag level: set at ingest, inherited by every clip**

| Field | Rule |
|---|---|
| Date | The shoot day (as now). |
| Location | The locations list (D37). Required. |
| Camera | The camera profile (D37). Required. |
| Primary project | The project the card was shot for, chosen at ingest and fixed. A mag can be added to other projects later (D3); the primary one stays. |
| Camera operator | The people list. **Once per mag** (it is usually one person), set at ingest. The logger can correct it. |

**Clip level**

| Field | Required | Values |
|---|---|---|
| Type | **yes**, one | Interview, Presenter, Wildlife, B-roll, Establishing, Voice-over, BTS |
| Shot | **yes**: exactly one size, plus any movements | Sizes: Extreme wide, Wide, Medium, Tight, Extreme close. Movements: Zoom, Pan, Tilt, Tracking, Handheld, Aerial. One combined field: `Tight + Zoom`. |
| People | for Interview and Presenter | The people list; several, order kept. |
| Animals | for Wildlife | The species catalogue; several, order kept. |
| Location | no | Empty means the mag's location; otherwise the locations list. |
| Description | no | Short free text. |
| Rating | no | 1–5 stars. |
| Notes | no | Free text for anything that fits no list, and for **unknowns** (a person or a species not on a list yet). Was "Technical note". |
| Slow motion | automatic | Worked out from the recorded and the playback frame rate; the logger can correct it. |

- **Dropped:** free tags; Content (now Type); Director / Producer (it is the project's); Behaviour (to the Library sister project); the camera operator per clip (now per mag).
- **Type and Shot values are fixed in Magvault** (a hard rule, D24): they make the clip names, so they are not edited in Settings.

**Clip names and "logged"**
- Each clip keeps its fixed number from ingest (D9).
- A **logged** clip has a readable name, `<Type>_<Subject>_<Size>_<NNN>`. Examples:
  - `Interview_John-Smith_Tight_003`
  - `Wildlife_Lion_Wide_014`
  - `Establishing_Maasai-Mara_Wide_021`
  - `Broll_Wide_008`
- The Subject is:
  - Interview and Presenter: the first person;
  - Wildlife: the animals: `Lion`, `Lion+Plains-Zebra`, and for more than two `Lion+Plains-Zebra+1` (25 December 2026);
  - Establishing: the location;
  - B-roll and Voice-over: the first person, or else the animals, if any;
  - BTS: none.
- **A clip is logged** when it has its Type, a size and the subject its Type needs. The logged count, the markers, the CLI and the search all use this one rule.
- **Complete** stays a manual sign-off on the mag, allowed only when every clip is logged. The name is worked out each time; the mag card gets a snapshot.

**Lists, all kept on the server and synced to clients; logging only picks**
- **Locations** (D37).
- **People:** `people.txt` (`magvault-people/1`). Admins and producers add names; clients pick. Clips point to the person's entry, so a corrected name reaches every clip. Nobody adds names from the field: an unknown person goes into Notes, and the logger adds them to the list later and sets them on the clip.
- **Species:** a **fixed catalogue** shipped with Magvault (the SpeciesNet taxonomy). Each entry has its common name, scientific name and alternative names, with one spelling; nobody types a species.
  - The picker searches all three names as you type ("wild d", "lycaon", "painted" all find `African_Wild_Dog`).
  - Each project has a **short list**: its most-used species, plus any the producer expects (an optional step in the pre-shoot SOP). The short list comes first in the picker.
  - When unsure, the logger picks a broader level ("Antelope (unidentified)", "Bird").
  - A species genuinely missing is added by the admin, scientific name first.

**The workflow**, with targets of one to three keys for a B-roll clip and about five for an interview:
1. **The player follows the selection:** MagPlay (`odofad/MagPlay`, protocol `magplay/1`) shows the selected clip beside the Logging screen. Playback keys work from the Logging screen: `Space`, `J`/`K`/`L`, `←`/`→` frame step, `[`/`]` ±5 s. Logging keys pressed in MagPlay's window come back to Magvault.
2. **Carry forward:** a new clip shows the previous clip's Type, Shot, People and Animals as a grey suggestion. `Enter` accepts it and moves to the next unlogged clip.
3. **One key per value:**
   - Type on letters: `i` Interview, `p` Presenter, `w` Wildlife, `b` B-roll, `e` Establishing, `o` Voice-over, `t` BTS;
   - size on the digits: `1` Extreme wide to `5` Extreme close;
   - movements on a picker;
   - rating on `r` then a digit.

   Pickers for People, Animals and Location: typing filters, `Enter` picks.
4. **Several clips at once:** mark clips (or a run), and the next value set applies to all of them.
5. **Filled in before the logger starts:** the mag facts, slow motion, Aerial for a drone camera profile, and SpeciesNet's suggestions as one-key accepts (D31 imports, now `animal` only).
6. When the last clip is logged, the screen offers Complete.

The key map is a draft. It is settled on screen with the Logging mockup (`docs/mockups/logging.md`) before it is built.

**For MagPlay** (MagPlay's questions, answered 18 December 2026 in `docs/magplay-answers.md`):
- **Proxies get a keyframe every second,** rounded up to whole frames (`-g`), so the player seeks quickly. Today no interval is set.
- **Proxies are colour-tagged:** the source's matrix, primaries and transfer, or BT.709 limited range when the source has none. Today none are set.

  Both change the encoder profiles in Phase 8, before Logging uses MagPlay.
- MagPlay's overlay key moves from `o` (Logging's Voice-over) to `Shift+O`. Magvault turns `o` off with MagPlay's `keys` until then.
- **When the selection moves,** the clip opens paused on its first frame (owner, 18 December 2026). A Logging setting, `logging_autoplay_seconds` (off by default), sends `play` once the selection has rested on a clip that long. Magvault keeps no player position. MagPlay is a `Recommends`: Logging works without it.
- **Display:** native Wayland, never X11 or XWayland (owner: "X is dead"). The player's window has the app id `magplay`, so a logging station's compositor can place it beside the terminal.
- **Packaging:** the same PPA, with MagPlay's versions in line with Magvault's (owner).

**When**
- **Phase 7:** the people list, and the camera operator and primary project at ingest, with D37's ingest changes.
- **Built** (21 December 2026, step 7b): the people list. `people.txt` (`magvault-people/1`: `id | name | added_at | added_by`), each person with a UUID that never changes. `magvault people` on the server lists it; `add` and `correct` are requests serve applies (`person-add`, `person-rename`, not admin-only) and logs with the account. A name is letters, digits, spaces and `-` `'` `.`, at most 48, and on the list once in any letter case: two people with one name need names that tell them apart. There is no retire or delete yet: a person on mags and clips stays. serve publishes the list (gate `people`); a client reads it on `magvault sync` and `magvault people`, keeps `people.cache` and shows how many and when it last synced.
- **Phase 8:** the clip fields, names, workflow, species catalogue and MagPlay integration.
- The test mags are wiped and ingested again in Phase 7 (D37), so the built fields (tags among them) need no migration.

**Locked text to change when built (D27):** "Logging fields (locked)", "Logging screen behaviour", "Logging on the mag card" (the columns), D9, D10, D31's fields, `docs/formats.md` (`magvault-magcard/2`, `magvault-people/1`, the species catalogue), the SOP (`docs/sop/field-shoot.md`).

### D40. Photos: pairs, fields and viewing (decided 2026-12-18)

The owner's decisions on 18 December 2026. They settle D30's open points and fit photos into D39's logging.

**A photo mag is a mag.** Photo mags get the same ingest, verification, zmags, Library and exports as video mags. A card holding stills and video is one mag holding both (D30).

**The kind is in the folder name** (D37): `video`, `photo` or `mixed`. Magvault decides it from the card's content at ingest and shows it in the full name before the operator confirms. It is fixed, like the rest of the name. Single photos and clips get no suffix: the file type, the Type and the screen's kind column say it.

**One photo, however many files**
- A RAW file and a JPEG of the same shot (same base name, same capture time) are **one photo** in the database, with both files listed under it. They are numbered once, logged once and exported together. A RAW alone or a JPEG alone is also one photo.
- **One preview per photo:** a JPEG, 1024 px on the long side, made at ingest. For a pair it is made from the JPEG, otherwise from the RAW's embedded preview or the file itself. Loggers look at previews, never at originals.
- Photos and clips share one numbering per mag (D30). An unlogged photo is `Photo_014`.

**Photo fields.** The mag-level facts are as D39 has them (date, location, camera, primary project, camera operator: the photographer). Per photo:

| Field | Required | Values |
|---|---|---|
| Type | **yes**, one | Wildlife, Portrait, Landscape, Detail, BTS (a photo list, not the video one) |
| Size | **yes**, one | the same five sizes as video (Extreme wide to Extreme close) |
| Animals | for Wildlife | the species catalogue |
| People | for Portrait | the people list |
| Location, Description, Rating, Notes | no | as for video. Rating is how picks are chosen. |
| Orientation | automatic | landscape or portrait, from EXIF |
| Burst | automatic | photos of one burst (EXIF burst or sequence data, or a run under a second apart) are grouped. A value set on a burst applies to every photo in it. |
| Camera settings | automatic, shown only | lens, focal length, shutter, aperture, ISO, from EXIF |

- Movement and slow motion do not apply to photos.
- **Logged** follows D39's rule: Type, size and the subject the Type needs (Wildlife: the first animal; Portrait: the first person; Landscape: the location; Detail and BTS: none). The logged name is `<Type>_<Subject>_<Size>_<NNN>`, e.g. `Wildlife_Lion_Wide_014`, `Portrait_John-Smith_Tight_022`.

**Viewing photos**
- Photos are shown **inside the Logging screen** with `ratatui-image`, a Ratatui image widget. It uses the terminal's graphics protocol (Kitty, Sixel, iTerm2) and falls back to half blocks in any terminal. No second window, and it works over SSH.
- Video stays in MagPlay (D39).
- The logger workstation SOP names a terminal that shows images cleanly: Kitty or Foot. Konsole leaves artifacts.

**When:** Phase 8b, with D30. The kind in the folder name comes with D37 in Phase 7.

### D41. The client dumps and logs (decided 2026-12-18)

The owner's decisions on 18 December 2026. Logging does not happen in the server room, and MagPlay must play on the logger's own machine, so logging runs on the client.

- **One client, two jobs:** the Magvault client that ingests cards (the "dump") also logs. The same program, keys and gate. A field laptop and a logger's workstation run the same client. Which screens a person uses is up to them.
- **Client keys log** (D10, D32). No separate logger key.

**What the client holds**
- **A copy of the database:** the published catalogue (`magvault-catalogue/1`, D36), fetched from the server through the gate when the client connects, and refreshed every few minutes while it stays connected (a full copy, fetched with rsync; no change counter, D46). The client reads its screens from that copy, so browsing and logging work offline. The client never holds the live database.
- **Its own changes as request files**, in its outbox (the client spool), sent through the gate when connected and applied by serve: one write path, as always. Until serve has applied them, the screens show the copy with the client's own pending changes over it.
- **A proxy cache**, sized and filled by settings (below), with the 320p proxies and photo previews (D40) for full local access.

**How the cache fills: a setting per client** (Settings, and `magvault settings`):

| Setting | Choices | For |
|---|---|---|
| Fetch | **as you play** (a clip is fetched when selected, the next ones ahead of it) · **whole mag** (all of a mag's proxies when it is opened, playing as soon as the first clip is in) · **mirror** (every proxy of the chosen projects, kept current) | a LAN: as you play. A slow link: whole mag. Offline work: mirror. |
| Cache size | a limit in GB | the least recently used mags go first; claimed and mirrored mags are never dropped |

**Claims: one logger per mag at a time** (decided 18 December 2026)
- **The claimbox:** `event_folder/claims/` holds one file per claimed mag, `<mag folder>.claim` (`magvault-claim/1`): who holds it (key label or account), since when, and until when.
- **The filesystem is the referee.** A claim is made by creating its file only if it does not exist yet (an exclusive create). The first logger wins; the next gets "already claimed by …". Serve plays no part in granting, and claims work while serve is stopped. Remote clients make the create through the gate, which does nothing else for it. A logger's client reads the claimbox when it opens a mag.
- **Serve's one check:** it applies a clip-field change only from the claim's holder. Without this a client that was offline, buggy or did not look could overwrite a claimed mag. It only reads the claim file.
- **A claim is a lease of a few hours** (default 4 hours, a setting). The holder's client renews it every 15 minutes while it is connected and the mag is open. An expired claim is void: anyone may take the mag over, by the same exclusive create, and serve moves expired files to `claims/expired/`. Expiry is judged by the server's clock (the gate writes the times), never the laptop's.
- **Clearing a claim by hand is deleting its file.** That is all the admin needs for a lost laptop or a stuck claim. Serve notices and writes a `claim-cleared` event.
- A claim also ends when the logger releases it, or when the mag is marked Complete.
- **Events** (D29): `mag-claimed`, `mag-released`, `claim-expired`, `claim-cleared`, each with the mag and the holder.
- **Everyone sees claims:** the catalogue copy carries each mag's claim, so clients show "claimed by …, until …". Sister programs read `claims/` directly (group `magvault-readers`).
- **Working offline:** with a lease of hours, a long offline session outlives its claim. The changes are still sent when the client reconnects. If the mag is still free, the client claims it again first and they are applied. If someone else holds it, they are refused and kept in the client's outbox for a person to sort out.
- **Notes are only ever added**, so anyone adds them at any time without a claim, offline too.

**Nesting with sister programs.** The client follows the same rules as the server and nests with sister clients (the Library client to come):
- its files go where MagStudio's layout puts client data (XDG folders per program);
- a sister client on the same machine reads Magvault's catalogue copy and proxy cache rather than fetching its own;
- the client publishes where they are, as the server does (`share.txt`).

The client layout is MagStudio's to write.

**When:** Phase 8, with D39. Replaces the client Library's proxy pull (removed by D35) with this narrower fetch.

### D42. Inboxes in the event folder, logging requests v2, lists for clients (decided 2026-12-18)

The owner's decisions on 18 December 2026. They make the event folder the one place for every message to and from Magvault, and carry D39–D41's logging from clients to serve.

**Inboxes move into the event folder**

```text
event_folder/
  events/            out   what happened (D29)
  inbox/<sender>/    in    requests serve applies by rule
  answers/<sender>/  out   serve's answer to each request
  imports/           in    suggestions a person applies (D31)
  claims/                  the claimbox (D41)
  readers/           out   the general catalogue copy (D36)
  library/           out   the fuller catalogue copy: the Library and clients
```

- **`inbox/<sender>/` replaces** the spools in `mags/.incoming/`:
  - `.producer/` and `.admin/`;
  - each client's `.clients/<label>/jobcard/` and `library/` folders;
  - D36's `requests/` for pull requests.
- **`answers/<sender>/` replaces** `.producer-results/` and `.results/`.
- **Senders are named by folder:** a client by its key label (the gate writes only to that key's folder), a program by its account, plus `producer` and `admin`.
  - The admin's folder is writable only by the account serve runs as (0700), so admin-only actions still come only from there (security review S2).
  - The producer's folder keeps its group and sticky bit.
- **Card uploads stay** in `mags/.incoming/.clients/<label>/`: they must be on the mags dataset for the atomic move into the archive.
- **When:** Phase 8a, with the move to `event_folder` (MagStudio's layout, locked 22 December 2026). This is a code change: the spools are built.

**The drop format stays `key: value` files**
- One request is one file, `<request id>.req`. It is written as `.tmp` and renamed.
- The first line is `format:`, then `seq:` (the sender's running number; serve applies a sender's requests lowest first), `request_id:` and `action:`, then the action's fields.
- The sender is taken from the folder or the file's owner, never from the content.
- The answer is `<request id>.result` (`magvault-outcome/1`: `status: ok | refused | failed`, `message:`; `failed` from D45).

**Logging requests: `magvault-request/2`.** Version 1 replaces every field of one clip. Version 2 changes only what it names, and can name several items:
- **Only the fields present change.** A field present but empty is cleared. A list (`movement`, `person`, `animal`) present is replaced whole.
- **Several items per request:** one `item:` line per clip or photo. This is what marking clips and logging a burst send.
- **By id, never by name:** people, species and locations are sent as ids, so a name corrected on the server cannot break a pending request.

| Action | Fields |
|---|---|
| `log-items` | `item:` (one or more), and any of `type`, `size`, `movement`*, `person`*, `animal`*, `location`, `description`, `rating`, `slow_motion` (`auto` / `yes` / `no`) |
| `note-add` | `item:` or `mag:`, and `text:`. Notes are only added, so no claim is needed. |
| `log-mag` | `mag:`, `operator:` (a person id) |
| `log-complete`, `log-reopen` | `mag:` |

\* repeatable, one line per value, order kept

- **serve checks every request:**
  - the claim: `log-items` and `log-mag` only from the mag's holder (D41);
  - every value exists on the server's lists;
  - the rules: Wildlife needs an animal, Interview a person, one size (D39, D40).
- The answer names what was refused and why.
- serve reads version 1 too, until every client is on version 2.

**Clients get the lists in their catalogue copy** (moved to Phase 8 by the owner on 24 December 2026: until the new Logging screen, the text files of the lists are enough)
- The lists are extra tables in the catalogue (`docs/app-access.md` §5):
  - `logging_values`: every Type, size and movement, for video and photos, with its label, key letter and order;
  - `people`, `locations` and `species`, with ids, names and whether each is retired;
  - `project_species`;
  - `claims`.
- The client's pickers search these tables, so offline logging uses exactly the server's spellings and values.
- **The fixed values are published too,** although they are compiled into Magvault, so an older client always uses the server's own lists.
- A name added on the server reaches a client at its next refresh. The SOP's sync before leaving covers field clients.
- Retired names stay in the tables, so old clips still show them, and the pickers hide them.
- **Two copies.** The general copy (`readers/`) leaves out the names of people. The fuller copy (`library/`) has them. Clients get the fuller one, because they need the people list to log.

**Locked text to change when built (D27):** "Incoming staging", the security review's spool rows, `docs/formats.md` (requests, outcomes, the spools), `src/gate.rs`'s command list, `docs/app-access.md`.

**Build steps** (23 December 2026, from the code as it is):
1. **The event folder: inboxes, answers, events.** *Built 23 December 2026.*
   - A new root `event_folder:` in `path.conf`. `magvault init` writes it. An install without it works as before, so an upgrade changes nothing until the admin sets it (Settings, then restart serve). How: `docs/sop/event-folder.md`.
   - At its first start with the root set, serve applies what still waits, moves the answers and event files, and copies each old folder's group. A link stays at `.results`, for client key lines written before, and at the old `events:` folder, for scripts.
   - `answers/admin/` is the admin's own; the two roles shared one folder before.
   - Only serve writes in `inbox/`. The gate finds the inbox beside the answers folder its key line names, so key lines need no new option.
   - No client key may be labelled `admin` or `producer`.
   - A client's upload is never a request any more: `.clients/<label>/jobcard/` is not read.
   - Hardware test on the test server, 23 December 2026: passed with 8 findings (`docs/tests/phase8a-eventfolder-serval-1c9fc63-20261223.md` on its branch), fixed the same day. The events folder keeps its group in the move, clients stay on the old folder until serve has restarted, a client never replaces its lists with empty ones from a server that is down, and `answers/admin/` is 0700.
2. **`magvault-request/2`** waits for Phase 8: it needs D39's logging fields and D41's claims, and neither is built.
3. **The lists for clients in their catalogue copy** wait for D36's catalogue. Until then clients get them as the text files in `answers/`.
4. `imports/`, `claims/`, `readers/` and `library/` are made with the features that use them (D31, D41, D36).

### D43. Test stages (decided 2026-12-18)

The owner's plan on 18 December 2026 for where Magvault, and MagPlay with it, is tested:

| Stage | Server | Clients and logging | Data |
|---|---|---|---|
| **Pre-alpha** (now) | the test server, resettable to golden | the VM `magvault-client` on test machine A | test cards; wiped freely |
| **Every stage** | **The test server stays the full test box**: full hardware tests, the runner, resets to golden | the VM on test machine A | test cards; wiped freely |
| **Alpha** | the alpha server, **persistent**: no more wiping | a real ThinkPad client, feeding real footage remotely over a long WAN link | real footage, kept |
| **Beta** | the beta server | a dedicated logging station: an HP EliteDesk 705 G4 (AMD, integrated Radeon graphics: Vulkan through Mesa's RADV), as well as the field clients | production |

- **The alpha server holds a real database from the start of alpha** (owner, 18 December 2026).
  - Until the owner calls alpha, the alpha server may still be wiped, as D37 plans for Phase 7.
  - From then on its data is kept: it is wiped only when there is no other way, and every wipe is a decision written down here with its date and its reason.
  - A schema or format change reaches the alpha server through its migration, tested on the test server first.
  - Backups (MagStudio's backup manager) matter from then on.
- **The test server keeps being wiped and reset** as tests need, at every stage.
- **The long WAN link** is alpha's real test of the gate and the client: uploads that stop and resume, the proxy cache's whole-mag fill (D41), claims with leases over a slow link.
- **Player GPU tests** (MagPlay): on test machine A itself, with its real GPU, not in its VM (owner, 18 December 2026). The runner may not run commands on test machine A's host, so they are MagPlay's agent's or a person's.
- **The logging station** runs Ubuntu 26.04 with a Wayland desktop, the Magvault client and MagPlay. A small tiling compositor can place the terminal and the player side by side.
- **The beta server** is out of bounds for every test and the runner until beta, as now. Moving to beta is the owner's go.

### D44. The About page and the rhino (decided 2026-12-19)

The owner asked on 19 December 2026 for an About page with the licence and the usual About details, and for an animal logo that a terminal can show: a rhino. He picked the compact side view, shown on the About page only.

- **What it shows:** the rhino and the name; the version and the commit it is built from, with the commit's date; copyright (Painted Dog TV (Pty) Ltd) and the licence (Apache 2.0, the `LICENSE` file); the source; the sister projects; the Rust crates it is built from, with their licences; SQLite (public domain, linked from the system); the tools it runs but does not contain (rsync, FFmpeg, OpenZFS, OpenSSH, smartmontools, util-linux, sudo, and git at build time) and their licences.
- **Where:**
  - `magvault about` prints all of it, each crate on its own line. It needs no config.
  - In both TUIs, every help (F1) has the line `F2 About Magvault`; F2 opens the About popup (was `a` until 21 December 2026, when the owner moved it: `a` is a screen key, approve, that the Project manager's help describes). It counts the crates by licence and points to `magvault about` for the list.
  - `magvault --version` prints the version and the commit: `magvault 0.1.0 (4a9d61a)`.
- **The commit** comes from `build.rs` (`git describe --always --dirty`; `-dirty` when built from uncommitted changes). A package build without a git checkout sets `MAGVAULT_COMMIT` and `MAGVAULT_COMMIT_DATE`; without either it says `unknown`.
- **The crate list** is `share/third-party.txt` (`format: magvault-third-party/1`), written from Cargo.lock by `tests/third-party.sh --update`. `tests/run.sh` checks it is current, so a dependency change without a new list fails the suite.
- **The rhino** on this page is plain ASCII, so any terminal shows it.
- **The splash** (owner, 26 December 2026, which changes "not at start"): the screens open with the rhino in fine lines, `M A G V A U L T` and `Archive Media Vault`.
  - It stays 3 seconds at every start, also when everything is loaded sooner. The screens load behind it. When they are not ready after 6 seconds the dashboard opens and says what it waits for.
  - Any key ends it, and that key does nothing else.
  - Only the screens have it. A command prints its answer and nothing else. When the server's screens are opened from a client, or a setup must open first, there is none.
  - The solid rhino stands in on the bare Linux console and without UTF-8, because a terminal does not say whether its font has the braille the fine one is made of. Under 100 columns only the name and the tagline show.

### D45. Answers: refused or failed; a busy database waits (decided 2026-12-19)

The owner decided on 19 December 2026, from the maintainability audit (C8), that serve's answers tell a refusal from a failure.

- **Three words.** `magvault-outcome/1` has `status: ok`, `status: refused` (the request broke a rule; the sender can change it) and, new, `status: failed` (not the sender's fault: a disk, a tool, a database busy for minutes). The word is added to `/1`: a reader from before takes any word but `ok` as not done and shows the message, so an older client still works.
- **Which errors fail:** the kinds `Io`, `ToolMissing`, `ToolFailed`, `Integrity` and `Busy` (`ErrorKind::is_failure`). Every other kind is a refusal, unclassified ones included.
- **The log:** a refusal is a WARN (`… refused: …`), a failure an ERROR (`… failed: …`).
- **For a person:** the TUI says `failed: …`; the gate and the CLI say `failed on serve: …` (`refused by serve: …` as before).
- **A busy database waits.** A request the database is busy for is not answered: it stays in its spool with the ones after it, one WARN says it waits, and serve tries it on every pass. After 10 minutes it is answered `failed`.

### D46. The catalogue copy is a full copy; no change counter (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (C10), how the catalogue (D36) and the clients' copy of it (D41) notice a change.

- **A full copy.** serve rebuilds `catalogue-1.sqlite` whole after a commit, as D36 says. It knows one happened from SQLite's `data_version`, which also sees server ingest and reconcile. Clients fetch the file with rsync, which sends only the blocks that changed, or nothing.
- **No change counter.** `catalog_seq` was raised only by ingest, so nothing recorded later changes (mag status, moves, proxies, logging, renames). Keeping a counter right would need every store write to raise it, with a test per table, and tombstones for deletes. It is retired: a new database no longer has it, an old one keeps an unread row.
- **The `seq` names.** `projects.seq` is a project's place in the order, one counter for the Project manager's projects and the temps made at ingest (`projects::store::next_order`; temps took the catalogue counter before). `seq` on `mags` and `clips` is unused and dropped at the next schema change. A request's `seq:` (D2) is its spool's running number (`projects::next_request_seq`). An event's `seq` (D29) numbers the event files.

### D47. A widened compliance measure is recounted, then ratcheted (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (D13), how a measure that undercounts is fixed. No compliance count may rise; but a measure widened to count what it missed finds cases that were there all along, and no code got worse.

- **Recount:** the commit that widens a measure sets its baseline by hand to the true count, and names the old and new counts.
- **Then ratchet:** from that commit on, the count may only go down, as for every measure.
- **First use:** `bool_parameters` 32 → 36 (signatures split over lines), `e2e_fixed_sleeps` 5 → 11 (every test script, a sleep anywhere on a line), `errors_matched_by_text` 1 → 6 (messages matched or parsed by other names), `dated_comments` 9 → 154 (comments citing an audit, review, retest, wave or slice, not only a hardware-test date).

### D48. Schema 6: where a temp was merged, and the unused seq columns go (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (C11):

- **`projects.merged_into`:** a merged temp project names the project it went into, in its own column. Today that is found by reading back a project-log line. The migration fills the column for temps merged before, from those log lines.
- **The unused `seq` columns go:** `mags.seq` and `clips.seq`, unused since D46.
- **One migration, schema 6**, tested on copies of a schema-5 database. The test server's database runs it at its first start on the new build (the retest closed on 20 December).
- **Built 20 December 2026.** `src/db/schema.rs`: the 5 → 6 step adds the column, fills it from each temp's newest merge line (a target that is not a project is left out), and drops `seq` where a table has it (tables made after an older upgrade never did). A merge sets the column (`projects::store::close_merged`) and still writes its log line; `merged_into` reads the column. Test `schema_5_is_upgraded_to_6`.

### D49. Project names match without letter case, everywhere (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (B9), that one rule holds wherever a project is found or made by name: letter case does not count.

- **Picking by name** (`--project <name>` at server or client ingest, and naming a project in `magvault projects` and the Library's CLI) finds a project whose name differs only in case: `night` finds `Night`. Until now it matched exactly, so server ingest could make a second temp `night` beside `Night`.
- **An upload is matched by its project's UUID, never by name** (no auto-merge; PLAN.md "Temp project names"). That does not change.
- **Making a name** already refused one that differs only in case (client temps, open real projects); that stays.
- **Names are stored and shown as typed.** Two open projects whose names differ only in case (made before this rule) are told apart with `--project-id`, as two of the same name are.
- **Built 20 December 2026:** one test of sameness, `projects::same_name` (trimmed, lowercased), used by the project store's lookups by name (`by_name`, `by_id_or_name`, `find`), the client's choice and temp check, the real-name check, ingest's `--project-id` with `--project`, and the CLIs' project keys.

### D50. magvault.conf is checked whole when it is loaded (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (C16), that every setting in `magvault.conf` is checked when the config is loaded, not only where it is used.

- **A bad value stops every command at once**, naming the key and its line, before anything is done. Until now only the command that used the value stopped (a bad `encoder:` stopped serve, while `magvault init` and the rest accepted the file).
- **The fix is in the file** (owner, 20 December 2026, replacing "`magvault settings` and the Settings screen still open"): every command stops, the TUI included, on the server and on clients. The server's `magvault settings` and Settings screen edit only `path.conf`, and saving needs serve, which a bad value stops, so they could not fix it. The error names the file, the line and the key, and the admin edits the file.
- **Settings are typed**, parsed once into `Settings`; the settings read fresh without a restart (producer keys, zmag auto-backup) are checked the same way each time they are read.
- **Built 20 December 2026** (`src/config/settings.rs`). Every line is checked, even one a later line sets again; the last value is used, an empty value is unset. The checks: `encoder` gpu or cpu; `log_retention_days` a whole number, 1 or more; `vaapi_device` an absolute path; `debug` yes or no; `producer_keys` client key labels (a bad label used to be dropped without a word); `zmag_auto_backup` on or off; on a client, `committer_wait` a number of seconds, `date_format` and `time_format` as before. Encoder profile names, ffprobe and ffmpeg are checked where they are used, since profiles and programs change apart from this file. The error reads `<file> line <n>: <key> must be …, not "<value>"`. `producer_keys` and `zmag_auto_backup` are read fresh through `config::read_settings`, with the same checks.

### D51. Profile changes are requests serve applies (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (C15), that the Profile Editor no longer writes camera and encoder profile files itself.

- **`profile-save` and `profile-delete`** are requests in the admin's spool, applied and logged by serve like every other change to server data. serve stays the one writer.
- **Admin only**, as the editor is today (D5).
- **One path** for the server TUI's editor, `magvault profiles`, and any later client editor.
- **Built 20 December 2026.** The request carries `kind:`, `profile:`, `new: yes` for a new profile, `from:` for a copy, and one `value: <key> <value>` line per field (`docs/formats.md`). serve starts from the file on disk, sets the fields, checks and writes it in `profile_edit::apply_tx`; the editor's and the CLI's checks and in-use warnings stay as they were. The editor and `magvault profiles` now need serve running, as Settings does.

### D52. The root helper refuses the other side's verbs (decided 2026-12-20)

The owner decided on 20 December 2026, from the maintainability audit (D6), how the root helper's verbs are limited.

- **`/etc/magvault/role`**, owned by root, says `server` or `client`. The helper refuses the verbs of the other side: a client's helper no zpool verbs, a server's no field-set verbs.
- **One sudoers line stays.**
- **When:** Phase 9, with the packaging that installs the helper and the file.

### D53. One command and key requeue every 320p job (decided 2026-12-20)

The owner decided on 20 December 2026, from MagPlay's Q20, that re-encoding every 320p proxy is one action, not one per job.

- **`magvault encoder requeue --all-320p`** and a key on the Encoder screen requeue every 320p job, admin only, after a confirmation that names how many jobs and clips.
- **When:** with Phase 8's changes to the 320p proxies (a keyframe each second, colour tags, and the audio rule of D54), which every existing proxy needs once.
- **Built 24 December 2026:** the key is `U`, the command asks unless `--yes`. Choices made while building:
  - Each mag's latest 320p job is queued again, with every clip, a cancelled or failed one too.
  - The jobs get the lowest priority (-9), so a mag that comes in meanwhile does not wait for the whole archive.
  - A proxy that is there stays `ready`. It is whole, and the new one replaces it in one step.
  - A mag that is not on the server (cold, or being pulled back) keeps its old proxies, and the question says how many there are. Its job is re-queued when it is back.

### D54. Every audio channel becomes its own mono AAC stream (decided 2026-12-20)

The owner decided on 20 December 2026, from MagPlay's Q20 (lost audio channels), that every encode splits audio into one mono stream per channel. This goes further than our answer to MagPlay, which split only streams of three or more channels.

- **The rule.** Each channel of each source audio stream becomes its own mono AAC stream, in the source's order: stream by stream, channel by channel. A mono stream stays as it is. A stereo stream becomes two mono streams.
- **Every job:** 320p, HQ and custom. 320p uses 48k per mono stream, as MagPlay measured. HQ and custom profiles keep their own audio bitrate, now per mono stream.
- **No guessing.** The encoder builds the split from the channel counts ffprobe recorded at ingest (`clips.audio_channels`, for example `2,1`), never from the container's layout label.
- **Why.** Professional cameras record each channel as its own input: MXF (Sony XAVC and XDCAM, Canon, Panasonic P2) stores one mono track per channel, and CH1 and CH2 are usually two different microphones, not a left and right pair. MOV and MP4 recorders (Blackmagic, Atomos) often pack all channels into one stream, which is where channels were lost. One mono stream per channel matches the cameras, keeps MagPlay's flat channel numbers, and works for any count, 12 included.
- **The cost.** A true stereo pair (a built-in microphone, a consumer camera) arrives as two mono streams. MagPlay can play them together.
- **When:** with Phase 8's changes to the 320p proxies, and every existing proxy is re-encoded once (D53). The shipped profiles' "audio_channels is always source" becomes "every channel kept, one mono stream per channel".

### D55. The encoder is split out later, after Phase 8 (decided 2026-12-20)

The owner decided on 20 December 2026 that the encoder becomes a standalone module other programs can use, but not now. It is finished inside Magvault first and split out after.

- **Why later.** Phase 8 still changes the encoder (keyframes, colour tags, D53, D54), so an outside interface drawn now would be drawn twice. Nothing outside Magvault uses it yet; its first outside user shapes the interface.
- **What would move.** "How to encode": the ffmpeg runner (`encoder/ffmpeg.rs`) with the encoder profiles it reads. It depends only on `profiles`, `probe`, `cmd`, `sys` and the error types.
- **What stays in Magvault.** "What to encode and when": the queue (`encoder/queue`), the worker, the settings and `encoder/mod.rs`. They read and write mags, projects and the database.
- **The rule until then.** `encoder/ffmpeg.rs`, `profiles.rs` and `probe.rs` import nothing from `mag`, `projects`, `db`, `library` or `zmag`. True today; checked in review.
- **When:** after Phase 8.
- **Open (the owner's):** the split's form: a shared Rust library, a separate program others start, or a service that takes requests the way serve does. Decided when the first outside user is known.

### D56. Logging and MagPlay: no close event; a decode failure is reported (decided 2026-12-20)

The owner decided on 20 December 2026, from MagPlay's third round (`docs/magplay-answers.md` section H):

- **The player window does not close from its own button.** It has a fixed place beside the Logging screen. MagPlay ignores and logs a close request, and sends Magvault no event. Logging ends MagPlay with `quit` when Logging closes.
- **A proxy that fails to decode in the middle of a clip is reported.** MagPlay sends `decode_failed` with the file and the position. Logging shows a note on the clip, then fetches the cached proxy again. If the fresh copy fails too, Logging sends serve a request, and serve records a problem event, so the admin can re-encode that clip. The event's kind is added to `docs/formats.md` when this is built.
- **For MagPlay:** under `lr`, one chosen channel plays on both sides. That is MagPlay's rule; it is noted here because Logging's channel choice relies on it.
- **When:** Phase 8, with the Logging screen's MagPlay integration.

### D57. Half interlaced frame rates are read again at serve's start (decided 2026-12-21)

The owner decided on 21 December 2026, from the Phase 5 close run on the test server (`827ecb7`, finding 6):

- **The fault.** Before `effbf98` the probe took an interlaced MXF's `avg_frame_rate` even when ffprobe gave half the rate there (a CX350's 50i stored as `25/2i`, shown 12.5i). New ingests read 25i; mags ingested before kept 12.5i.
- **The fix.** At each start serve probes again every clip whose stored rate is interlaced and below 20 frames a second, from its file in the mags folder, and stores what ffprobe now reads (`mag::rerate`). Each changed mag is logged (INFO `frame rate read again in <folder>: <clip> 12.5i → 25i; …`). A clip whose mag is not on the server, or that ffprobe cannot read, keeps its rate, with one WARN that says how many; a later start tries again. A fixed clip is not read again, so this runs once in practice.
- **What shows it.** `magvault mags show` has a `rate` line (the clips' rates); on a client too.

### D58. Proxies follow MagPlay's proxy sheet; a gap is filled by repeating a frame (decided 2026-12-24)

The owner decided on 24 December 2026, from MagPlay's Q23 (`docs/proxy-spec.md` in `odofad/MagPlay`; our answer is `docs/magplay-answers.md` section I):

- **The sheet is followed by every encode** (320p, HQ and custom): a keyframe every second with closed groups, square pixels at the source's displayed shape, colour tags, one mono stream per channel (D54), and the source's start timecode.
- **A constant frame rate (the `fps` filter, then `-fps_mode cfr`), at the rate recorded for the clip.** Where the source has a gap (a dropout), the frame before it is repeated. The picture stays in step with the sound, and frame *N* stays at *N*/fps. This replaces "no frame dropped or repeated" for such clips. A clip with a constant rate and no gap keeps its frame count exactly.
- **When the proxy's frame count differs from the source's,** serve logs a WARN with both counts.
- **HQ keeps a keyframe every second too.**
- **The range tag is always limited (`tv`),** because the pixels are converted to limited range. Matrix, primaries and transfer come from the source, and BT.709 when it has none.
- **MagPlay's checker, `proxy-check.py`, goes into Magvault's tests,** with a check of the displayed shape added.
- **When:** now, ahead of the rest of Phase 8, with D53 and D54. Every mag encoded before it is encoded again once.
- **Built 24 December 2026** (`encoder/args.rs`). What was settled while building:
  - ffprobe is read before each encode, as before; the shape of a pixel, the turn of a phone's picture, the colour tags and the timecode are read there. Nothing new is stored.
  - ffmpeg itself counts the frames it repeats and leaves out, so the WARN needs no count from the source (MXF and MTS files do not give one).
  - `-fps_mode cfr` alone is not enough: with B-frames in the source, a gap of 5 frames got 10 repeated and 3 left out, and the picture ended 80 ms late (the test server, `aca7d76`, S03.4). The `fps` filter repeats exactly the missing ones. `cfr` stays behind it, for a picture that starts later than its sound. The filter gives its counts only in ffmpeg's own log, so ffmpeg runs with `-loglevel level+verbose` and serve reads them there.
  - A phone writes frames at an uneven rate, and ffprobe then gives a rate far above the real one (240 for a clip of 30). The usual rate nearest the average is taken for the proxy. The rate recorded at ingest stays as it was.
  - A clip shown turned is decoded on the CPU: the card's frames cannot be turned.
  - A timecode ffmpeg would refuse is mended (`;` at a rate without drop-frame) or left out: it would fail the whole encode.
  - Checked with FFmpeg 6.1.1 and 9.0.2 on the CPU. The GPU lines passed on the test server with FFmpeg 8.0.1 (`docs/tests/proxies-serval-aca7d76-20261224.md`), full-range colour too; the `fps` filter on the card waits for a short retest.
  - The shipped 320p profiles have 48k, now per channel. **A server set up before keeps its own files:** change `audio_bitrate` in the Profile Editor. 128k per channel is not wrong, only larger.

### D59. `main` is for the public, work is done on `dev` (decided 2026-12-24)

The owner decided on 24 December 2026:

- **`dev` has everything:** the source, the tests, this plan, the design documents and the test reports. Every change is made and tested there.
- **`main` has what the public needs:** the source, `share/`, the README, the licence and the documents for users. It is made from `dev` by `scripts/publish-main.sh`, one commit each time, and is never changed by hand.
- **The documents that stay public** are the SOPs, `app-access.md`, `design-philosophy.md`, `formats.md` and `glossary.md`. They name no machine, no test report and no decision number, on `dev` too.
- **Later:** development and testing move to a private git server. `dev` and the report branches then leave GitHub.

### D60. The Logging screen, settled on its mockup (decided 2026-12-25)

The owner decided on 25 December 2026, from `docs/mockups/logging.md`, to build it so and adjust it once it is on the screen:

- **One screen:** the mag list stays on the left, above the clips; the mag's facts, the clip and the player's state are beside them.
- **Keys** are small letters and digits: D39's, and `s` movements, `a` animals, `h` people, `g` location, `d` description, `x` a note, `y` SpeciesNet's animal for this clip, `u` let the mag go, `.` the sound (both channels, CH1, CH2).
- **Exceptions to the shared keys (D8), in Logging only:** `Space` plays, the digits set the shot, `[` `]` `←` `→` move in the clip, and `d` is the description. The test for the shared keys names these.
- **A mag belongs to Magvault, never to a logger.** D41's claim is only a reservation, so two loggers do not overwrite each other. It starts at the first value set, not when the mag is opened. The screens say "being logged by", never "yours" or "owned".
- **Marks stay** after a value is set. `Esc` takes them away; then `Esc` goes to the mag list, and from there to the dashboard (changed after the usability test, below).
- **SpeciesNet (D31):** `y` accepts the suggested animal on one clip, on the server and on clients. `i` in the mag list, on the server only, opens the preview for a whole mag.
- **Logging from before D39** that has no field any more (tags, the old shot type, camera operator per clip, director) is written into the clip's notes, so nothing is lost.
- **Revert goes** from the screen and the command line: no way back to an older mag card. `Ctrl+Z` undoes the last change. The single card backup stays (`reconcile` makes it).
- **Order of building:**
  1. the fields, names and species list, and the server's screen;
  2. the client's screen, its copy of the lists, claims, and working offline;
  3. MagPlay and the proxy cache;
  4. SpeciesNet's suggestions, Logging setup, the shared keys, the soft lock.

  A hardware test after 2 and after 4.

Settled while building step 1 (25 December 2026), the fields and the server's screen:
- **No draft.** A value goes to serve the moment it is set, for the marked clips or the selected one. `Ctrl+Z` walks back through the mag's changes, until another mag is opened.
- **What carries forward** comes from the nearest earlier logged clip: Type, size, movements, People and Animals. Movements come only with the size. People and Animals come only when the Type is the same. Rating, description and location never do.
- **Adding to marked clips** adds: a person or an animal is put on each marked clip beside what it has. It does not replace their lists.
- **A clip with only some fields** is saved and stays not logged. On a complete mag a value may still be corrected, but serve refuses one that leaves a clip not logged.
- **Clip numbers of mags ingested before this** follow the path order. New mags take the order of the card.
- **An Establishing clip without a location** is logged all the same; its name leaves the location out.
- **Slow motion** is worked out only where the recorded frame rate is known, which is from Sony's XML files for now, and for mags ingested from now on. Elsewhere it is "no" until a logger says otherwise.
- **The old request `log-clip` is gone.** No client ever sent one. `log-items`, `note-add` and `log-mag` are `magvault-request/2`; every other request is still written as version 1.
- **Aerial for a drone** waits for the first drone camera profile; there is none yet.
- **A client from before this step** cannot rewrite a `/3` card: it says it is older, and leaves the card as it is. The server and its clients are updated together.

Settled after the owner tried the server's screen (25 December 2026):
- **`Enter` in a list picks only what was chosen**, by typing or with the arrows. After a pick, `Enter` again closes the list and stays on the clip, so a rating can follow; the next `Enter` goes to the next unlogged clip.
- **One undo for the whole mag:** `Ctrl+Z` takes back the last change on every clip it was made on, and goes to that clip when the cursor is elsewhere.
- **`Esc`** takes the marks away, then goes to the mag list, then to the dashboard.
- **`n`** goes on to the next mag with unlogged clips when this mag has none.
- **A complete mag takes corrections, but shows them:** it says "Complete, edited after" (`!` in the mag list, and in `magvault logging`) until it is signed off again with `c`. A note is no edit. serve records it (`mags.logging_edited`).
- **More animals are in the clip's name:** the first two joined with `+`, then how many more there are: `Wildlife_Lion+Plains-Zebra+1_Wide_014`. People stay with the first one.
- **The search forgives:** spaces may be left out (`wilddog`). When nothing has what was typed, names one letter away are shown as near it (`lino`, `liom`). A group found by its scientific name comes after the animals of that name.
- **Suggested values are in brackets**, `(Wide?)`, so they do not look saved. A text that is cut off ends with `…`. `x` discards a typed text; `d` only opens the description.

Settled while building step 2 (from 25 December 2026), the clients:
- **The catalogue copy for clients** is put in `answers/`, beside the lists they read already, so a client key needs no new right on the server. The gate lets a key copy that one file from there. It holds the names of people, as `people.txt` beside it does.
- **The general catalogue names nobody:** an interview's name leaves the person out there (`Interview_Tight_003`), and the notes carry no author.
- **One Logging screen** for the server and the clients, the same keys on both. On a client `Esc` never waits: a change is in the client's outbox before the screen shows it, and goes out by itself, also from another screen.
- **What serve refuses stays** in the client's outbox with the reason, and no longer shows as logged. `magvault logging outbox` lists it; a person sends it again or drops it.
- **serve takes the claim with the first value,** when nobody has it, for an account on the server as for a client key. The client also claims the mag before it sends, so it knows at once who else has it, and renews the claim every 15 minutes while the mag is open.
- **A claim ends for everyone** when the mag is marked complete. `u` lets only one's own go.
- **The animals come from the client's own package,** not from the catalogue as D42 has it: the list is bundled with every Magvault (D61), so a client logs with the list of its own version. The people and locations come with the catalogue.
- **The screens say "being logged by you"** for one's own mag, and the name for another's. Only one's own shows `u`.
- **serve tells what happened while it was stopped:** a claim made or run out meanwhile gets its event when serve starts.
- **serve keeps its answers to clients 30 days.** A client that was away for longer sends its last changes again, and they are applied again.

Settled while building step 3 (26 December 2026), the player and the proxies:
- **MagPlay starts with the client's Logging screen** and ends with it. Without it, or when it stops, logging goes on and the Player pane says why; `Space` starts it again.
- **What a proxy needs is only its file.** The cache has the server's own tree. "As you play" fetches the selected clip's proxy and the next three.
- **The cache holds 50 GB** unless Settings say otherwise. When it is full, the mag opened longest ago goes. The open mag, a mirrored one and those being logged here never go; when only those are left, nothing more is fetched and the pane says so.
- **Only folders Magvault made in the cache** are counted or deleted. Anything else a person puts there stays.
- **A proxy encoded again** on the server replaces the one here: each is looked at once in a run.
- **One that does not play** is fetched again whole. If that one does not play either, serve is told (`proxy-fault`), writes a `problem` event and a WARN, and changes nothing else.
- **Keys pressed in MagPlay's window** do the same as here. While a text is typed they all come to Magvault. `Ctrl+C` there closes nothing here.
- **A clip plays by itself** only when `logging_autoplay_seconds` says so; it is off.
- **The sound choice** (`.`) is for listening only: it stays from clip to clip and is never saved.

Settled while building step 4 (from 26 December 2026), SpeciesNet's suggestions (D31) first:
- **The folder is `imports/` in the event folder** (D42), with the events folder's group. There is no `imports:` root in `path.conf`; an install without an event folder has no imports.
- **An animal that is not on our list,** or is no longer picked, is passed over and named in the log. It does not refuse the file: SpeciesNet knows more animals than the southern Africa list. The value may be an id or a name.
- **A value without a confidence** (`-`) counts as sure.
- **What is offered is in the database only while the file is there** (tables `imports` and `import_values`, schema 17). Clients get it with the fuller catalogue.
- **`y`** puts the sure animals (0.80 and over) on the selected or marked clips; when none is that sure, the surest one. It is an ordinary change: `Ctrl+Z` takes it back.
- **`i`** in the mag list, on the server only, shows the whole mag: `Space` leaves a clip out, `+` `-` change how sure it must be, `Tab` goes to another tool's import, `Enter` applies. The command is `magvault logging import <mag>`.
- **The shared keys (D8):** `PgUp`, `PgDn`, `Home` and `End` move in every list, and `?` is the help beside `F1`. Beside a typed filter, `Home` and `End` stay the text's. No screen has numbered panes or tabs, so the digits and `[` `]` do nothing outside Logging.
- **No digits for panes** (owner, 26 December 2026): D8's `1` to `9` for numbered panes is dropped.
- **No animal is added on the server** (owner, 26 December 2026), as D10 had it: the list is the truth and comes with updates (D61). A missing animal goes into a note.
- **The picker shows the animals last picked on that computer first** (owner, 26 December 2026), the last eight, then the project's most used, then all. On the server each account has its own. Nobody sets a project's expected species (D10, D39).
- **The soft lock runs out** (owner, 26 December 2026) after 30 days. A person sets it in the Library and names the production; taking it off sooner needs a reason. **It is built after alpha** (owner, later the same day).
- **On a client,** a mag's proxies are fetched once the mag list rests on it for a moment, or it is opened. The client remembers its own name, so `u` knows whose mag it is before the server answers.
- **serve reads the file again** when it applies it, and refuses when it is not the one that was shown. A client key cannot send this request.

### D61. The species catalogue is SpeciesNet 4.0's, with its ids (decided 2026-12-25)

Decided on 25 December 2026, for the point D28 left open:

- **The list** is the one of SpeciesNet's 4.0.1 model, which the wildlife pipeline runs. It is checked against that machine's copy afterwards.
- **An animal's id is SpeciesNet's own id,** so Magvault and the photo pipeline mean the same animal by the same id. A corrected name breaks nothing.
- **Checked at the source** (`github.com/google/cameratrapai`): Apache License 2.0, no notice file, and every one of the 2,498 labels starts with a UUID. The licence goes with the list, and the About page names it.

Settled while building it:
- **Both lists of release 4.0 are taken,** the model's labels and the wider taxonomy, because SpeciesNet also answers with a broader group when it is not sure. That gives 3,531 animals and groups. "Blank", "human" and "vehicle" are left out.
- **Three animals have two ids** in SpeciesNet's lists. The catalogue has each once and takes both ids.
- **The ids hold within release 4.0 only.** Release 4.1 has other ids for 569 of the labels, with a conversion table. When the pipeline moves to 4.1, the ids stored on clips are converted with that table; the new list is never simply put in place of this one.
- **Other names** people use here ("painted dog", "blue wildebeest", "dassie") are the list's other names, for the picker's search. Some of SpeciesNet's names are French or Spanish; they stay as they are.
- **Gaps:** SpeciesNet 4.0 has no lechwe, okapi, mandrill, gelada, addax or southern reedbuck. The owner wants its list merged with the Mammal Diversity Database and AviList (25 December 2026). The merged list is the **Painted Dog species list**, kept in a repository of its own, and holds only southern Africa's animals for now.
- **Newer versions of the list come with Magvault's own packages** (the owner, 25 December 2026): the list is bundled, and Magvault never fetches one, from git or anywhere else.
- **What the list is for** (the owner, 25 December 2026): one constant name for each animal, for the loggers and the Library. Adding an animal only adds a choice. A removed one is no longer picked, but stays in the list, so old clips still show its name. A released name changes only to fix a mistake. **Our list is the truth:** when a source (SpeciesNet, the Mammal Diversity Database) renames an animal, our name stays unless the owner decides otherwise.
- **Its file** is `painteddog-species/1`: `key: value` lines, then five fields per animal. Magvault skips a key it does not know. An animal that is no longer picked has a line `not-picked: <id>`. The list rolls forward with a build number (`20261225.2`), which the About page shows with the sources and their licences.
- **It is in Magvault** (25 December 2026) in place of SpeciesNet's own list. To take in a newer build, copy the files of its `release/` folder into `share/species/`. A clip logged with an animal from outside southern Africa shows that animal's id until the list has it.

### D62. The road to alpha (decided 2026-12-26)

The owner's decisions of 26 December 2026, after a review of the whole project:

- **The whole core is built before alpha,** so it is tested as one. The core is Logging, photos (Phase 8b), the installer, the package and ZFS on the server (Phase 9), and one account per person (Phase 10). Extras wait: the soft lock, the encoder split (D55) and the polish of Phase 6.
- **The order:** the five safety gaps the review found, Logging, 8b, 9, 10, a usability review, one test of everything on the test server, alpha, beta. `STATUS.md` says how far it is.
- **Alpha** is on the alpha server with real cards, while the old system is used beside it. **Beta** goes live on production. The rest of D43 stands.
- **One Claude builds.** Other bots only test or review.
- **Hardware tests are kept in `odofad/test-evidence`:** the plans, the reports and the evidence. The plans of before stay in `docs/tests/plans/`. The suite in `tests/` stays with the code.
- **Easy to use, the Apple way:** Magvault picks the best way and says what it is. A setting or a question is added only when the person's answer really matters. The usability review checks every screen for this.
- **`dev` is for stable code:** one squashed commit, without the test evidence, through a pull request. The builder may merge it once the code is stable and passes its tests (owner, 26 December 2026), without a yes for each merge. Daily work goes to `dev2` after each tested batch.
- **A reviewer checks each push** against the rulebooks and files issues; it does not code. Of the old rule breaks, only the failed reads on the data paths (ingest, zmag copies, database restore, the root helper) are fixed before alpha; the rest waits until after (issue 44).
- **Tests on the test server need no yes of their own.** The plan is written first, then the test runs. The limits on machines, drives and `zpool` stay as they are.

The five safety gaps, as they were closed (issues 16 to 20):
- **Verified means on the drive** (gap 1). Before the check, the copy is written out to its drive (`syncfs`), and each file is read back from there, not from memory. This holds for staging, field sets, the server, exports, zmags and cold pulls. ZFS may still answer from its own cache; it checks every block by itself.
- **A zmag copy that cannot be read** is treated as a damaged one (gap 3): it no longer counts, and it is made again. An error keeps its kind when words are added to it, so a disk error is answered as `failed`, not `refused` (issue 21).
- **A lost database comes back** (gap 2). serve copies the database once a day (14 kept) and before every upgrade of its schema (5 kept; without the copy there is no upgrade). The newest daily copies are on every mounted zmag too (3 kept). Each copy is read back whole before it counts. `magvault database restore` takes the newest good copy and then every mag card written after it, on the server and on the mounted zmags: new mags are adopted with their numbers, projects, logging and notes, and the finished copies on a zmag count again from its manifest. With no copy at all the cards alone make the database; what no card has is then lost: requirements of real projects, export lists, closed projects and the "logging complete" marks. The old database is set aside, never deleted, and no mag is changed. The lists beside the config (people, locations) are not in the database and not in its copies: the installer (Phase 9) copies the system files.
- **`reconcile --all`** reports a file or a mag it cannot read and goes on with the rest (gap 4).
- **A failed read never passes a check** (issues 40 to 44). The list of damaged mags is not replaced while it cannot be read; the health file says when that list, the ZFS pools or a dataset's sharing cannot be read. A restore from a file whose name does not say when it was made lets every mag card win, and a card without a readable time is named. A restore also refuses when it is not known whether serve runs. The root helper refuses when it cannot read what is mounted or what a drive holds, and a field set is not cleaned when a drive's folders cannot be listed.
- **Warnings about a mag's safety stay** until the problem is solved (gap 5). Auto-backup tries a failed copy again after a day. A mag still without two zmag copies 7 days after its ingest is a problem in the health file.

### D63. Fewer choices: what the design review settled (decided 2026-12-26)

The owner said yes to these seven points of the design review (Forgejo issues 24 to 31, label `design`). They change older text in this file where it says otherwise.

1. **No typed commands, also for the admin.** The one exception was bringing back a lost database; it has its screen since D76.
2. **Format, gamma and gamut are plain facts on Ingest,** from the card and the camera profile. They are asked only when Magvault cannot tell.
3. **Staging is always cleaned** once two verified copies exist, never before. The switch that turns this off goes.
4. **`x` takes away, on every screen,** and always asks first. `d` is never an action. Logging uses `x` for the note and `d` for the description today; which letters they get instead is still open (issue 29).
5. **Once the installer exists, Settings shows the folders as facts** and no longer edits them (Phase 9). A pool that was moved is the installer's "adopt" (D19).
6. **Auto-backup to zmags is always on,** with no switch.
7. **For alpha the Encoder is a status screen** with pause and retry only. New jobs and priorities wait for the encoder split (D55).

Built on Ingest (points 2 and 3, issue 26, 26 December 2026):
- **Format, gamma and gamut** are read from the camera's own notes beside each clip (Sony's `CaptureGammaEquation` and `CaptureColorPrimaries`; the format from the clip files). What the camera's profile offers only once is a fact too. Else the profile's default is shown as a guess, and the row asks. On the command line the summary says "(from the card)" or "(guessed)".
- **Nobody picks targets.** The mag goes to local staging and to the field set when the card fits on them; to a field set alone when this computer has no room; to the server alone when neither has. With two field sets plugged in, Enter takes the other one.
- **Waiting mags are sent by themselves** when the server answers, with the progress in the header and every key free. A step a person starts comes first: the sync stops, and the mag it was sending stays pending. After a failure it is tried again in five minutes, or at once when the server comes back. One program on a client sends at a time (`<staging>/.magvault/sync.lock`).
- **One new card alone** is picked and read at once. A card that is pulled out is no longer the chosen one.

Built on the server (points 4, 6 and 7, issues 29 and 31, 26 December 2026):
- **One meaning per letter.** `x` destroys a snapshot, clears the recycle bin and retires a location, removes a mag from a project and deletes a temp project, as it already revoked, ejected and deleted profiles. `r` always reads again: a drive is replaced with `n`, a new drive in its place. The letters are in `docs/action-letters.md`, and a test holds every keys line to that table. Logging keeps its own letters until the owner decides.
- **Every mounted zmag fills by itself.** The `a` key, `magvault zmags auto` and `zmag_auto_backup:` are gone. An old `off` in the settings gets one warning.
- **The Encoder screen** pauses, and tries a failed job again (Enter). Cancelling, encoding again, priorities and jobs of one's own are commands only.

Built from the review of the smaller screens (issue 32, 26 December 2026):
- **`z` (send to a zmag) left the Library and the Project manager,** as every mag goes to the zmags by itself; one mag by hand is the Zmag manager's `c`. This ends D6's popup and D7's `z`; `magvault zmags project` stays.
- **One `e` in the Library:** the project in the projects pane, else the marked mags or the selected one. `E` is gone.
- **An export waits:** its state "warm" is "waiting" now. Warm and cold are said of mags only; a cold mag whose folder is still on the server is "warm & cold".
- **Export bins:** `Enter` opens the export's project in the Library; `e` and `l` are gone.
- The help texts say what a key does in a few words, and the Logs viewer says how long a file is kept without naming a setting.

Built from the review (issues 24, 25, 27): Logging's foot line says what the clip still needs; a change the server refused is shown with its reason, to send again or drop (`f`, on a client); a client's saved settings are in use at once, or as soon as a running step ends.

Settled by the builder with the review: on a client, pending mags go to the server by themselves when it answers, and one new card alone is picked and read at once. Nothing is copied from a card before a person says so.

**When:** after the hardware test of Logging's last step, before photos (8b); point 5 with Phase 9. Before 8b, 9 and 10 are built, the workflow planner and the designer draw their screens, and the owner settles them (issue 28). The builder puts the approved ones in `docs/mockups/` and builds from them.

### D64. The user workflows: what the owner settled (decided 2026-12-26)

From the workflow planner's proposals (Forgejo issues 33 to 36). Each is built with its phase.

**People and computers (issue 34, Phase 10)**
- There are four kinds of user: the person who dumps cards, the logger, the producer and the admin. One person can be several.
- A shared field computer connects as itself.
- The people with access and the people in the footage are two lists. The people in the footage keep their own, searchable list, beside the places. Someone in both has an entry in each.
- A new computer joins with a **one-time code**, not with a key on a USB stick.

**The installer (issue 34, Phase 9)**
- It is made for someone who can install Ubuntu and nothing more.
- The setup refuses any drive that holds something.

**Photos (issue 33, Phase 8b)**
- Every photo is logged before its mag is Complete, as with video.
- On a closed burst a rating goes to all its photos; picks are rated inside the opened burst.
- A photo mag says "Photographer" where a video mag says "Camera operator".
- From the designer's review (27 December 2026; the drawings are `docs/mockups/logging-photos.md`):
  - One layout, with the large picture; Space shows it on the whole screen, and every logging key works there.
  - The types keep the letter of their word on a photo (`l` Landscape, `b` Detail). A value goes only to the kind under the cursor, also when clips and photos are marked together, and the screen says what was left.
  - Every count is in photos; a burst adds all its photos.
  - No filter for clips or photos.
  - The terminal itself is asked what it can draw, through SSH too. Without pictures there are half blocks, and no warning.
- Settled by the builder: a burst is open while the cursor is in it, and closes behind it. Photos are read with exiftool, which the package depends on; without it they are still copied, checked and logged, by their names and without bursts. A picture is made only where the cursor rests, so a long list can be run through.
- Photos that were kept as "other" files before this become photos of their mag by themselves, when serve starts and the mag is on the server. They are numbered after its last clip, so no number changes, and a mag that was Complete stays so.

**Projects (issue 35)**
- A project keeps one frame rate. A card at a double of it meets the project without a warning (25: 50 and 100; 30: 60 and 120). Any other rate is still ingested, with the warning.
- A project made in the field takes its frame rate from the first card with video (D79).
- The Job card on a client is read only once a producer can open Projects there.
- A project may name the places of its shoot. The list is optional and never limits the picker: those places are offered first.

**Before the team leaves, and in the field (issue 36)**
- The client's dashboard has "Ready for the field". It says how many places and people this computer holds and when they were fetched, and whether the project's own places are among them.
- The field may make a place when nothing on the list fits, after a "did you mean" question. It is marked as from the field, and a producer confirms or merges it at base. The folder keeps the typed name. This changes D37 ("Locations come only from the server").
- **A card may be formatted** once Magvault dumped it and the mag is on at least two field drives or on the server. One copy on the computer is not enough. Ingest shows it ("Card dump status").

- **One Magvault window** (owner, 27 December 2026: "go with A and we will do a proper gui later once this main suite works"). On a client, Magvault opens as one window with a fixed layout that the package brings: the screens on the left, MagPlay on the right. A computer that only dumps or logs starts straight into it; on an Ubuntu desktop the Magvault icon opens the same layout as one window, once a check on the stick shows that it works there. The workflow planner draws it and the designer reviews it before it is built. A graphical client for logging comes after the alpha test. For alpha, two packages say what kind of computer it is: one makes it start straight into Magvault, the other adds the icon to an ordinary Ubuntu. An installer stick comes later (owner, the same day).

**What a screen says (issues 38 and 49)**
- Every date a person reads on a screen is `27 Nov 2026`, and the setting for the date's form goes (owner, 27 December 2026). Files, logs and the wire keep ISO. Built with the look of the screens (issue 38).

**High quality proxies**
- H.264 only since 29 December 2026 (D82); before that, HEVC or H.264 was to be chosen when they are asked for. Probably only certain projects need them; without a request none is made.

### D65. The look of the screens (decided 2026-12-26, reviewed 2026-12-27)

The owner asked for prettier screens; the workflow planner drew them and the designer reviewed them (Forgejo issue 38). There is one look, without themes or colour settings.

- **Eight colours**, each with one meaning: the ground, text, quiet (labels and hints), line (borders), accent (where you are), good, look and stop. Magvault paints its own dark ground, so it looks the same in every terminal. The dark look is tried outdoors on a field computer in the alpha test before a light one is considered.
- **Twelve rules:**
  1. Values are bright, labels are quiet.
  2. One thin rounded border; the pane in use has it in the accent.
  3. The selected row is a bar across its pane, and keeps its `▶`.
  4. A key is bold and its word quiet, with a gap between keys.
  5. The last line says what comes next, three to six keys; F1 has them all.
  6. Every state has a mark and a word, never a colour alone: `✓` done, `●` now, `○` not yet, `!` look, `✖` failed, `◐` partly; the stars of a rating are `★` and `☆`.
  7. Column heads are small quiet capitals, numbers stand right, progress is one thin line.
  8. No themes.
  9. A line that needs a look has three weights: the mark `!` in the look colour, the fact in the text colour, and what to do quiet with its key bold. No word is ever drawn in the look colour; a test counts them on every screen.
  10. The look colour is only for what needs the person. A normal, safe state is quiet, however unusual its word: "cold" is quiet, like "here".
  11. A key hint looks the same wherever it stands, and stands in one place: a pane does not repeat what the last line shows.
  12. Every question is answered with Enter or Esc, and Enter says what it does ("Enter delete it   Esc not now"). Any other key does nothing. Only a real choice between two ways has two letters.
- **Terminals with less:** the nearest of 256 colours (most terminals through SSH), then the terminal's own sixteen on its own ground, then none (`NO_COLOR`, a serial console), where the pane in use gets a double border and the selected row is reversed. The layout is the same in all.
- **A mag's name on a screen** is `27 Nov 2026 · Lions At Home · FX6 · Mag 03`; in a list the same parts stand in columns. Files, cards, logs, the catalogue and what a command prints keep D2's form. Searching finds both.
- **Every screen is tested** at 150x42 and 120x36: closed borders, nothing over a border, columns lined up, widths as they are displayed.

### D66. A cold mag back with one key, and the damaged mag screen (decided 2026-12-27)

Two screens take the last typed commands for footage away from the admin. The drawings, their rules and the designer's review are on Forgejo issue 53.

- **Bring a cold mag back** with one key on the mag in the Library. It uses the request an export already makes, so there is one way a mag comes back. In alpha.
  - A person's request does not run out after seven days, as a program's does; `x` on the same row cancels it. A producer may ask too. `zmag/asks.rs` owns the request for the Library, an export and a program.
- **A damaged mag** has a screen that shows which copies are good and puts the good files back, at least from a snapshot or a docked zmag. In alpha.
- **When a damaged file may be put back.** Two lists were made in the first read of the card: the catalogue's SHA-256, and the C4 in the ASC MHL in the mag's folder (ASC MHL has no SHA-256). They cannot be compared with each other, only with a file. So each file is read once for both hashes, and this table decides, and nothing else:

  | The file on the server | What it is | What the screen offers |
  |---|---|---|
  | matches the catalogue and the MHL | good | nothing |
  | matches the MHL only | the catalogue is wrong | the record put right, if a docked zmag holds the same file |
  | matches the catalogue only | the MHL is wrong | nothing; it says so |
  | matches neither, cannot be read, or is missing | damaged | a good copy, if there is one |
  | is on neither list | not from the card | nothing; it is named and left where it is |

  **A copy of a file is good only when it matches both lists**, never because it equals another copy. A copy that matches one of them shows that the lists disagree: nothing is offered. When the mag's own MHL is gone or does not match its chain file, the MHL beside the copy takes its place.
- **A wrong record** (added after the test of 27 December, where the only way out was to put an old database back). The file is good and the catalogue is what is wrong, by the card's own list. Enter puts the size and SHA-256 of that file in the catalogue right, after one question, when a docked zmag holds a copy that matches the card's list too. A snapshot does not count: it holds the server's own file, not a second one. Without such a zmag nothing is offered. It never happens by itself, not when a zmag is docked either. No file is touched; the log names each file with its new SHA-256. The owner agreed to this rule on 27 December 2026.
- **How it is put back.** By serve, after one question and without a password. The good file is copied beside the damaged one under another name, written out to the drive, read back and hashed; only then is the damaged file moved aside and the new one given its name. From a snapshot it is a copy of that one file, never a rollback. The damaged files wait outside the mag's folder, on the same dataset, until the whole mag has checked out.
- **While a mag is damaged** it is not exported, not copied to a zmag, and not deleted from the server or a zmag. It can still be logged. The snapshots of the mags stay too, those the nightly run would remove among them: the good files may be only there. A pool with errors is said first, above the copies. There is an event when damage is found and one when the mag is mended, and a command does what the screen does.
- **The card's own list is checked with the mag** (added after the test of 27 December): a list that is missing, or not the one its chain file names, is an integrity problem like a damaged file, and is put back like one.
- **Making room when the server fills** stays after alpha.

### D67. The one window on a desktop (decided 2026-12-27)

Tried on an ordinary Ubuntu desktop, 27 December 2026: Magvault on the left and MagPlay on the right, in one window, draws well there. The owner on how it opens: "full screen or the terminal x click".

- **It fills the screen**, on a person's own computer as on one that only dumps and logs. The way out is Magvault's own `q`. On a person's own computer `q` leaves at once; "Log out / Shut down" is asked only where nothing is behind Magvault.
- **Closing the window any other way** (a × click, Alt+F4, the dock, logging out, a dropped SSH session) is as safe as `q`. The step that runs is stopped as an abort stops it, and waited for: nothing half copied is counted as a mag or left behind, and the log says what was stopped. The player ends with Magvault. What was entered in Logging was saved as it was entered; text still being typed is saved too (below).
- **The package** brings the layout, which ends itself when its window goes, the name "Magvault" and the rhino for the dock, and a font with which 120 columns fit beside the player on 1920 x 1080. Nobody sets any of it (Phase 9).
- **Closing saves what is being typed** (owner, 27 December 2026). A description, a note or a name still being typed when the window closes is saved, also when the terminal or the SSH session is lost. The designer's conditions: it goes through the same save as Enter (the same checks and log line, and Ctrl+Z undoes it next time); typed fields only; Esc still throws the text away; and when the save cannot finish within the close's wait, the text is kept and shown when that photo or clip is opened again, never dropped in silence. Built 28 December: on a client the text goes into the outbox, which waits for nothing and which every start sends on; on the server it goes to `serve` as any change does. What the clips had before is in `logging-closed.txt`, so that Ctrl+Z works the next time that mag is opened. A note is only ever added, so it has no Ctrl+Z.

### D68. Setting a server up: how it is built (2026-12-27)

The planner's workflow (Forgejo issue 34), the designer's conditions, and the builder's choices inside D15 to D21, D32, D33 and D52. Drawn in `docs/mockups/setup.md`.

- **Two packages for the server's computer**: `magvault` (the program, its manual) and `magvault-server` (the accounts, the unit, the root helper, sudo's rule, the role). They install nothing that has to be typed after them. serve waits until there are settings.
- **`magvault` opens the setup by itself** on a computer with the server's package and no settings. It lists empty drives only, proposes every one of the most common size, and offers no layout. `erase 6 drives` is typed back; the password is asked once, and also opens the dashboard at the end. `magvault install` is the same from the command line.
- **Each step is one verb of the root helper**, and each looks first whether it is done. A setup that stopped, at any step, goes on there the next time; no drive is erased twice. The file that names the settings comes with the last step but one, so a half-made server is never opened as a whole one.
- **A drive's own health** (SMART) needs root, so it is checked after the password and before anything is erased. A failing drive is taken out of the proposal, and the words are typed again.
- **An older server is brought up to date where it is** (states C and D of issue 34). It is one whose service still stands in `/etc/systemd/system`: that is what "set up by hand" is read from, and the last step but two takes it away, so an update that stopped is found again. The archive's own account does what is the archive's (`magvault upgrade <step>`): the database is copied and the update tried on a second copy, a client key with a role's name is renamed, and the old shipped sound of the 320p profiles is changed. Root does the rest, and moves what the package replaces to `/var/backups/magvault`. sshd gets the one file a new server has, for the accounts that are let in, and the others are left alone (D81). Tried from a version of 20 December (schema 5) with a mag in it.
- **An administrator acts for the archive.** The root helper takes a member of `magvault-admins` for the account `magvault` where it asks whose folder something is.
- **The settings are the only owner of paths.** `/srv/magvault` is where a new server is made, and is named in one file (`src/shared/setup_rules.rs`; measure `server_folder_by_name`). An older server keeps its folders where they are, and nothing offers to move them.
- **The database is a dataset of its own**, snapshotted every hour and kept for 48 hours, then one a day for 30 days (D18). Mags and proxies keep their nightly snapshots, seven of each.
- **The bridge.** A server's archive belongs to the account `magvault`, which has no password and cannot log in. The person who sets the server up joins the group `magvault-admins`, and sudo's rule lets that group run `/usr/bin/magvault` as `magvault`: Magvault, and no shell. Magvault asks for their own password in its own popup. The log names who opened and who closed it, and root's actions name the person. An action that needs root (a zmag's pool, say) asks for that same password: the program the person opened stays outside the bridge, as themselves, and runs the root helper for the screens inside (D70). A server set up by hand, whose account has a password, works as before. It was to go with Phase 10; its security review keeps it, for administrators only (28 December 2026, D72).
- **Owner, 27 December 2026:** the setup of a new server on real empty drives is tested as part of the alpha's deployment, not before it.

### D69. A pool moved to another server: how it is built (2026-12-27)

The builder's choices inside D18, D19 and D68, for the journey drawn on Forgejo issue 34. Screens: `docs/mockups/setup.md` §5.

- **No copy of system files, but a record.** D18 kept a copy of the system files on the pool, to put back "what the package does not make". Since D68 there is nothing of that kind: the package and the setup's steps make every one, and make them again on the new computer. What cannot be made again is which number was whose, so serve writes that: `server.txt` in the config folder (`magvault-server/1`): the computer's name, when serve last ran there, the version, the schema, how many mags, projects and clients, and the numbers of Magvault's accounts and groups. Written at its start, every hour and when it stops. It holds no secret.
- **Found without a password, looked into with one.** A closed pool named as the setup names one (`vault`, `vault2`) opens the panel. With the password the root helper opens the pool read only, below `/run`, reads the record and closes it: not a byte on the drives changes. A pool without a server's mark, a pool of a newer Magvault, and two servers' pools at once are refused in words.
- **Opened by force, once.** A server that broke never closed its pool, so ZFS takes it for one in use. The person has read whose it is and that the old server must not use the drives meanwhile; then it is opened with `-f`. Before anything is mounted, every mount point it brings is checked to be in `/srv/magvault` or `/srv/exports`.
- **The files are given to this computer's accounts**, by number, with the ACLs' entries: the accounts keep the numbers Ubuntu gave them here. What is of nobody Magvault knows becomes the archive's, and its ACL entries go, since that number may be anybody here. Where old and new numbers cross, it goes by numbers nobody has, in two passes, and may stop at any file. No file's content is read or written.
- **No sharing comes along** (28 December 2026, Forgejo issue 68). `sharenfs`, `sharesmb`, `setuid` and `devices` are switched off on every dataset before anything is mounted, as `exec` is: a child keeps its own setting whatever its parent has. The switches are the zmags' (`SAFE_PROPS`). When the old server shared a folder, the screen says which, beside that step.
- **The people keep their access** (28 December 2026, D72). Their accounts are made before the files are given away, with the numbers they had, and "Everybody has their access again" is a step after the administrator's.
- **Then the setup's own steps**, so a move that stopped goes on like a setup that stopped. The database is copied and an update tried on the copy first.
- **Not taken over:** other programs' read access (their accounts are not there yet: Settings gives it again), and the old computer's name and address, which the clients know (docs/sop/set-up-a-server.md).
- **Not built:** a pool that a server set up by hand was on. It has no mark and may hold other things; Magvault leaves it alone.

### D70. What the server asked of the admin, and does by itself now (2026-12-27)

The builder's choices for Forgejo issues 52 (the designer's list of what the server's procedures still made a person do) and 30 (Settings), with D16's Storage block.

- **A root action over the bridge.** The program a person opens on a server stays outside, as that person, while the screens run as `magvault` behind it. The two talk over a socket with no file, each checking by number who the other is. For a root action the inner one hands the password and the helper's arguments over, and the outer one runs the root helper through `sudo`, as always with the password every time. So a person's own password is enough for everything, and the log names them.
- **The Dashboard** has three blocks. *Status*: the health lines in plain words, footage at risk first, and under each what to do with its key (`tui/server/plain.rs`, the same table as `docs/sop/server-health.md`). The health file itself keeps its words: other programs read them. *Still to do*, on a new server only: let the first computer in, make two zmags. *Storage*: the drives, the newest copy of the database, the mags here and cold, the zmags.
- **`o` starts the server again** (the root helper's `serve-start`): its own pool is opened when it is closed, the folders are mounted, the service is started. When it stops again, its last words are on the screen. It never opens another server's pool: without `-f`, and only when the pool's record (D69) names this computer. When the drives are closed even the settings are away, so `magvault` alone offers the same before anything else, and never the setup of a new server.
- **A docked zmag is taken in by itself.** The package's udev rule sees a drive of a zmag and starts `magvault-docked.service`, which waits until every drive of it is here (two minutes at most) and then does what `i` does. One with a drive missing is left for a person. An ejected zmag stays ejected until it is plugged in again. A zmag that was filled by a server where the account `magvault` had another number is given to this one's.
- **The server's own drives** stand first on the health screen (`z`, then `p`): scrub, SMART and a new drive in a failed one's place work there as for a zmag. The health file watches that pool too, and says when the database had no hourly snapshot for 25 hours (the Dashboard is amber after 2).
- **A new zmag's role** is proposed: the one that is missing, else the one with less room.
- **Settings shows the folders as facts** (owner, 26 December 2026). `magvault settings set` stays for a server that was set up by hand.
- **What a zmag survives is said** (the designer's conditions, 28 December): the Zmag manager says of each zmag here how many drives may still fail, and a new one that is smaller than the largest zmag of the other role says so before anything is erased. A mag always goes to a zmag of its role with room for it, so a small backup never stops halfway. A zmag there is, is never offered another layout.
- **The layout of a new zmag stays a question** (owner, 28 December 2026): with 4 to 6 drives `l` says whether one or two may fail, in those words and with the room each gives, and one is chosen already, as the zmags there are. For another count nothing is asked; `magvault zmags create --layout` still takes the others of D33. The designer had proposed to drop the question. The archive's own pool is not a zmag: the setup makes it raidz2 from 4 drives and asks nothing.

### D71. A client's one window and its packages: how they are built (2026-12-27)

The builder's choices inside D67, with the planner's page and Forgejo issues 58, 59 and 63. Drawn in `docs/mockups/window.md`.

- **Two packages for a client.** `magvault-desktop` adds the Magvault icon to an ordinary Ubuntu. `magvault-field` is for a computer without a desktop, which starts straight into Magvault. Neither goes together with `magvault-server`. Nobody types anything after them: the first start makes the person's folders (`~/magvault`). Cards can be copied once the computer has seen its server, which has the list of places; joining is the admin's to do until Phase 10, and the dashboard says so.
- **sway draws the window**, inside the desktop's or on the whole screen, with foot as the terminal. Both come from Ubuntu. Magvault speaks to sway over its own socket; no key belongs to sway, so none is taken from the screens.
- **The terminal gets the characters the screens are drawn for** (120 x 36, and 150 x 42 from 2560 pixels wide), with the text as large as 63 % of the width allows. The player has the rest, from the first screen on. Where a character would be narrower than 8 pixels (a small laptop), the screens have the whole window and the player is behind them. When the window goes to another screen everything is fitted again: the terminal keeps its text size, so sway draws the whole window larger or smaller (28 December).
- **`F11` shows the video large, and back.** Not `f`, which is a letter of Logging's; in the large video `f` and `Esc` lead back too. The logging keys work there. A key that opens something to type or pick brings the screens back first, so nobody types into what they cannot see. On a small screen a clip that begins to play is shown large by itself.
- **Closing the window in any way ends all of it** (D67): the terminal is told, Magvault stops the running step and waits for it, and the player goes. Magvault that stopped with an error stays readable until Enter.
- **Without a desktop** `magvault-field.service` runs the window on the first screen, as the person Ubuntu's installer made. It starts again when it ends, so there `q` asks: shut down, restart, or stay. Cards and drives are opened by `udiskie`, as a desktop would. The other screens (Ctrl+Alt+F2) still give the admin a login. A monitor that goes off stops nothing.
- **The computer stays awake while a step runs**, with the lid closed too. Ubuntu puts a laptop on its battery to sleep after 15 minutes, in the middle of a card. The system is asked so that it never asks for a password itself (over SSH it would, across the screen). Where it does not allow this without one, the step runs all the same and the log says once that the computer may sleep (Forgejo issue 99).

### D72. One account per person: how it is built (2026-12-28)

D32 and D64 as they stand after the security review (`docs/audits/phase10-design-review.md`), which the designer and the code reviewer read (Forgejo issue 34). The review holds the reasons; this is what is built, and in what order. Each step is tested on the virtual machines and goes to `dev2` by itself; a server goes on working for the clients it has after every one.

**What changes in D32 and D68**
- The bridge of D68 stays for administrators. A second group with rights on nearly every folder would protect nothing, as an administrator can do it all through the root helper.
- `n`, `e` and `x` on one screen, **Access**, replace the Key module. A computer joins with a code; no key is generated, pasted or carried.
- The administrator's own screen makes the code and keeps its secret in memory; serve never has it. Closing the screen ends the code, and nothing has to be cleaned up after a crash (28 December, while it was built; the review's §3 says how).
- The owner's answers, 28 December 2026: no home folders until there is something to keep in one (D32); Magvault's own file for sshd on the test server, for Magvault's accounts only. The alpha server is asked for again.

**The order**
1. *Built 28 December 2026.* The gate opens no database; the clients' account loses its right to read it.
2. *Built 28 December 2026.* **The record of who has access**: `users.txt` in the settings (`magvault-users/1`), its owner `src/access/`, with the rules for a name and a number in `shared/`, so that the root helper checks by the same ones.
3. *Built 28 December 2026.* **The root helper's verbs**: make a person, a computer's folders, the two flags, a password, take away. A new administrator types a password of their own on the server's Access screen (`p`), twice; only an administrator has one, and it goes when they stop being one. The group `magvault-clients` for what every client reads; it writes the loggers' claims and nothing else.
4. *Built 28 December 2026.* **Logging in as oneself**: the login shell, sshd's block, the key lines, the gate as the person's account. The old shared account works beside it.
5. *Built 28 December 2026.* **Who sent a request**: a producer by the system's group, never by a list in the settings. `producer_keys` still counts for a key of before, and goes with the last of them.
6. *Built 28 December 2026.* **The join**: the code, the slow function, the door, the words, `magvault access` and `magvault join`; "Access" on the server and "Welcome" on a new client. A computer that joins loses its key of before, found by the computer's name; the administrator reads that before letting it in.
   - *The door is seen, not taken for open* (28 December 2026, Forgejo issue 70; the designer's three points). sshd is asked each time whether it would take the keys of a person's account and of the join account, and reads its settings again each time. When the admin's own SSH settings name who may log in, Magvault leaves them as they are and says what to add: at the setup's step, which then says "not yet" and holds up nothing else, in "Still to do" on the dashboard, and in the place of a code, which is not made while the door is shut.
   - *Nothing for the network before the door is seen open* (28 December 2026, Forgejo issue 71, from the built code's security review; the designer's rule). A code, an account and a password are given only after sshd has read Magvault's lines again and shows that it keeps to them for these accounts: the key only, no password, no forwarding. For a password that is asked for the very account. Until then the answer is the line of "Still to do". sshd reads the lines also when something else keeps the door shut, so that nobody whom its own list lets in is without them.
   - *A new password goes to the root helper by its name* (the same issue). It came as the second line, after sudo's; where sudo asks nobody, the first line was still there and was taken for it. The helper takes the last line only when it is named as the new password, and sees that another one is kept before it says so. The command line takes a new password from the keyboard only, never from a script's input.
7. *Built 28 December 2026.* **The server's screens from a client**: "Archive server" on an administrator's dashboard (`a`), the gate's word `server`. For administrators only: a producer changes the projects on the Job card, and screens of their own on the server would need the right to read the whole database, which step 1 took from every client.
8. *Built 28 December 2026.* **A moved server and an older one**: the people come back with their numbers and what they may do, as a step of the setup (`setup-people`); somebody whose number is taken on the new computer is named and let in again by hand. A password is not on the pool, so an administrator types a new one. The shared account of before needs no closing: once its last key is gone, sshd is given none for it.
9. The procedures and manuals with the docs thread, the built code's own security review, and the short test on the test server.

### D73. This computer: facts, and one pick (2026-12-28)

From the usability review before alpha (Forgejo issue 76). The client's Settings asked for six typed values that a person cannot know. It is now called **This computer** and has no typed row.

- **The server is a fact.** Since D72 a typed name reaches nothing; `c` connects to another server with a code.
- **Magvault decides how much room proxies may take:** a fifth of the room on their disk (what is free and what they take already), at least 20 GB, while 50 GB stays free for cards, and never less than 2 GB. It follows the disk, so cards that come in push old proxies out. `proxy_cache_gb` in the file still sets it.
- **Proxies come as clips are played.** `whole-mag` and `mirror` stay in the file and on the command line, not on the screen.
- **One pick:** whether a clip plays by itself, after 1 or 3 seconds, or not. It is saved at once.

### D74. One small package to double-click (2026-12-28)

Issue 75. Nobody types a package source or a key.

- **`magvault-setup` holds the package site's address and its key,** and nothing else. It is opened with a double-click, or installed with `apt install ./magvault-setup.deb`. Magvault itself comes through apt (the owner's rule).
- **What the computer becomes.** With a desktop it is a person's own computer. Without one, one question is asked: it keeps the archive, or it copies cards and logs. Where a Magvault package is installed already, nothing is changed.
- **A service does the work** once apt is free, waits for the internet, and tries again every 20 seconds until it worked. `magvault-setup` shows how far it is, as an icon on a desktop and as a command elsewhere, and opens Magvault at the end. It never waits for something that is not under way (issue 80): where Magvault is there already it says so and opens it, an installation that was not started is started, and a line that stays the same says for how long.
- **`--no-remove`:** the installation never takes a package away.
- **The server's own screen opens Magvault** for a member of `magvault-admins` or `sudo` who logs in there. Leaving Magvault logs out; `c` opens a command line. Nothing changes over SSH.
- **A changed signing key** is the one case that needs care: the setup package that carries the new key has to come out while the old one still signs.

### D75. A place made in the field (2026-12-28)

The owner's rule of issue 36, built. A card is never held back for its place.

- **Ingest on a client:** Location is one line to type in. The places narrow as a name is typed; the ones a letter away stand under "Did you mean"; what is on no list stands last as "a new place". On the command line, `--location <name> --new-place`; without `--new-place` a name on no list is refused, and the near ones are named.
- **It travels in the mag card** like any location, so a set of field drives carries it too. The client offers it for the next card, also before it met the server.
- **At the server** it joins `locations.txt` with the mag's commit, as `from the field`, and every computer offers it. The Dashboard says that it waits.
- **A producer answers** in Locations and people: Enter confirms it, `m` merges it into the place it is. The mags and clips say that place from then on, their cards are written again, and a mag that arrives later with the old name follows. The folder keeps the typed name (D37).
- **A restored database** takes the location from a newer mag card, as it can change now.
- **A retired name** is not taken again, in the field neither.

### D76. A lost database comes back on a screen (2026-12-28)

Issue 72, point 11. The command of D62 stays for a script; nobody has to type it (D63, point 1 had this one exception, and it goes).

- **When the database is gone or cannot be read,** Magvault on the server opens on one panel in place of the dashboard: what is lost, which copy is the newest whole one, from when and where. Enter and the password bring it back.
- **Three steps that tick:** the database (`restore::run`, unchanged: newest whole copy, then the newer mag cards; the old file is set aside), the server is started, and every mag is compared with its card. A step that fails is tried again from there.
- **An empty folder is told apart:** then a drive is rather not connected, and the panel says to connect it first. Without any copy it says what no mag card has, and that a zmag may hold one.
- **It closes by itself** when the database is there again. Another account than the administrator's is told who brings it back.
- **Not covered:** damage deep inside a file that still opens while serve runs; the daily copy finds that and the health line says it.

### D77. The manual is inside Magvault (2026-12-28)

The pages of `docs/sop/` are built into the program, so they are there without the internet and are always those of the version in use. F1 on a screen gives its keys, F3 from there the manual at that screen's page, and Tab the contents. `magvault manual [<page>]` prints them. A new page in `docs/sop/` needs its name in `src/manual.rs`; a test compares the two.

### D78. Who does what (2026-12-29)

The owner's order: everybody does their own work, and the builder only codes.

- **The builder** writes the code on a side branch `build/<topic>`, runs the fast suite and pushes that branch.
- **The assistant builder** runs the full suite, the package builds and the hardware tests, does small and repetitive code on `small/<topic>`, pushes a passed batch to `dev2`, and merges stable code into `dev`. It changes nothing in a batch it tests: a failure goes back with the test's name and output.
- **The reviewer** reads every batch, **the designer** decides how things look and work before they are built, and **the admin** keeps the documents. A change of a document that belongs to a change of code goes in the same commit, by whoever writes the code.
- One batch at a time. A side branch is deleted once it landed on `dev2`.

### D79. Before the first-use runs: screen words, the stages of a pull, frame rates (2026-12-29)

The designer's design of issue 81, built in f042675 and c7b5d74. It needed no decision of the owner's beyond those it follows.

- **Screen words.** A screen says **Place** (was Location), **Unsorted** (was Unassigned) and **Projects** (was Project manager). Stored words, files, requests and the command line's output do not change. A compliance measure keeps the old words off the screens.
- **A pull shows its stages** in one row: copy from the card, check, send to the server, the server checks. The last two show only on the way to a server. Once the copy is checked, the next card can go in. A server that stops answering leaves the mag waiting; it goes on by itself. The direct route keeps the card to the end.
- **A mag put off by the next pull** is sent by itself after that pull. Sending one mag while the next is copied is for after alpha.
- **Frame rate.** A project takes its rate from the first card with video. The new-project form states it and asks only when the card's clips have more than one rate. A card of photos only asks none, and the project has none until a card with video; a producer may leave it empty. A rate that is set can be changed, not dropped. This replaces "FPS required".

### D80. Proxies are 8-bit 4:2:0, and nothing else (2026-12-29)

The owner's decision, so that a player can settle on one decoder. The cards keep the camera's own picture; only the proxies are meant.

- **Every proxy, 320p, HQ and custom, is H.264 or H.265 in 8-bit 4:2:0.** All were already; now nothing can change it. Main 10, which MagPlay's proxy sheet allowed for HQ, is out.
- **A profile names one of four encoders:** `libx264`, `libx265`, `h264_vaapi` or `hevc_vaapi`. Any other is refused when the file is read or saved: ProRes, for one, would have turned the picture into 10-bit 4:2:2 by itself.
- **`crf` is 1 to 51.** At 0, x264 writes a lossless kind of H.264 (High 4:4:4 Predictive) that few decoders take, also in 8-bit 4:2:0.
- **`tests/proxy-check.py` checks it** on the finished file: the codec, its profile and the pixels.

### D81. The update of an older server leaves it whole (2026-12-29)

From the test of the packages on the test server (Forgejo issues 86, 87, 88 and 90; the designer's decisions).

- **The settings move** to the place a new server keeps them, a dataset of their own beside the mags. They were in the archive account's home, which stays closed: a person who was let in could send cards and not log. They are copied, compared and read once more before the old place becomes a link, which the keys of the clients of before name. The old folder is kept beside it, with a note. No mag, no proxy and no database moves. The new folder has the rights of a new server's, whatever the old one's were: nothing closed stands above it any more, so others get nothing, in it either (but the two files a client's gate reads), and an account that the old folder named, such as the clients', may pass through it and no more (issue 92). Settings on a drive of their own, or in a folder that is somebody else's, stay, and the step says so.
- **A server from before the event folder gets one,** a dataset of its own where a new server has it, and `path.conf` names it (issue 93). Letting a computer in needs it. The service then moves the old folders for requests, answers and events there. It is the only line of `path.conf` that the oldest layout lacks; a test compares the two.
- **"Magvault is ready" is said only when a computer can be let in.** Else the last screen says that Magvault runs and that nobody can be let in yet, and the reason stands under the step "Other computers can be let in". For that the update writes sshd's file for the accounts that are let in, as a new server's setup does, and asks sshd; the first screen says so before anything begins. The file holds nothing for any other login, and is taken out again when sshd does not take it.
- **The folders take ACLs.** Letting a person in needs them on the uploads, the event folder and the proxies, and the datasets of a server set up by hand have `acltype` off. The update sets `acltype=posixacl` on the datasets of these folders, on that of the settings when these stay where they are, and on no other; the first screen says so. A pool itself and a zmag are never changed. The first step refuses a folder that cannot take one, before anything is changed; after the change, and before the service stops, the account tries an ACL in each, and the last step does it again.
- **What else is closed is said.** When the uploads, the event folder or the proxies are under a folder that others may not pass, the last step names it.
- **Only something new stops the update.** The last check compares with the health report from before the first step. A moved server, or one that did not run, has none: it has to run and report, and what it reports stands beside the step.
- **There is always an administrator.** From a person's own login it is that person. From the archive's account it is one who administers the computer (its group `sudo`), by the one question when there are several; without any, nothing begins. The root helper checks it again, and only while there is no administrator.
- **A server that was updated before this** takes the steps again when Magvault is opened, and one without an administrator asks once.
- **`magvault join` makes the settings of a client by itself.**

### D82. HQ proxies are H.264 too; a file for people may be of any format (2026-12-29)

The owner's decisions of the same day: HQ proxies are H.264 only, as MagPlay's planned decoder takes nothing else, and Magvault goes on making files for an edit ("yes. the vulcan move just affect magply and those proxies"). This narrows D80 for the proxies, and lifts it for everything else (Forgejo issue 91, the designer's decision).

- **The lock belongs to what a profile is for.** A proxy (`type: 320p` or `hq`) is H.264, 8-bit 4:2:0, with AAC sound in MP4. Anything else is refused with "A proxy is always H.264, 8-bit. For another format, make it a file for people."
- **A file for people** (`type: custom`) takes any encoder of the installed ffmpeg, such as ProRes for an edit. It stays in `custom_encode/`, and is never registered, fetched or offered as a proxy.
- **The Profile editor shows the two apart,** under the headings Proxies and Files for people. A proxy's format stands there as facts. `n` asks which of the two, a file for people first.
- **`hevc-hq` became `default-hq`,** in H.264. An older server's copy goes if nobody changed it. Any other proxy profile that breaks the lock stays under its own name as a file for people, said in a line. One that makes the 320p proxies ships again under its name, and what was there gets `-own` behind it.
- **40 Mbit/s for HQ is a placeholder** until a real 1080p file has been played back and forth on a logger's computer. The profile's notes say so.
- **A job that was queued with `hevc-hq`** runs with `default-hq` when the update took the old profile away; the log says so. An HQ job takes a proxy profile only.

### D83. A record names the person, then the computer (2026-12-29)

One account per person (D72) exists so that the archive can say who did what (Forgejo issue 89, the designer's decision).

- **The server decides who it was,** by the account that the request to take a mag in belongs to, which the system sets. A name that a client writes on its card is thrown away. A computer that several people use, and one that joined the old way, has no person: the record names the computer.
- **Kept** as two lines on the mag card (`taken_in_by`, `taken_in_on`), in the event file, in the database (schema 20) and in the log: "taken in by Sipho Ncube on sipho-laptop", "taken in on Field cart". They are the names of that day, not a pointer, so they stay when somebody's access ends. An older Magvault keeps the two lines as they are.
- **What the client says of itself** (`ingested_by`, `login@computer`) stays beside it, and the Library shows it only with the technical details (`d`).
- **Requests from a client** are named the same way wherever the sender is recorded: notes, logging, the Job card, a new place, a mag's place in a project. The label of a key is still how a claim is held.
- **Nothing old is written again.** A mag from before has neither line.

### D84. A player that ends by itself is started again once (2026-12-29)

A logger should not have to know how to start the player again (Forgejo issue 85, point 1, the designer's decision).

- **Once for each clip:** the player comes back with the same clip on the same frame, paused, also where clips play by themselves. The pane says "The player started again. Space plays." until the next key.
- **A second time on that clip** it stays down: "The player stops on this clip. It has been reported." The clip is reported as a proxy that does not play (D56), without fetching it again first. Logging goes on, and the next clip starts the player again.
- **A player that does not come up** (not installed, or gone before it said hello) is not the clip's doing: the pane says why, and `Space` starts it, as before.
- No change to the protocol. How the player ended goes to the log.

### D85. Setup looks at everything that can stop it before it asks for the words (2026-12-30)

On a virtual machine something was mounted where the archive goes. The setup said so only at its second step: by then the two chosen drives had been erased and joined into the new pool (Forgejo issue 95, the designer's decision; the reviewer's points 1 to 3). The other drives, the older pool and its mags were not touched.

- **One rule, asked twice** (`shared/in_the_way.rs`): by the first screen before any words, and by the root helper after the password, before its first step that changes anything.
- **What it looks at:** `/srv/magvault` and `/srv/exports` (files, a mounted drive even when it is empty, a link, a drive that `/etc/fstab` mounts there the next time), and the two accounts that the package makes. sshd's own settings can be tried only by root, so the helper alone does that.
- **In place of the drives** the screen says "Magvault cannot be set up here yet", a line for each thing with how much is there and from when the newest file is, and that Magvault does not write over it, move it or delete it. The keys are `r` and `Esc`. Where Magvault could not look, or not into all of it, the line says that it may be footage, and the panel "Find out what it is before anything else" in place of taking it away. So does a folder too large to be counted in the two seconds that the screen takes. Enter and the password then look inside as root (`setup-look`, up to 20 seconds, nothing is changed), and the panel that fits comes: an archive, or something else. When the helper finds something the first screen did not, the same panel comes, and no drive was erased.
- **An archive of Magvault there is never called an obstacle.** This computer lacks the settings that belong to it, so Magvault cannot take it over by itself: the panel says so, that nothing on it was changed, to keep it, and to have it mounted at another place for a new Magvault beside it.
- **Settings that are named and cannot be read** (`/etc/magvault/config-dir`) stop the setup on the first screen too: the drive they are on may be closed.
- **The drives are named with their size and serial.** The helper compares both, by the path it makes the pool with. When one is another drive by then, nothing is erased and the list is shown afresh.
- **With two pools that say they are a Magvault server's** the helper stops before it makes or opens another (Forgejo issue 96).
- **The hand-over of a moved archive (D69) stays on the pool.** Something else that is mounted below its folders keeps its owners, and is named in a line.
- **The clients' key lines for sshd are left out** only when sshd asks Magvault already, or an admin has a `Match` of their own for that account. A list of who may log in, such as `AllowUsers`, says nothing about keys.

### D86. A field set is read and sent from every login, and added to only from its own (2026-12-30)

A set belongs to the login that prepared it, and what was copied to it was closed to everybody else. On a computer that two people use, or on a second computer, the mags could not be sent (Forgejo issue 98, the designer's decision; the reviewer's points on the mark and on Clean).

- **Everything Magvault puts on a field drive can be read by every login,** whatever the login's own settings for new files are: the mags, the drive's list, the folders. Nothing becomes writable for others, and no owner changes.
- **Another login lists the set, sends it and sees it as sent.** It adds nothing to it: "Field set FIELD-A was prepared under another login. It can be read and sent from here, not added to." The screen says so before a card is copied, and the card goes where it goes when no set is connected.
- **A set that was filled before** is opened by itself when its own login connects it, with one line in the record. Under another login the screen says "Field set FIELD-A was filled under another login and cannot be read from here yet." and `Enter` opens it with the administrator's password (`magvault usb open`). The root step takes mounted drives only, whose list belongs to the drive's owner. It opens that list and the mags it names, for reading, and follows no link.
- **A drive whose list is closed as well** (filled by a login whose files are its own alone) is a set like that too, by the name that Prepare gave the drive: the same line and the same key (Forgejo issue 99). Prepare refuses a drive with a set's name or a set's list on it, unless its list can be read here and says that every mag is sent: such a set can be prepared again. A drive whose top folder is closed to this login is refused too, as one that cannot be looked into. A refusal says "Magvault will not erase it", never that a drive "is not prepared".
- **The mark that a mag is sent** goes on the drives only from a login that may write them. Any other login keeps it in its own `sent.txt` and does not send the mag again.
- **When its own login connects the set,** it asks the server for each mag that waits and that the server lists. It hands over the mag's cards alone, and the server compares the files they name, by size and hash, with what it has. Only a yes marks the drives. With no answer, or another file, the mag goes on waiting. No footage is sent twice.
- **Clean goes by what the drives say,** and by nothing else: the root step is unchanged. A set that was sent from another login is emptied once its own login has connected it. A set whose drives say that all is sent can be emptied from any login by an administrator. Its list is then written by its own login; until then a mag that is on neither drive is not shown and counts as no copy.

### D87. The virtual machine host is production; the old one is set up with the owner, then takes planned tests until the staff sessions end (2027-01-02)

The owner, on 2 January:

- The new virtual machine host is a production host. It only hosts virtual machines, and all testing there happens inside one. Nothing of Magvault is installed or tried on the host itself.
- The old host, cleared when the virtual machines left it, is available for a full bare-metal test.
- The old host is set up as the server for the staff sessions. Its six data drives may be erased. Magvault's own installer does it, as part of a full setup test; nothing is set up by hand. It is installed on the bare metal, as decided on 29 December, and not in a virtual machine.
- Later the same day: the six data drives are blank and free for practising Magvault installs and the making of pools. The system drive is kept. The temporary administrator access lasts until the staff sessions end, and is then removed.
- Asked whether the old host may come off the off-limits list, for Magvault installs on its six data drives until the staff sessions end: it is now open for use as tests, and the lines are to be changed.
- The server is set up first, and the other computers once MagPlay is on the package site.
- Then: the test server has been pulled offline, and tests are now based on the old host. The rules about the test server's own system stay, for when it returns. The field computer for the setup test is the field laptop.
- Asked whether, once the setup is done, planned tests may run on the old host's six data drives without asking each time, as on the test server: yes. A written plan is then enough, until the staff sessions end.
- The newest Magvault, version `0.1.0~alpha3-1`, may go into `dev`, and then into the `main` part of the package site, once it has passed its tests and review. The git branch `main` is not meant: nothing goes there. The yes is for this one version, not a standing one.

So nothing runs there before the setup with the owner: no practice install either, although the drives were called free for practising. That is the stricter reading, taken on purpose. The setup follows a plan the owner has said yes to; after it, and until the staff sessions end, the assistant builder runs planned tests there, and none that destroys anything on drives that hold real footage. Every other use of that machine, and the production hosts, stay out of bounds (`CLAUDE.md`).

Read from the decision, not said in so many words: pools are made there by Magvault's installer, since no `zpool` command is typed by hand; and the installer writes Magvault's own sshd files there, as it does on any server. Tests that ran on the test server run there within the limits above, nothing set up by hand, until the staff sessions end. What tests run on after that is open.
