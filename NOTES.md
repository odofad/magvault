# Notes and borrowed ideas

Ideas worth taking from other open-source projects while building Magvault. All open source; attribution is welcome.

## From BitMatch
https://github.com/BitmatchApp/Bitmatch

- Verified copy model: hash while copying (SHA-256), read the destination back, only mark the mag committed when verification passes.
- Camera/card layout detection list (Sony, Canon, ARRI, RED, Blackmagic, Panasonic, Fujifilm, GoPro, DJI, Insta360, generic DCIM) as the seed for auto-detect guesses shown to the operator.
- Keep original filenames and camera sidecars; only skip junk like AppleDouble.
- Optional ASC MHL (or equivalent) inventory written next to the dump so the complete manifest is independently checkable.
- Clear failure marking (e.g. rename bad files so they are obvious) and "unsafe until verified" status.
- Queue idea for later multi-mag or multi-destination backups.

## From other ingest tools
CosechaMedia, CameraCopy, cambak, WrangleBot

- Selective / incremental dump options (copy only new or date-filtered content).
- Device/mount detection and persistent camera labels.
- Simple progress and report export (CSV/JSON) after a dump.
- Proxy generation hooks at the end of a successful ingest (we already plan 320p).

## From egui examples (for a desktop client, now a sister project)
lwa_fm and general egui patterns

- Split-panel layouts: file/mag list on one side, details/preview on the other.
- Confirmation dialogs and inline editable fields for the operator sign-off step.
- Lightweight progress bars and status lines that do not block the UI.

## Explicitly not taking

- Any web/Docker/Plex-style architecture.
- Renaming files into house patterns.
- Free-text project names.
- Treating the card as authoritative over the database.

## Design session 2026-12-11: projects, mag and clip names, Library, Logging (written up in PLAN.md as a proposal)

Agreed with the owner on 11 December 2026 while trying the server TUI. These notes are written up in PLAN.md as "Proposal 2026-12-11: projects, mag and clip names, Library, Logging (under review, not yet locked)". The mockups and the code are unchanged until the proposal is reviewed and accepted.

**Goal:** hide the complexity from the operator. UUIDs may show somewhere on screen (a details line, logs) but never in project or mag names in the interface.

### Mag display names
- Format: `YYYY_MM_DD_Project_Camera_MagNN`, e.g. `2025_05_20_Lions_At_Home_FX6_Mag03`.
- Date: the confirmed shoot day. Camera: the short name from the camera profile (`.cam`), e.g. `FX6`, `A7SIII`; free-text camera with spaces as underscores if there is no profile, `Unknown` if none, `Mixed` for a mixed-camera mag. People look for shots by camera, so it must be in the name.
- `MagNN`: one running number per project across all cameras, in the order mags join the project, never reused.
- Display only: mag folders on disk keep `<YYYYMMDD>_<mag-uuid>` and are never renamed (no conflict with "Renaming files into house patterns" above). The display name is stored in the database and written into `magcard.txt`.
- The name depends on the project it is seen in: a mag in two projects has a name (and number) in each. In Unassigned it reads e.g. `2025_05_20_Unassigned_FX6_Mag07`.
- The UUID appears only in the selected mag's details line and in logs.
- Project names show as the label only, with ` (T)` while temp.

### Projects are folders of mags (many-to-many)
- A project is a database grouping of mags, not a folder on disk. A mag may belong to several projects at once ("copy assignment"); its data exists once.
- Schema change: replace `mags.project_id` with a mag-to-project link table. A mag always has at least one project; removing its last one puts it back in Unassigned.
- Logging, proxies and the 320p encode belong to the mag, so they are shared across its projects.
- Closed projects never take new mags. Removing a mag from a real project asks first.

### Unassigned at ingest
- A fixed project **Unassigned** always exists: cannot be renamed or closed, offered first at ingest.
- For low-volume shoots the operator just dumps and copies to the server without choosing a project; the data wrangler sorts the mags later in the Library.
- Camera details and FPS stay required at ingest, Unassigned or not.
- Open question: should Unassigned mags get their 320p proxies straight away so the wrangler can preview while sorting? (Suggested: yes, a proxy is made once per mag.)

### Project manager (server only): setting up projects
- Create, edit and close projects; approve or merge temp projects; set requirements.
- Right pane: read-only list of the selected project's mags (display name, camera, FPS, shoot day, logged count). No assigning here.
- `z` send the project to a zmag: popup lists only mounted zmags with free space and how many of the project's mags are already there (e.g. `zmag-03  1.8 TB free  3 of 12 here`). Enter queues the missing mags. If none are mounted, say so and point to the Zmag manager.

### Library: sorting and finding
- Two tabs:
  - **By project:** projects as folders (Unassigned first, then open, then closed); open one to see its mags by display name. A mag in two projects shows under both.
  - **By mag:** all mags once, newest shoot day first; columns shoot day, camera, FPS, project(s), logged count, status. A mag in several projects shows its first project's name with `+1`; the details line lists all.
