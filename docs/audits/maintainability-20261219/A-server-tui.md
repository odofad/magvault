# Audit A: server TUI and shared TUI code

Scope: `src/tui/server/`, `src/tui/*.rs`, `src/tui/library/`, `src/tui/settings/`, at `4608680`. The client TUI was read only where I suspected copies.
All findings were checked against the code. A1 was also reproduced with a throwaway test in a scratch copy, which was deleted afterwards.

## Summary

The split asked for by the Phase 2 audit (M1) held: `widgets.rs`, `input.rs` and per-screen folders exist, and every file is under 800 lines.
The coupling did not go away. It moved into a hub of `Screen`, `App`, `Action` and four dispatch matches, which every screen still edits.
Three rules are kept only by convention, screen by screen:
- shared keys,
- "one request batch at a time",
- what a status line means.

Each of these has already produced a bug, or will in Phase 7 and 8.
Two defects are live:
- The popup height bug D3 is back, in the shared widget (A1).
- The "unreadable path reads as data" fix in `8e5ec11` was made in the gate only. The server TUI's copies of the same reads were not fixed (A2).

## Findings

### A1. The popup height still cuts off the last lines (D3 is back) — high

- `widgets.rs:82-95`: `wrapped_height` counts `width / inner` per line, which is a character wrap. `popup_frame` draws with `Wrap`, which wraps at words. Word wrap often needs more rows, so the box is too short and the last lines (the button, the cancel hint) fall out.
- Reproduced: a 60-wide Confirm with one line of six 30-character words. The estimate gave 8 rows. Ratatui needed 11 rows. `[ y  Send to serve ]` and `Esc / n cancels` were not drawn.
- The regression test `view.rs:766-775` passes only because its words happen to pack well.
- The Notice popup works around the bug by pre-wrapping at 88 (`view.rs:281-287`). The Confirm popup (`view.rs:295-301`) and the zmag confirms (`zmag/view.rs:367-417`) do not.
- Fix: inside `popup_frame`, word-wrap every line with `widgets::wrap` to the inner width, keeping each line's style. Then count rows and draw without `Wrap`. Add a test with words that do not pack. Size S.

### A2. Server TUI reads still turn an unreadable path into a wrong answer — high

The fix in `8e5ec11` covered the gate's Library verbs only. The server TUI has its own copies of the same reads, and they still answer quietly:

- `tui/server/library/data.rs:29`: `is_dir()` decides "hot & cold". A permission error reads as "not on the server".
- `tui/server/library/data.rs:47`: `ExportCard::read(..).unwrap_or_default()`. An unreadable card shows the export as not started. `ExportCard::load`, added by that same commit, is not used here.
- `tui/server/zmag/data.rs:166`: the recycle bin list uses `is_dir()`.
- `tui/server/zmag/data.rs:188-200`: `waiting()` treats a `read_dir` error as "nothing waiting", so the password step that deletes cleared folders is never offered.
- `tui/server/zmag/health.rs:92`: `drives::list().unwrap_or_default()`. An error looks like "no raw drives".
- `tui/server/data.rs:57-61`: `mag_clips` turns a database error into no clips. The new-job screen then offers "whole mag (0 clip(s))".
- `library/bins.rs:183`: `on_disk` shows an unreadable export folder as an empty one.

The "is this cold mag's folder still on the server" rule exists three times:
- `library/gate.rs` (`mags_text`, fixed),
- `tui/server/library/data.rs:29`,
- `tui/server/zmag/data.rs:166`.

Two more cases are outside my area, for the owning auditor:
- `library/apply.rs:175`: serve's `write_card` reads the old card with `read(..).unwrap_or_default()`. An unreadable card drops `started` and `notes` from the card it rewrites.
- `profile_edit.rs:336-338`: `in_use` says "not in use" when the database cannot be read. That is the warning shown before a delete.

Fix:
- Add one function, `mag_folder_on_server(mags, folder) -> io::Result<bool>`, used by the gate, the Library and the Zmag manager.
- Use `ExportCard::load` everywhere, and remove `read()`.
- Put each error into the screen's `error` field.

