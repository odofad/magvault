# Magvault Glossary

Definitions of the terms used in PLAN.md, the code, and the docs.
Source of truth for behaviour remains PLAN.md.

## Core concepts

**Mag**  
One physical camera card after it has been ingested. Stored as a folder named `<YYYYMMDD>_<uuid>` under `mags/`; from Phase 7 `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<uuid>`, every part fixed at ingest (PLAN.md D37, D40). Contains an exact verified copy of the card plus `magcard.txt` and the ASC MHL inventory. Never renamed after creation.

**Magcard** (`magcard.txt`)  
Plain-text file that travels with every mag folder. Holds the confirmed metadata, the complete file manifest (paths, sizes, SHA-256), and the `# logging` section. The long-term record if the database is lost.

**ASC MHL**  
ASC Media Hash List (specification 1.0). Written at ingest under `ascmhl/`. Contains C4 hashes only (ASC MHL does not support SHA-256). SHA-256 remains the integrity hash used for all verification.

**Shoot day**  
The date used in the mag folder name (`YYYYMMDD`). Guessed from the camera or earliest media date and confirmed by the operator at ingest. Never changed later.

**Sidecar**  
Any non-media file that was on the original card (XML, THM, etc.). Copied exactly; never filtered.

## Storage and locations

**Server**  
The machine that owns the mags, the database, and every write to them. Runs as the `magvault` user (admin).

**Client**  
A field machine (DIT cart, laptop). Ingests cards, keeps a staging cache and field USB backup sets, and talks to the server only over SSH through the gate. Shares the username `magvaultclient`; identified by its unique SSH key.

**Incoming / staging**  
Temporary area used during ingest. Must be on the same filesystem as `mags/` so the final move is an atomic rename. Default: `<mags>/.incoming`.

**Zmag**  
A ZFS pool of 2 to 12 drives in one parity group (a mirror, raidz1, raidz2 or raidz3, allowed by drive count; it survives the loss of any one drive; PLAN.md D33) used for cold storage, named `zmag-NN` and marked with the pool property `magvault:type=zmag` (no other pool is ever touched). Role (primary or backup) is chosen at creation. Mounted under `/mnt/zmags/`; holds mags under `mags/` and its own manifest `magvault-zmag.txt`.

**Auto-backup**  
The Zmag manager's switch (`zmag_auto_backup` in magvault.conf): each mounted zmag receives the online mags that have no copy on a zmag of its role yet.

**Placement**  
A record that a specific mag has been copied onto a specific zmag. Verified against the stored SHA-256 after the rsync.

**Cold**  
A mag that is not currently online on the server (only exists on a zmag).

**Warm**  
A mag that is currently online on the server.

**Cold-pull request**  
A request to bring a cold mag back online so its clips can be exported.

## Field backups

**Field backup set**  
A matched master + slave pair of USB drives. Both drives must contain the exact same set of mags. Sized to the smaller drive. Formatted ext4. Identified by a label (e.g. `FIELD-A`) and a `magvault-backup.txt` on each drive.

**Prepare**  
The action that formats and initialises a new field backup set (requires sudo). Master must be mounted first; a larger slave is limited to the master's size; a smaller slave is refused.

**Clean**  
Wipes the mags from a synced field backup set while keeping the set identity, size and roles. The set stays valid and ready for new mags. No re-prepare required.

## Projects and workflow

**Project**  
A named collection of mags. Has open/closed status. Open projects appear in ingest; closed projects only appear in the Library. Requirements (frame rate, resolution, GOP) are optional fixed values checked at ingest (warning only).

**Soft lock**  
A workflow warning that a mag has already been used on a production. Does not make files immutable. Shows a warning and requires an explicit override to reuse. The override is logged.

**Export / export card**  
Today: a named list of clips the operator wants to hand out, stored as `bins/<name>/exportcard.txt`. The Library builds it; the Export bins browser views it. From Phase 8a (PLAN.md D35): whole mags as ingested, copied by the admin into a folder they name; clip lists move to the Library sister project.

**Bin**  
The on-disk folder for an export (`bins/<name>/`). The export drop folder is the one Magvault folder shared over Samba: people copy and delete exports there, and never change a file (PLAN.md D38).

## Proxies and encoding

**320p proxy**  
The default low-resolution library proxy. Aspect ratio, frame rate and audio channels are always taken from the source. Queued for every mag when serve commits it, whatever its project (PLAN.md D5).

**GPU decoding**  
On a VAAPI server each clip is decoded, scaled and encoded on the graphics card. A format the card cannot decode is decoded on the CPU and still encoded on the card; only a clip the card cannot take at all runs on the CPU profile (PLAN.md "Encoder backend").

**Encoder profile** (`.enc`)  
Plain-text file that defines an encoding preset. Lives in the configured `encoders/` folder.

**Camera profile** (`.cam`)  
Plain-text file that defines a camera's detection rules and allowed formats/gamma/gamut. Lives in the configured `cameras/` folder. Ingest only offers values listed in the matching profile.

