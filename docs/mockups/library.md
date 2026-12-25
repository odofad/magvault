# Library module mockup (ratatui)

> **The screen as built** (PLAN.md D35, Phase 8a step 3, 22 December 2026). The drawings are
> the screen's own test render, on the fixture of `tui::library::fixtures`: two projects, a
> warm and a cold mag, three clips. The client's Library went with D35: browsing on a client
> is `magvault mags` through the gate.

Behaviour source of truth is `PLAN.md` (D35 "The basic Library", D7 for `m` `c` `u` `z`).

## Server library, 150x42

```text
 MAGVAULT  ·  server  ·  Library  ·  magvault · admin                                                                                  server running 
╔ 1 Projects ════════════╗┌ 2 Mags ──────────────────────────────┐┌ 3 Clips ─────────────────────────┐┌ 4 Details ───────────────────────────────────┐
║                        ║│                                      ││                                  ││                                              │
║▶ Bamba_Cutaways        ║│▶ 20250517_0cd8e1               warm  ││▶  A001_C001.mov                  ││ 20250517_0cd8e1                              │
║  open                  ║│  25, 50 fps · 2/3 logged             ││   A001_C002.mov                  ││                                              │
║  Karoo                 ║│  20250412_55d0aa               cold  ││   A001_C003.mov                  ││ state     warm                               │
║  closed                ║│  25 fps · 0/9 logged                 ││                                  ││ camera    sony-pxw-fs5                       │
║                        ║│                                      ││                                  ││ shoot day 2026-12-01                         │
║                        ║│                                      ││                                  ││ fps       25, 50                             │
║                        ║│                                      ││                                  ││ clips     3 (2 logged)                       │
║                        ║│                                      ││                                  ││ size      3 B in 1 files                     │
║                        ║│                                      ││                                  ││ exports   Bamba-Sel done                     │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││ mag folder                                   │
║                        ║│                                      ││                                  ││ 20250517_0cd8e1                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││ clip  A001_C001.mov                          │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│                                      ││                                  ││                                              │
║                        ║│ warm = online on server              ││                                  ││                                              │
║                        ║│ cold = on a zmag only                ││ read-only: mags are              ││ e export the mag                             │
║ open + closed shown    ║│ hot & cold = both                    ││ exported whole                   ││ E export the project                         │
╚════════════════════════╝└──────────────────────────────────────┘└──────────────────────────────────┘└──────────────────────────────────────────────┘
 Bamba_Cutaways: 2 mag(s)   warm 1   cold 1   pulling 0                                                                                               
 Tab pane · ↑↓ move · e export the mag · E export the project · d details · r refresh · F1 · Esc dashboard                                            
                                                                                                                                                      
```

## Server library, 120x36 (minimum)

```text
 MAGVAULT  ·  server  ·  Library  ·  magvault · admin                                                    server running 
╔ 1 Projects ════════╗┌ 2 Mags ────────────────────────┐┌ 3 Clips ───────────────┐┌ 4 Details ─────────────────────────┐
║                    ║│                                ││                        ││                                    │
║▶ Bamba_Cutaways    ║│▶ 20250517_0cd8e1         warm  ││▶  A001_C001.mov        ││ 20250517_0cd8e1                    │
║  open              ║│  25, 50 fps · 2/3 logged       ││   A001_C002.mov        ││                                    │
║  Karoo             ║│  20250412_55d0aa         cold  ││   A001_C003.mov        ││ state     warm                     │
║  closed            ║│  25 fps · 0/9 logged           ││                        ││ camera    sony-pxw-fs5             │
║                    ║│                                ││                        ││ shoot day 2026-12-01               │
║                    ║│                                ││                        ││ fps       25, 50                   │
║                    ║│                                ││                        ││ clips     3 (2 logged)             │
║                    ║│                                ││                        ││ size      3 B in 1 files           │
║                    ║│                                ││                        ││ exports   Bamba-Sel done           │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││ mag folder                         │
║                    ║│                                ││                        ││ 20250517_0cd8e1                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││ clip  A001_C001.mov                │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│ warm = online on server        ││                        ││                                    │
║                    ║│ cold = on a zmag only          ││ read-only: mags are    ││ e export the mag                   │
║ open + closed shown║│ hot & cold = both              ││ exported whole         ││ E export the project               │
╚════════════════════╝└────────────────────────────────┘└────────────────────────┘└────────────────────────────────────┘
 Bamba_Cutaways: 2 mag(s)   warm 1   cold 1   pulling 0                                                                 
 Tab pane · ↑↓ move · e export the mag · E export the project · d details · r refresh · F1 · Esc dashboard              
                                                                                                                        
```

## Export name popup (`E`), 120x36