Size M.

### A3. Screen state is passed as text and decoded by matching the text — high

The rulebook (§4) says never to match on message text. The TUI does it in five places:

- `zmag/mod.rs:476-494` `settle_copy_status`: parses serve's answer `"copy of <folder> to <zmag> … queued: …"` back out of `app.status` to find the copy it should follow. Phase 5 finding 5, fixed in `3066604`, lived here. If serve's wording changes, the line silently stops updating.
- `server/settings/mod.rs:54` and `client/settings.rs:61`: `why.starts_with("nothing")` decides green or amber.
- `view.rs:283`: `title.ends_with("did not run")` decides the Notice's amber line. The title is set in `zmag/mod.rs:538`.
- `widgets.rs:15`: `with_about_hint` searches the panel for the text "any key closes" to place its line.
- Serve state is the wire string `"serve alive"` / `"serve down: …"`. The TUI compares and strips it at `view.rs:12-26` and `:135`. The same is done in `gate.rs:338`, `projects/request.rs:397`, `library/gate.rs:96` and `encoder/settings.rs:130`. The client already parses it into an enum (`client/transport.rs:462`, `ServerStatus`).

Fix:
- Add a `ServeState { Alive, Down(why), Unknown(why) }` enum in `gate`, with one `render` for the wire and one `parse`.
- Give `Zmags` a typed `watch: Option<(mag_id, zmag_id)>`, set when the copy is sent.
- `Step::Refused { kind, text }`.
- `Popup::Notice { failed: bool, .. }`.
- Make the panel's closing line part of the panel type, not text to search for.

Size M.

### A4. One pending slot, five "busy" rules, and `submit` overwrites what is waiting — high

`run.rs:112-129`: `submit()` sets `app.pending` without checking it. Each screen is meant to check first, and they do it differently:

- **Popup.** Projects and Encoder (`keys.rs:275-281`), Library (`library/keys.rs:41`).
- **Key silently dropped.** Settings Ctrl+S (`settings/mod.rs:47`), Key module `x` (`clientkeys/mod.rs:258`).
- **Kept for later.** Zmag (`zmag/mod.rs:301-309`). The multi-mag clear refuses instead (`zmag/mod.rs:428-433`).
- **No check at all.**
  - Key module Generate (`clientkeys/mod.rs:291-294`): `perform` returns a `key-add`, and `run.rs:85-88` submits it over whatever was pending.
  - Logging `c` (`logging/keys.rs:146-149`): returns `Submit` with no check.

When serve answers, `run.rs:20-28` shows the summary and then flushes `later` through `submit()`. That clears `app.status` (`run.rs:113`), so a refusal in the first batch is never shown on screen.

Logging has a second, separate tracker: `log.inflight`, with its own timeout and answer path (`run.rs:161-193`).

Phase 7 and 8 add more batches: the D7 `m`/`c`/`u`/`z` actions on marked mags, and the bigger Logging workflow.

Fix: one request tracker in `App`.
- `submit` either queues or refuses with one message. It never overwrites.
- It keeps each batch's outcomes, and has one timeout.
- Logging's fire-and-go becomes a non-blocking mode of the same tracker.

Size M.

### A5. A new screen touches about ten places in six core files — high for Phase 7

Commit `96452b0` (Profile Editor) shows the list:

| File | What changes |
|---|---|
| `app.rs` | `Screen` variant, `App` field, `App::new`, `Action` variant |
| `keys.rs` | `screen_key` (two matches), `dashboard_key` |
| `view.rs` | `draw`, `screen_help` |
| `run.rs` | action dispatch; also the refresh-cadence list (`run.rs:35`) and the `reload` list (`run.rs:98-108`) for a live screen |
| `mod.rs` | module declaration |
| `tests.rs` | fixtures |

The dashboard's module list is written four times:
- `MENU` (`app.rs:203-214`),
- the letters in `dashboard_key` (`keys.rs:60-111`),
- two hand-typed key lines (`view.rs:111-117`),
- the doc comment at `keys.rs:57-59`.

