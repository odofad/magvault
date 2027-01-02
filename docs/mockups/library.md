# Library module mockup (ratatui)

> **The screen as built** (PLAN.md D35, Phase 8a step 3, 22 December 2026). The drawings are
> the screen's own test render, on the fixture of `tui::library::fixtures`: two projects, a
> warm and a cold mag, three clips. The client's Library went with D35: browsing on a client
> is `magvault mags` through the gate.

Behaviour source of truth is `PLAN.md` (D35 "The basic Library", D7 for `m` `c` `x`).

## Server library, 150x42

```text
 MAGVAULT   Library                                                                                                                 admin   ● running
╭─ Projects ───────────────╮╭─ Mags ───────────────────────────────╮╭─ Clips ────────────────────────╮╭─ Details ────────────────────────────────────╮
│ Open                     ││                                      ││                                ││                                              │
│ ▶ Bamba Cutaways  2 mags ││  20250517_0cd8e1               warm  ││▶  A001_C001.mov                ││ 27 Nov 2026 · Bamba Cutaways · FX6 · Mag 02  │
│                          ││  25, 50 fps · 2/3 logged             ││   A001_C002.mov                ││                                              │
│ Closed                   ││▶ 27 Nov 2026 · FX6 · Mag 02    cold  ││   A001_C003.mov                ││ state     cold                               │
│   Karoo           0 mags ││  25 fps · 0/9 logged                 ││                                ││ camera    sony-fx6                           │
│                          ││                                      ││                                ││ project   Bamba_Cutaways (Mag 02)            │
│                          ││                                      ││                                ││ shoot day 27 Nov 2026                        │
│                          ││                                      ││                                ││ location  Serengeti                          │
│                          ││                                      ││                                ││ fps       25                                 │
│                          ││                                      ││                                ││ clips     9 (0 logged)                       │
│                          ││                                      ││                                ││ size      118.0 GB in 11 files               │
│                          ││                                      ││                                ││ copies    ✓ zmag-03 · 14 Dec 2026            │
│                          ││                                      ││                                ││           ✓ zmag-07 · 2 Dec 2026             │
│                          ││                                      ││                                ││ ! not brought back: a file did not match     │
│                          ││                                      ││                                ││ exports   none                               │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││ mag folder                                   │
│                          ││                                      ││                                ││ 20250412_55d0aa                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││ clip  A001_C001.mov                          │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││                                      ││                                ││                                              │
│                          ││ warm = on the server                 ││                                ││                                              │
│                          ││ cold = on a zmag only                ││ read-only: mags are            ││                                              │
│                          ││ warm & cold = both                   ││ exported whole                 ││                                              │
╰──────────────────────────╯╰──────────────────────────────────────╯╰────────────────────────────────╯╰──────────────────────────────────────────────╯
 Bamba Cutaways: 2 mags   warm 1   cold 1   coming back 0
 u bring back   / search   F1 all keys   Esc dashboard
```

## Server library, 120x36 (minimum)

```text
 MAGVAULT   Library                                                                                   admin   ● running
╭─ Projects ───────────╮╭─ Mags ─────────────────────────╮╭─ Clips ──────────────╮╭─ Details ──────────────────────────╮
│ Open                 ││                                ││                      ││                                    │
│ ▶ Bamba Cutaways   2 ││  20250517_0cd8e1         warm  ││▶  A001_C001.mov      ││ Bamba Cutaways · FX6 · Mag 02      │
│                      ││  25, 50 fps · 2/3 logged       ││   A001_C002.mov      ││                                    │
│ Closed               ││▶ 27 Nov 2026 FX6 Mag 02  cold  ││   A001_C003.mov      ││ state     cold                     │
│   Karoo       0 mags ││  25 fps · 0/9 logged           ││                      ││ camera    sony-fx6                 │
│                      ││                                ││                      ││ project   Bamba_Cutaways (Mag 02)  │
│                      ││                                ││                      ││ shoot day 27 Nov 2026              │
│                      ││                                ││                      ││ location  Serengeti                │
│                      ││                                ││                      ││ fps       25                       │
│                      ││                                ││                      ││ clips     9 (0 logged)             │
│                      ││                                ││                      ││ size      118.0 GB in 11 files     │
│                      ││                                ││                      ││ copies    ✓ zmag-03 · 14 Dec 2026  │
│                      ││                                ││                      ││           ✓ zmag-07 · 2 Dec 2026   │
│                      ││                                ││                      ││ ! not brought back: a file did not │
│                      ││                                ││                      ││   match                            │
│                      ││                                ││                      ││ exports   none                     │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││ mag folder                         │
│                      ││                                ││                      ││ 20250412_55d0aa                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││ clip  A001_C001.mov                │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││ warm = on the server           ││                      ││                                    │
│                      ││ cold = on a zmag only          ││ read-only: mags are  ││                                    │
│                      ││ warm & cold = both             ││ exported whole       ││                                    │
╰──────────────────────╯╰────────────────────────────────╯╰──────────────────────╯╰────────────────────────────────────╯
 Bamba Cutaways: 2 mags   warm 1   cold 1   coming back 0
 u bring back   / search   F1 all keys   Esc dashboard
```

## Export name popup (`e` in the projects pane), 120x36

