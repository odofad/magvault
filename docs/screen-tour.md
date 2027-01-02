# Screen tour

The screens and states a hardware test captures at a phase gate, and after any change to a screen (rules: `docs/testing-guidelines.md` section 11). Each state is captured at **150x42** and **120x36**, as text; add a PNG where the note says colour matters. A state that cannot be reached on the test machine is listed in the run's `index.md` as not captured, with why.

The capture name is `cap-<screen>-<state>-<size>.txt`, using the short names below (`zmag-health-path-down-150x42.txt`).

Colour matters (PNG too): **[c]**.

## Server TUI (`magvault` as an admin; producer-only states as a producer)

| Screen | Short name | States |
|---|---|---|
| Dashboard | `dash` | idle; another module selected with `↓` (the `▶` marker moves, D25); the Health row ok, and with problems (D34); with a request waiting for serve; with a refusal in the footer **[c]**; F1 help; as a producer (admin-only entries hidden or refused) |
| Projects | `projects` | list; new project form; edit form with an invalid field **[c]**; merge a project from the field popup; discard changes? popup; confirm popup |
| Encoder | `encoder` | queue with a job running and one waiting; new job popup (each step); a failed job **[c]** |
| Logging | `logging` | mags list; a mag's clips; a clip's log fields being edited; a refusal **[c]** |
| Library | `library` | Unsorted, open and closed projects; a project's mags (frame rates, logged count) with the Details pane; a warm & cold mag **[c]**; `e` name popup offering the mag's name, with the project's exports listed; `E` offering the project's name; a name refused (another project's export) **[c]**; a producer's `e` refused **[c]**; `/` words being typed; search results (mags with project and matching clips); a search that finds nothing; `m` project popup (filtered); its question; `u` question; a move refused (closed project) **[c]**; the Details pane after an export (the mag's exports with their copy state) |
| Export bins | `bins` | list of exports; one export's clips; empty |
| Settings | `settings` | as admin; as a producer: refused with a notice (Settings are the admin's); a value refused **[c]** |
| Logs | `logs` | today's log following; a WARN and an ERROR line **[c]**; filtered |
| Access | `access` | people, shared computers, computers that joined the old way, programs; one computer of a person taken away (Tab, `x`); the form of a person; the code (redact it); the three words; a computer let in; take away, asked; a program's key generated (redact the key body), Esc on it (revoked) |
| Welcome (client) | `welcome` | nothing typed; a code not taken **[c]**; the three words; let in; on a computer that has a server (This computer, `c`) |
| Zmag manager, main | `zmag` | no zmag; one zmag selected with mags and copies; nine zmags (tab strip scrolled, ‹ ›); a forgotten zmag selected; a remote station's zmag; copy running with progress; a burst of `c` kept while waiting **[c]**; eject confirm; forget popup (name typed); import (`i`) password popup |
| Zmag snapshots | `zmag-snaps` | list; hold / release; confirm destroy popup; a held snapshot refused for destroy **[c]** |
| Zmag pool health | `zmag-health` | ONLINE pool **[c]**; DEGRADED pool with a drive FAULTED and the `[!] replace` line **[c]**; multipath drive with both paths up; a path down (amber row and `[!]` line) **[c]**; SMART panel after `m` (ATA, SAS); replace popup with nothing chosen; replace popup with a drive chosen; a drive SMART failing in the replace popup (red, skipped) **[c]**; "not listed" line in the replace popup, whole **[c]**; helper refusal of a failing drive (notice popup) |
| Zmag new | `zmag-create` | raw drive list with serials; a dual-ported drive (one row, paths note); mixed sizes note; four marked with the confirm pane; a drive SMART failing (red, Space refused) **[c]**; "not listed" line, whole **[c]**; password popup |
| Zmag recycle bin | `zmag-bin` | empty; mags warm & cold with one marked; clear popup (`yes` typed); cleared mags waiting to be deleted with the size in the total **[c]**; after the delete (status names each mag) |
| Profile Editor | `profiles` | camera profile open; encoder profile with the locked rows; a value being typed; a blocked save (✖ check wrapped, "Save blocked until valid.") **[c]**; an encoder profile in use (⚠ lines) **[c]**; new id popup; duplicate popup; delete popup with the in-use warning; "Discard changes?" popup; as a producer (refused notice) |
| sudo popup | `sudo` | password being typed (dots only); wrong password refusal **[c]** |
| Lost database | `restore` | lost; damaged; a drive may not be connected; the three steps; a mag that could not be read |
| Manual | `manual` | F1 then F3 on a screen; the contents (Tab). Both windows |
| Locations and people | `lists` | a place from the field waiting; merge it into another |
| About | `about` | F1 help with the `F2 About Magvault` line; the About popup (rhino, version and commit, licence, crates by licence, tools) (D44) |

## Client TUI (`magvault-client` on the field client)

| Screen | Short name | States |
|---|---|---|
| Dashboard | `cdash` | connected; server unreachable **[c]**; F1 help |
| Ingest | `ingest` | no card; a card found with its field set; copying with progress; verified; a refusal (staging, space) **[c]**; project picker; new project input |
| Prepare (USB) | `prepare` | drive list; confirm; password popup; done |
| Clean | `clean` | confirm with the mags count; done |
| Job card | `jobcard` | an open project's requirements; editing as a producer key; refused for a non-producer key **[c]** |
| This computer | `csettings` | the facts, the pick |
| Places | `places` | the location line being typed; "Did you mean"; a new place; a list with no places yet |
| Stubs | `cstub` | Logging and Server dashboard stubs (say what they are) |
| About | `cabout` | F1 help with the `F2 About Magvault` line; the About popup, as on the server (D44) |

## Keeping this list current

A change that adds or changes a screen, a popup or a state that shows a warning updates this file in the same commit.