The admin rule is in six places:
- `PRODUCER_MODULES = 5` slices `MENU` (`app.rs:217`, `:247-253`), so reordering `MENU` silently changes what the producer sees.
- Five `open_*` checks: `keys.rs:79`, `settings/mod.rs:29`, `clientkeys/mod.rs:199`, `zmag/mod.rs:177`, `profiles/mod.rs:183`. Only the Encoder sends serve an attempt to log (`EncoderOpen`). The others do not.

The file-size measure reports all of this as fine, because every file is under 800 lines. The hub is unchanged.

Fix:
- A `Module` table: letter, name, `Screen`, admin-only. It drives the menu, the keys line and the gate.
- One `match` per screen operation, each in a single place: open, key, draw, help, keys line, load, refresh interval.

Size M–L.

### A6. Shared keys are handled again in every screen, and D8 needs one layer — medium

- F1, `d`, Esc and Tab are handled separately in each screen:
  - `keys.rs:34-41`, `logging/keys.rs:40-46`, `library/keys.rs:16-27`, `bins/mod.rs:94-114`;
  - Settings through `Step::Help` / `Step::Details`;
  - `logs/mod.rs:151-168`, `clientkeys/mod.rs:243-248`;
  - `zmag/mod.rs:255-262` (no `d`), `profiles/mod.rs:212-216` (no `d`);
  - again in each Zmag sub-view (`health.rs:131`, `create.rs:153`, `bin.rs:71`, `snaps.rs:139`).
- Tab cycling over a `PANES` array is copied six times: `bins/mod.rs:109,113`, `logs/mod.rs:167`, `profiles/mod.rs:213`, `logging/keys.rs:84-88`, `tui/library/mod.rs:244`.
- None of D8's keys exist yet: PgUp/PgDn, Home/End, `?`, `1`–`9` (a grep finds none outside `input.rs`). Adding them now means editing about twelve key functions.
- Each screen's keys line, its F1 help and its key `match` are three hand-kept copies. Logging, for example: `view.rs:410`, `view.rs:556-576`, `logging/keys.rs`. The Encoder help says "refreshes every 2 s", copying `run.rs:35`.
- Fix:
  - `App::on_key` handles the shared set first, unless the screen says it is taking text.
  - Each screen declares a key table (key, short label, help line). The keys line and the F1 panel are rendered from that table.
- Size M.

### A7. The Project manager and the Encoder never left the core — medium

- Their state is in `App`: `sel`, `jsel`, `jfollow` (`app.rs:173-195`).
- `Data` mixes the dashboard, the Project manager and the Encoder (`app.rs:33-56`).
- The global `Popup` holds their own popups: `Form`, `Merge`, `NewJob` (`app.rs:91-111`).
- `keys.rs` (674 lines) is mostly theirs. `view.rs` holds the Project manager's drawing, plus the help texts and frames of five other screens (`view.rs:400-576`). Keys, Zmag and Profiles keep theirs in their own folders.
- `view.rs:278` picks the Message popup's title from the current screen. So the "Waiting for serve" popup on the Library (`library/keys.rs:41` → `keys.rs:277`) is titled "Project manager".
- `docs/architecture.md` says a screen keeps its state and keys in `mod.rs` and its drawing in `view.rs`. For these two screens that is not true.
- D6 (Phase 7) adds a right pane and a `z` popup to the Project manager, and Library `z` reuses that popup.
- Fix: move them to `server/projects/` and `server/encoder/` like the other screens. Keep only generic popups in `Popup`, each with its own title field. Size M.

### A8. The requirements form exists three times, and the list-cycle helpers twice — medium

- Key handling is the same in the server (`keys.rs:429-465`) and the client (`client/popups/project.rs:11-55`).
- `cycle` / `cycle_some` are copied: `keys.rs:524-543` and `client/popups/mod.rs:71-90`.
- Drawing is copied three times: `view.rs:633-673`, `client/popups/project.rs:146`, `client/popups/jobcard.rs:66`.
- These forms edit text with `String::push` / `pop`. There is no cursor and no length limit, unlike `TextInput` (rulebook §20: one set of widgets).
- "24, 25, 30, 50 or 60" is typed out at `keys.rs:482`, `keys.rs:500` and `client/popups/jobcard.rs:32`, and six times outside the TUI, instead of coming from `FPS_LIST`.
- Fix: a shared `tui::forms::Requirements` built on `TextInput`, used by all three, and one message built from `FPS_LIST`. Size M.