```text
 MAGVAULT   Library                                                                                   admin   ● running
╭─ Projects ───────────╮╭─ Mags ─────────────────────────╮╭─ Clips ──────────────╮╭─ Details ──────────────────────────╮
│ Open                 ││                                ││                      ││                                    │
│ ▶ Bamba Cutaways   2 ││▶ 20250517_0cd8e1         warm  ││▶  A001_C001.mov      ││ 20250517_0cd8e1                    │
│                      ││  25, 50 fps · 2/3 logged       ││   A001_C002.mov      ││                                    │
│ Closed               ││  20250412_55d0aa         cold  ││   A001_C003.mov      ││ state     warm                     │
│   Karoo       0 mags ││  25 fps · 0/9 logged           ││                      ││ camera    sony-pxw-fs5             │
│                      ││                                ││                      ││ project   Bamba (Mag 01)           │
│                      ││                                ││                      ││ shoot day 1 Dec 2026               │
│                      ││                                ││                      ││ fps       25, 50                   │
│                      ││                                ││                      ││ clips     3 (2 logged)             │
│                      ││     ╭─ Export name ────────────────────────────────────────────╮    3 B in 1 files           │
│                      ││     │                                                          │s   Bamba-Sel done           │
│                      ││     │  Export every mag of Bamba_Cutaways (2)                  │                             │
│                      ││     │  whole, as ingested, into a folder in the bins:          │lder                         │
│                      ││     │  letters, digits, - _ . only                             │17_0cd8e1                    │
│                      ││     │  ╭────────────────────────────────────────────────╮      │                             │
│                      ││     │  │ Bamba_Cutaways▏                                │      │A001_C001.mov                │
│                      ││     │  ╰────────────────────────────────────────────────╯      │                             │
│                      ││     │  This project's exports (a name of one adds to it):      │                             │
│                      ││     │  Bamba-Cutaways, Old (removed)                           │                             │
│                      ││     │  A cold mag is pulled back from its zmag first.          │                             │
│                      ││     │  Enter export   Esc cancel                               │                             │
│                      ││     ╰──────────────────────────────────────────────────────────╯                             │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││                                ││                      ││                                    │
│                      ││ warm = on the server           ││                      ││                                    │
│                      ││ cold = on a zmag only          ││ read-only: mags are  ││                                    │
│                      ││ warm & cold = both             ││ exported whole       ││                                    │
╰──────────────────────╯╰────────────────────────────────╯╰──────────────────────╯╰────────────────────────────────────╯
 Bamba Cutaways: 2 mags   warm 1   cold 1   coming back 0
 Enter its mags   e export the whole project   / search   F1 all keys   Esc dashboard
```

## Panes

- **Projects:** in groups: waiting (for the operator, or made in the field), open, closed.
  Unsorted leads the open ones while it holds mags. Each has its number of mags. The Project
  manager draws the same list (`tui/projects.rs`).
- **Mags:** the project's mags by display name, two lines each: the name (cut in its middle,
  keeping the mag number; `d`: the folder without its UUID) with its state (`warm`, `cold`,
  `warm & cold`, `coming back`), then its frame rates and logged count.
- **Clips:** the selected mag's clips, read-only: mags are exported whole (D35).
- **Details:** the selected mag: state, camera, shoot day, location, kind, frame rates,
  clips (logged), size and files, the exports it is on with its copy state there, its folder
  (whole, broken after `_` and then `-`), and the selected clip. `d` adds the mag's id.
- The strip under the panes counts the project's mags by state.

## Keys

| Key | Action |
|---|---|
| Tab, ← →, Enter | next / previous pane |
| ↑↓ | project, mag or clip |
| Space, Shift+↑↓ | mark the mag (`*` before its name), mark on; the strip says `2 mags selected`. `e`, `m`, `c` and `x` act on the marked mags. Esc takes the marks away first |
| `e` | export the selected mag, or the marked ones: the name popup offers its display name (in a form the bins take). In the projects pane: every mag of the project, under the project's name |
| `/` | the basic search: type the words, Enter runs it; the Mags pane becomes `2 Search` with the mags found (name and state, then project and matching clips); Enter opens one in its project, `/` changes the words, Esc closes |
| `m` | move the selected mag: a popup of open projects and Unassigned (not the one browsed), filtered as you type; Enter asks `Move <mag> from <A> to <B>?` |
| `c` | copy it to another project (the same popup); it stays where it is |
| `x` | remove it from the project browsed, asking first (how many of the project's exports it is on); its last project gone, it returns to Unassigned |
| `d`, `r`, F1, Esc | details, read again, help, dashboard |

In the name popup, a name of one of the project's exports adds the mags to it; a new name
creates the export (`export-create`), then each mag is added (`export-add`). A name another
project's export has is refused in the popup and nothing is sent. Exports are the admin's: a
producer's `e` says so under the details. serve's export worker copies each mag and
shows the folder in the bins once every mag is in (D35 step 2).

`m`, `c` and `x` are the admin's, as exports are. Closed projects keep their mags and
take none; projects from the field are approved or merged in the Project manager, not targets (D3). Each is
one request (`mag-move`, `mag-copy`, `mag-remove`), and serve rewrites the mag card after it.
Several marked mags go in one request, all or none (D7).