**custom_encode/**  
Output path for manual/ad-hoc encodes. Not part of the normal library proxy flow.

## Outside tools

**Catalogue**  
The copy of Magvault's database that other programs read (`magvault-catalogue/1`, PLAN.md D36), published by serve in the event folder: the general one in `readers/`, the one with the names of people in `library/`.

**Event file**  
A small `magvault-event/1` file serve writes into `event_folder/events/` when a step is done (a mag committed, proxies done, a problem). Outside scripts watch the folder; Magvault never runs them and never reads the folder back (PLAN.md D29).

**Event folder**  
The one folder for messages to and from Magvault (`event_folder:` in path.conf, PLAN.md D42): `events/`, an `inbox/<sender>/` for each sender's requests, `answers/<sender>/` for serve's answers.

**Import file**  
A strict `magvault-import/1` file an outside tool writes into the `imports:` folder to offer values for a mag's Logging (animals, from D39). A person applies it; it is then deleted. Decided, comes with Phase 8 (PLAN.md D31).

**Health file**  
`/run/magvault/health` (`app-health/1`, Vitalstatistix's format): what is wrong in Magvault right now, at most five lines, rewritten by serve every 60 s. Read by `magvault status --check`, the gate's `health`, the dashboard and Vitalstatistix (PLAN.md D34; built).

**Event folder**  
From Phase 8a, the one folder for every message to and from Magvault: `events/`, `inbox/<sender>/`, `answers/<sender>/`, `imports/`, `claims/`, and the published catalogue copies (PLAN.md D42; MagStudio `docs/event-folder.md`).

**Catalogue**  
A copy of the database Magvault publishes for other programs and its own clients, rebuilt within seconds of a change and replaced whole; readers open it read-only and never touch the live database (PLAN.md D36, D42).

**Pull request (cold mag)**  
A program's request for a mag that is only on a zmag to be brought back (`mag-pull`, PLAN.md D36). The program needs the right (off by default). It waits with the exports' cold pulls until the zmag is docked, at most 7 days.

**Reader / reader key**  
A program that may read the archive: a local account in `magvault-readers` (a read-only ACL; `magvault readers`, Settings → Apps with read access) and, for the names of people, in `magvault-library`; or a program on another machine with a reader key (`magvault keys … --folders`, Key module `m`), which may only rsync the folders it is allowed (PLAN.md D36).

## Access and security

**Gate**  
The forced-command SSH endpoint that every client key is restricted to. Accepts uploads into that client's own spool and a small set of verbs. Never writes directly into `mags/`.

**Admin**  
The `magvault` user on the server (the account `serve` runs as). Only the admin can change the Encoder queue, Settings, client keys and zmags; serve refuses those requests from any other account. The Profile Editor will be admin-only too (not built yet).

**Producer key**  
A special client SSH key that can use the Job card and Project manager features. Still cannot open server screens.

**Helper** (`magvault-helper`)  
The single root-owned binary that performs privileged operations (USB format/clean; zmag create, scrub, drive replace, SMART read and self-test, snapshot hold/release/destroy). Run through `sudo -k`, so the password is required every time. No root login.

## Server processes and requests

**serve**  
The server daemon (`magvault serve`, run as `magvault`). The only writer of the database: it commits uploaded mags, applies every request in order, and runs the encoder and zmag workers.

**Request / outcome**  
How every change on the server is asked for: a request file (`magvault-request/1`, numbered with `seq:`) in its sender's inbox, answered by serve with an outcome file (`magvault-outcome/1`). The server TUIs and the CLI only read the database and write requests.

**Spool**  
A folder of card uploads waiting for serve: `mags/.incoming/.clients/<label>/` for each client key. Requests wait in an inbox (on an install without an event folder, in hidden folders beside the spool).

**Temp project**  
A project a client creates offline (or ingest creates for an unknown name) until it is assigned to a real project. Its mags get their 320p proxies when serve commits them, like every mag (PLAN.md D5).

**Job card**  
A project's requirements as a client sees them; a producer key may change them.

## Other terms

**Daily snapshots**  
ZFS snapshots of `mags` and `proxies`, taken every night by a systemd timer, the 7 newest kept (`magvault-auto-…`). They let a mistake be undone, and hold the space of a cleared mag until the last one with it goes. **Free snapshot space** (Dashboard, `f`; `magvault snapshots clear`) gives it back sooner.

**Reconcile**  
Command that compares a magcard with the database. Database wins for metadata (old card is backed up). Integrity errors (file/manifest mismatch) are reported and never rewritten.

**Logging**  
Per-clip metadata written to both the database and the magcard's `# logging` section. From Phase 8, "the absolutes" (PLAN.md D39): a Type, one Shot field (a size plus movements), People and Animals where the Type needs them, Location, description, rating and Notes, all picked from lists except the free text.

**Claim**  
A logger's hold on a mag while logging it: a file in the claimbox, made only if none exists (the filesystem decides who was first), a lease of a few hours renewed while connected, cleared by hand by deleting the file (PLAN.md D41).

**Locations, people and species lists**  
The lists Logging and ingest pick from, kept on the server and synced to clients, one spelling per entry; nobody types a new name in the field (PLAN.md D37, D39).

**Library**  
The browse interface: Project → Mag → Clips. From Phase 8a a basic file manager: browse, a search over logged fields that finds mags, and whole-mag exports by the admin (PLAN.md D35). Finding and watching footage, clip lists and editors belong to the Library sister project.

**MagPlay**  
The family's frame-accurate video player (`odofad/MagPlay`), which Magvault's Logging drives over the `magplay/1` protocol (PLAN.md D39).

**Sister project**  
A program beside Magvault that does a job Magvault does not: Vitalstatistix (machine health), MagPlay (the player), the Library, MagStudio (the family's shared rules, backups and menu). Listed in `docs/project-scope-features.md` in `odofad/MagStudio`.

**Telemetry**  
Dropped on 18 December 2026: a status file that was never written. Magvault's screens read their numbers live; machine health over time is Vitalstatistix's (a sister project).

**Open / closed project**  
Open projects can receive new mags. Closed projects are finished and hidden from ingest.