### A9. Questions and typed confirmations are re-implemented per screen — medium

- Three "discard changes?" state machines:
  - `tui/settings` `Discard` (`mod.rs:45`);
  - Profiles `Then` / `Ask::Discard` (`profiles/mod.rs:31-50`);
  - Logging `ask_discard` (`logging/mod.rs:154`, `keys.rs:239-255`, `view.rs:38-51`).
- `forget_key` and `clear_key` are near copies (`zmag/mod.rs:352-420`). Both edit text by hand, as do the Zmag password (`zmag/mod.rs:233-245`) and the client password (`client/popups/password.rs:33`).
- There are two popup systems:
  - the global `App.popup`;
  - modals inside each screen's state: `lib.naming`, `settings.asking` / `editing`, `zmag.ask`, `profiles.ask` / `editing`, `clientkeys.flow`, `log.chooser` / `edit`.
- Messages land in seven places: `app.status` plus the `note` fields of library, bins, logging, settings, clientkeys and profiles.
- Fix:
  - A small `Question` widget (yes/no, discard, type-to-confirm) with its own keys and drawing. A screen holds one of these.
  - `TextInput` for all typing.
  - One rule for where a screen's message goes.
- Size M.

### A10. Logging's fields are spread over a dozen matches — medium, blocks Phase 7 and 8

- Fields are listed in `Field` (`logging/mod.rs:37-73`). Each new field must also be added to:
  - in `logging/mod.rs`: `commit_edit` (`:242`), `names_mut` / `names` (`:319-335`), `undo_field` (`:401-413`), `open_edit` (`:417`), `edit_changed` (`:428`);
  - in `logging/keys.rs`: `log_enter` (`:114-123`), the Ctrl+Z inside an edit (`:208`), and the chooser's Backspace (`:262-270`, which re-types `names_mut`);
  - in the drawing: the form rows and their hand-made anchor list (`view.rs:243-262`).
- The selected field is kept as an index into `Field::ALL`, and turned back into a field with `position()` twice.
- Phase 7 (D37, D39, D40) adds ingest facts. Phase 8 builds Logging (D39) on the server and the client (D41).
- Fix:
  - Add `Field::kind() -> {Text, Names, Rating, Toggle, Choice}`, and get / set on `ClipLog` in `cliplog`. Keys, drawing and undo then dispatch on the kind.
  - Store the `Field` itself, not an index.
  - Before the client gets Logging, move `Logbook` to `tui/logging/`, as was done for `tui/library`.
- Size M.

### A11. The TUI builds requests by filling a flat struct — medium

- `projects/request.rs:146-184` has 17 fields.
  - `name` means a project name, a key label, a zmag id or `on` / `off`.
  - `mag` is the mag's folder for `job-new` (`keys.rs:253`), and its id for Logging (`logging/mod.rs:234`) and zmag copy (`zmag/mod.rs:457`).
- `Data.mags` is a tuple `(id, folder, label, n)` (`app.rs:45`). The new-job steps use `.0` to load clips and `.1` for the request. This is exactly where an id / folder mix-up happens unseen.
- There are 20 `Request::new(..).ok()?` in the TUI. If the uuid cannot be made, the key does nothing and says nothing.
- The Phase 2 audit's M2 got the `RequestAction` enum. The payload stayed flat. Phase 8a brings requests v2 (D42).
- Fix:
  - Typed constructors per action, for example `Request::job_new(folder, profile, files)` and `Request::zmag_copy(mag_id, zmag)`. The TUI no longer assigns fields.
  - `MagId` / `MagFolder` newtypes, at least in TUI data.
- Size M on the TUI side. The format belongs to the requests auditor.

### A12. The loop's rules cannot be tested — medium