- Selection: Shift+↑/↓ extends a range; Space toggles one mag. Footer shows "N mags selected".
- `a` assign / move: popup of open projects (Unassigned first, closed not listed) with a search box that filters as you type. Moves mags from Unassigned, or reassigns them out of the project being viewed (By mag tab: asks which project to move out of if several). Enter confirms with one line, e.g. "Move 4 mags from Unassigned to Lions_At_Home?".
- `+` copy assignment: same popup; mags stay where they are and are also added to the chosen project.
- `-` remove from this project (asks first).
- `z` push to zmag: the selected mags, or the whole project if none are selected, with the mounted-zmags popup. A mag shared by two projects is copied once per zmag. Mags added to a project later are not pushed automatically; the project shows e.g. "2 mags not on zmag-03" to top up.
- Assign, move, copy assignment and remove are server and admin only. Clients and operators browse but cannot regroup.
- Exports unchanged.
- Keys `+` and `-` were picked as add/remove and to avoid clashes; easy to change.

### Search (Library, By mag tab)
- `/` quick search: filters the mag list as you type over display name, project, camera, shoot day and notes (e.g. `fx6 2025_05`). Esc clears.
- `?` or Ctrl+F advanced search: a form over logged data: words in descriptions, tags, camera, project, date range, minimum star rating, slow-mo only; words joined with OR / AND (e.g. `lions OR leopards`, camera FX6, 4 stars or more). Results are per clip with the mag's display name, timecode, rating and tags; Enter plays, results can go straight to an export list or jump to their mag.
- Advanced search only finds what was logged. Later idea, not part of this change: run the 320p proxies through an animal detector (like the SpeciesNet setup on test machine B) to tag clips automatically.

### Logging screen (added after the first notes)
- Mag list uses the mag display names, e.g. `2025_05_20_Lions_At_Home_FX6_Mag03  4/11`.
- **Clip names:** each clip gets a fixed number in its mag at ingest (file order). Unlogged clips show `Clip_014`; the raw camera file name moves to the details line. Once logged (Content set, plus an Animal or a Person where the content needs one), the clip is shown as `<Content>_<Subject>_<ShotType>_<NNN>`: `Animal_Lion_Wide_014`, `Interview_John_Smith_Medium_003`, `Landscape_Mana_Pools_Drone_021`. Subject: first animal for Animal, first person for Presenter / Interview / Voice_over, the location for Landscape. Missing optional parts are dropped.
- The short name goes in the clip list. Exports and search results put the mag display name in front: `2025_05_20_Lions_At_Home_FX6_Mag03_Animal_Lion_Wide_014`.
- Camera originals are never renamed. Exports keep original names (PLAN.md "Export bins"); the readable name goes into `exportcard.txt`. Open question.
- **New fields** beside the locked ones:
  - Content (multi-select quick picks): Animal, Landscape, Presenter, Interview, Voice_over, BTS. The first picked drives the name.
  - Animals (type then pick): quick picks Lion, Leopard, African_Wild_Dog, Cheetah, Elephant, Hyena. New typed values are remembered. Spelling follows the SpeciesNet wildlife database.
  - People: typed names; previously used names pop up (same chips as tags, so Jon / John do not both appear).
  - Behaviour (optional, animals): Hunting, Feeding, Resting, Playing, Mating, Moving.
  - Location (optional): typed and remembered, e.g. `Mana_Pools`.
  - Shot type gains Extreme_close, Drone, Timelapse, Macro, Tracking, POV.
- **Quick picks live in `logging.conf`** in the config folder (next to `encoding.conf`), plain text:
  ```
  content:   Animal, Landscape, Presenter, Interview, Voice_over, BTS
  animals:   Lion, Leopard, African_Wild_Dog, Cheetah, Elephant, Hyena
  behaviour: Hunting, Feeding, Resting, Playing, Mating, Moving
  shot_type: Wide, Medium, Close, Extreme_close, Aerial, Drone, Timelapse, Macro, Tracking, POV
  ```
  These are the one-key picks, in file order. The server owns the file, clients get a copy on sync, and serve reloads it on change with no restart.
- **Learned values:** anything typed into Animals, People or Location is saved and offered as a suggestion, most used first. Typed values never become quick picks automatically. The Settings screen shows "most used values not in the quick picks" so the admin can add them to the file.

### TUI issues noticed in the same session (6562fcb)
- Dashboard: the ▶ suggests arrow navigation but ↑/↓ do nothing; only the letter keys open modules.
- Logging clip pane shows `clip <uuid>` instead of a readable name (the camera's file name today).

### Next
- Reviewed and locked on 12 December 2026: PLAN.md "Decisions 2026-12-12" (D1–D28), which replaces the proposal (P1–P24). Changes from the proposal include: display names worked out rather than stored, link rows kept so a returning mag gets its number back, 320p for every committed mag, Library keys `m` / `c` / `u` with `a` kept for the export list, one shared key set, type-to-filter pickers instead of digit keys, a fixed species list, a Logging setup panel, export mag folders named by display name and never renamed, editors as client keys, transcripts as files, a restore mode for the database, no spill-over pools, `magvault install`, a system-file copy in the pool, a PPA, and Clients and Connections as an optional module outside the core.
- The mockups, `docs/glossary.md`, `docs/formats.md` and `docs/tui-cli-parity.md` are updated in the commit that builds each phase (D27).
- 13 December 2026: GPU decoding for the 320p (after the test server run); D29 event files for outside scripts (built), D30 pictures and D31 imports into Logging (decided). 16 December 2026: Phase 4 closed (the test server close-out `a6e31e8`: producer refusal, a mirror zmag on real drives). Next: its non-blocking findings; Phase 7 on the owner's go.
