# Magvault Glossary

Definitions of the terms used in PLAN.md, the code, and the docs.
Source of truth for behaviour remains PLAN.md.

## Core concepts

**Mag**  
One physical camera card after it has been ingested. Stored as a folder named `<YYYYMMDD>_<uuid>` under `mags/`. Contains an exact verified copy of the card plus `magcard.txt` and the ASC MHL inventory. Never renamed after creation.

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
A named list of clips the operator wants to hand out. Stored as `bins/<name>/exportcard.txt`. The Library builds it; the Export bins browser views it. Editing jumps back to the Library.

**Bin**  
The on-disk folder for an export (`bins/<name>/`).

## Proxies and encoding

**320p proxy**  
The default low-resolution library proxy. Aspect ratio, frame rate and audio channels are always taken from the source. Queued after a mag is assigned to a real project.

**GPU decoding**  
On a VAAPI server each clip is decoded, scaled and encoded on the graphics card. A format the card cannot decode is decoded on the CPU and still encoded on the card; only a clip the card cannot take at all runs on the CPU profile (PLAN.md "Encoder backend").

**Encoder profile** (`.enc`)  
Plain-text file that defines an encoding preset. Lives in the configured `encoders/` folder.

**Camera profile** (`.cam`)  
Plain-text file that defines a camera's detection rules and allowed formats/gamma/gamut. Lives in the configured `cameras/` folder. Ingest only offers values listed in the matching profile.

**custom_encode/**  
Output path for manual/ad-hoc encodes. Not part of the normal library proxy flow.

## Outside tools

**Event file**  
A small `magvault-event/1` file serve writes into the `events:` folder when a step is done (a mag committed, proxies done, a problem). Outside scripts watch the folder; Magvault never runs them and never reads the folder back (PLAN.md D29).

**Import file**  
A strict `magvault-import/1` file an outside tool writes into the `imports:` folder to offer values for a mag's Logging (animals, behaviour, tags). A person applies it; it is then deleted. Decided, comes with Phase 8 (PLAN.md D31).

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
How every change on the server is asked for: a request file (`magvault-request/1`, numbered with `seq:`) in a spool, answered by serve with an outcome file (`magvault-outcome/1`). The server TUIs and the CLI only read the database and write requests.

**Spool**  
A folder of requests or uploads waiting for serve: `.producer/` for local accounts, `.clients/<label>/` for each client key (uploads, Job card and Library requests).

**Temp project**  
A project a client creates offline (or ingest creates for an unknown name) until it is assigned to a real project. Its mags get their 320p proxies once assigned.

**Job card**  
A project's requirements as a client sees them; a producer key may change them.

## Other terms

**Reconcile**  
Command that compares a magcard with the database. Database wins for metadata (old card is backed up). Integrity errors (file/manifest mismatch) are reported and never rewritten.

**Logging**  
Per-clip metadata (description, tags, rating, slow-motion, shot type, names, etc.) written to both the database and the magcard's `# logging` section.

**Library**  
The browse interface: Project → Mag → Clips. Used to build export lists. Available on both server and client (client uses a local 320p proxy cache).

**Telemetry**  
Dropped on 18 December 2026: a status file that was never written. Magvault's screens read their numbers live; machine health over time is Vitalstatistix's (a sister project).

**Open / closed project**  
Open projects can receive new mags. Closed projects are finished and hidden from ingest.