```text
 MAGVAULT  ·  server  ·  Library  ·  magvault · admin                                                    server running 
╔ 1 Projects ════════╗┌ 2 Mags ────────────────────────┐┌ 3 Clips ───────────────┐┌ 4 Details ─────────────────────────┐
║                    ║│                                ││                        ││                                    │
║▶ Bamba_Cutaways    ║│▶ 20250517_0cd8e1         warm  ││▶  A001_C001.mov        ││ 20250517_0cd8e1                    │
║  open              ║│  25, 50 fps · 2/3 logged       ││   A001_C002.mov        ││                                    │
║  Karoo             ║│  20250412_55d0aa         cold  ││   A001_C003.mov        ││ state     warm                     │
║  closed            ║│  25 fps · 0/9 logged           ││                        ││ camera    sony-pxw-fs5             │
║                    ║│                                ││                        ││ shoot day 2026-12-01               │
║                    ║│                                ││                        ││ fps       25, 50                   │
║                    ║│                                ││                        ││ clips     3 (2 logged)             │
║                    ║│                                ││                        ││ size      3 B in 1 files           │
║                    ║│       ╔ Export name ═════════════════════════════════════════════╗s   Bamba-Sel done           │
║                    ║│       ║                                                          ║                             │
║                    ║│       ║  Export every mag of Bamba_Cutaways (2)                  ║lder                         │
║                    ║│       ║  whole, as ingested, into a folder in the bins:          ║17_0cd8e1                    │
║                    ║│       ║  letters, digits, - _ . only                             ║                             │
║                    ║│       ║  ┌────────────────────────────────────────────────┐      ║A001_C001.mov                │
║                    ║│       ║  │ Bamba_Cutaways▏                                │      ║                             │
║                    ║│       ║  └────────────────────────────────────────────────┘      ║                             │
║                    ║│       ║  This project's exports (a name of one adds to it):      ║                             │
║                    ║│       ║  Bamba-Cutaways                                          ║                             │
║                    ║│       ║  A cold mag is pulled back from its zmag first.          ║                             │
║                    ║│       ║  Enter export · Esc cancel                               ║                             │
║                    ║│       ╚══════════════════════════════════════════════════════════╝                             │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│                                ││                        ││                                    │
║                    ║│ warm = online on server        ││                        ││                                    │
║                    ║│ cold = on a zmag only          ││ read-only: mags are    ││ e export the mag                   │
║ open + closed shown║│ hot & cold = both              ││ exported whole         ││ E export the project               │
╚════════════════════╝└────────────────────────────────┘└────────────────────────┘└────────────────────────────────────┘
 Bamba_Cutaways: 2 mag(s)   warm 1   cold 1   pulling 0                                                                 
 Tab pane · ↑↓ move · e export the mag · E export the project · d details · r refresh · F1 · Esc dashboard              
                                                                                                                        
```

## Panes

- **1 Projects:** Unassigned first, then open, then closed projects (`magvault-library-projects/1`).
- **2 Mags:** the project's mags by display name, two lines each: the name (cut in its middle,
  keeping the mag number; `d`: the folder without its UUID) with its state (`warm`, `cold`,
  `hot & cold`, `pulling`), then its frame rates and logged count.
- **3 Clips:** the selected mag's clips, read-only: mags are exported whole (D35).
- **4 Details:** the selected mag: state, camera, shoot day, location, kind, frame rates,
  clips (logged), size and files, the exports it is on with its copy state there, its folder
  (whole, broken after `_` and then `-`), and the selected clip. `d` adds the mag's id.
- The strip under the panes counts the project's mags by state.

## Keys

| Key | Action |
|---|---|
| Tab, ← →, Enter | next / previous pane |
| ↑↓ | project, mag or clip |
| Space, Shift+↑↓ | mark the mag (`*` before its name), mark on; the strip says `2 mags selected`. `e`, `m`, `c`, `u` and `z` act on the marked mags. Esc takes the marks away first |
| `e` | export the selected mag, or the marked ones: the name popup offers its display name (in a form the bins take) |
| `E` | export every mag of the project: the popup offers the project's name |
| `/` | the basic search: type the words, Enter runs it; the Mags pane becomes `2 Search` with the mags found (name and state, then project and matching clips); Enter opens one in its project, `/` changes the words, Esc closes |
| `m` | move the selected mag: a popup of open real projects and Unassigned (not the one browsed), filtered as you type; Enter asks `Move <mag> from <A> to <B>?` |
| `c` | copy it to another project (the same popup); it stays where it is |
| `u` | remove it from the project browsed, asking first (how many of the project's exports it is on); its last project gone, it returns to Unassigned |
| `z` | send the marked mags, or the project, to a zmag (the Project manager's popup) |
| `d`, `r`, F1, Esc | details, read again, help, dashboard |

In the name popup, a name of one of the project's exports adds the mags to it; a new name
creates the export (`export-create`), then each mag is added (`export-add`). A name another
project's export has is refused in the popup and nothing is sent. Exports are the admin's: a
producer's `e` / `E` says so under the details. serve's export worker copies each mag and
shows the folder in the bins once every mag is in (D35 step 2).

`m`, `c`, `u` and `z` are the admin's, as exports are. Closed projects keep their mags and
take none; temps are approved or merged in the Project manager, not targets (D3). Each is
one request (`mag-move`, `mag-copy`, `mag-remove`), and serve rewrites the mag card after it.
Several marked mags go in one request, all or none (D7); with none marked, `z` sends the whole
project.