- `run.rs:14-92` is one closure that mixes the terminal with policy: collecting answers, the timeout, flushing `later`, refresh timing per screen and reload per screen. Only Logging's path has a test (`run.rs:215`). The lost status in A4 got through because of this.
- `gather()` runs every 2–5 s on every screen. It reads each project's log lines in its own query (`data.rs:15-17`), even on Logging or the Library, where only the header uses the data.
- Fix:
  - Move the policy into `fn tick(cfg, app, now)`, with no terminal, and test answers, timeouts and `later` there.
  - Let each screen declare what it re-reads.
  - Read the project log only on the Project manager.
- Size S–M.

### A13. Tuples and `(bool, String)` in place of named types — low

- Tuples:
  - `app.rs:42` (profiles), `app.rs:45` (mags);
  - `zmag/data.rs:75` (projects);
  - `zmag/mod.rs:80` and `bin.rs:109` (mags to clear);
  - `tui/settings/mod.rs:104` (rows).
- Status and note fields are all `Option<(bool, String)>`:
  - `app.rs:181`;
  - `tui/settings/mod.rs:76`;
  - `clientkeys/mod.rs:101`;
  - `profiles/mod.rs:80`.
- Fix: named structs, and one shared `Note { level, text }`. This goes with A3. Size S.

### A14. Screen-text tests are tied to column padding and repeat the key lines — low

- 58 assertions in these folders depend on runs of three or more spaces. Examples: `logs/view.rs:160-167`, `settings/view.rs:162-163`, `view.rs:688` ("Server       running"), `profiles/tests.rs:110`.
- Key lines are asserted word for word in both settings views (client and server).
- Checking against the mockups is intended and worth keeping. But a column-width change breaks dozens of tests.
- The helpers `key`, `ch`, `press` and `screen` are copied between `server/tests.rs:9-39` and `client/tests.rs:23-46`, and they have drifted. The server's dump file name uses `out.len() % 9973`, so two screens of the same size in one test can overwrite each other.
- `testkit::Server` has no `Drop`. 24 `remove_dir_all` calls in TUI tests leave the folder behind when a test fails.
- Export fixtures are built by hand, twice: `library/data.rs:84-88` and `bins/mod.rs:355-363`.
- Fix:
  - A row matcher that checks the words of a row in order, not the spaces between them.
  - One TUI test-helper module.
  - `Drop` on `testkit::Server`, and a `testkit::export()` helper.
- Size S–M.

### A15. Glob imports, re-exports and history in comments — low

- Children use `use super::*` to pull in `server/mod.rs`'s import list (`mod.rs:27-44`): `app.rs:4`, `keys.rs:4`, `view.rs:4`, `run.rs:4`, `data.rs:3`. A reader cannot see where a name comes from.
- `app.rs:29` re-exports `projects::Counts` as if it were a TUI type.
- `widgets.rs:117-129`: the doc line of `cut` sits on `cut_left`.
- 15 comments in `src/tui` cite hardware tests or commits ("hardware test 2026-12-03", "the test server retest 5a74744"). The rulebook (§6) says no test dates in comments.
- Fix: explicit imports, move the doc line, and move the history to the commit messages. Size S.

## Done well (keep)

- **Keys return intents.** A key returns an `Action`, and the loop does the I/O. With `press` and `screen` on a `TestBackend`, almost every screen is tested without a terminal.
- **Settings' `Step`.** The shared Settings state machine (`tui/settings`) returns a `Step`, and each TUI maps it to its own effect. This is the best pattern in the tree; copy it for the other screens (A5, A9).
- **Selection is kept by id across reloads.** Projects, jobs (following the running job), mags, clips and zmag tabs all keep their selection by id. This is consistent and tested.
- **Shared widgets were mostly adopted.** `popup_frame`, `pane`, `sel`, `TextInput`, and the shared Library and Settings screens are used by both TUIs.
- **Secrets are handled with care.** `Pw` hides itself in debug output and wipes itself on drop (`zmag/mod.rs:52-68`). Private keys are dropped once written.
- **A real round-trip test.** `run.rs:215` sends a Logging save through `apply_spool` and back to the screen, without processes.
