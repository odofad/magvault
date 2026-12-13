# Library module mockup (ratatui)

> **Mockup.** Design reference for the Library module. The server and client screens exist (first pass); where they differ from the drawings is in "Implementation notes" at the end.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, key letters and all sample values are placeholders until the shared theme is defined.

Behaviour source of truth is `PLAN.md` ("Library module", "Export bins", "exportcard.txt"). The module is available on both server and client with the same four-pane layout.

## Server library, 150x42

```text
 MAGVAULT  ·  Library                                                                                                                 server · odofad
┌─ 1 Projects ───────────┐┌─ 2 Mags ───────────────────┐╔═ 3 Clips ════════════════════════════════╗┌─ 4 Player and export list ─────────────────────┐
│                        ││                            │║                                          ║│                                                │
│   ACME_Campaign_2025   ││ ▶ 20250517_0cd8e1    warm  │║                                          ║│                                                │
│   open                 ││   20250412_55d0aa    cold  │║   A001_C001.mov                          ║│                                                │
│ ▶ Bamba_Cutaways       ││   20250410_11ab90    warm  │║  +A001_C002.mov                          ║│                   video area                   │
│   open                 ││                            │║ ▶ A001_C003.mov                          ║│                   320p proxy                   │
│   Karoo_Doc_2024       ││                            │║  +A001_C004.mov                          ║│                                                │
│   closed               ││                            │║   A001_C005.mov                          ║│                                                │
│   Studio_Promo         ││                            │║   A001_C006.mov                          ║│                                                │
│   closed               ││                            │║   A001_C007.mov                          ║│ ▶  A001_C003.mov                               │
│                        ││                            │║   A001_C008.mov                          ║│ ████████░░░░░░░░░░░░░░░░░░  00:12 / 00:36      │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ ────────────────────────────────────────────── │
│                        ││                            │║                                          ║│ Export list (exportcard.txt)                   │
│                        ││                            │║                                          ║│ name  Bamba-Cutaways                           │
│                        ││                            │║                                          ║│ mag / clip                        in     out   │
│                        ││                            │║                                          ║│ 20250517_0cd8e1                           warm │
│                        ││                            │║                                          ║│   A001_C002.mov                                │
│                        ││                            │║                                          ║│   A001_C004.mov                   01:12  01:45 │
│                        ││                            │║                                          ║│ 20250412_55d0aa                           cold │
│                        ││                            │║                                          ║│   B002_C010.mov                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ card updated on every add                      │
│                        ││                            │║                                          ║│ previous version kept as .backup               │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ e starts the media copy.                       │
│                        ││                            │║                                          ║│ Cold clips create a cold-pull                  │
│                        ││                            │║                                          ║│ request for the Zmag manager.                  │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││ warm = online on server    │║ + already on the export list             ║│                                                │
│ open + closed shown    ││ cold = on a zmag only      │║ a add to list                            ║│                                                │
└────────────────────────┘└────────────────────────────┘╚══════════════════════════════════════════╝└────────────────────────────────────────────────┘
 Export list   warm 2   cold 1   pulling 0
 Tab pane · ↑↓ move · Enter select · a add to list · e export · Esc dashboard
```

## Server library, 120x36 (minimum)

```text
 MAGVAULT  ·  Library                                                                                   server · odofad
┌─ 1 Projects ─────────┐┌─ 2 Mags ─────────────────┐╔═ 3 Clips ══════════════════╗┌─ 4 Player and export list ─────────┐
│                      ││                          │║                            ║│                                    │
│   ACME_Campaign_2025 ││ ▶ 20250517_0cd8e1  warm  │║                            ║│                                    │
│   open               ││   20250412_55d0aa  cold  │║   A001_C001.mov            ║│             video area             │
│ ▶ Bamba_Cutaways     ││   20250410_11ab90  warm  │║  +A001_C002.mov            ║│             320p proxy             │
│   open               ││                          │║ ▶ A001_C003.mov            ║│                                    │
│   Karoo_Doc_2024     ││                          │║  +A001_C004.mov            ║│                                    │
│   closed             ││                          │║   A001_C005.mov            ║│ ▶  A001_C003.mov                   │
│   Studio_Promo       ││                          │║   A001_C006.mov            ║│ ████░░░░░░░░░░  00:12 / 00:36      │
│   closed             ││                          │║   A001_C007.mov            ║│                                    │
│                      ││                          │║   A001_C008.mov            ║│ ────────────────────────────────── │
│                      ││                          │║                            ║│ Export list (exportcard.txt)       │
│                      ││                          │║                            ║│ name  Bamba-Cutaways               │
│                      ││                          │║                            ║│ mag / clip            in     out   │
│                      ││                          │║                            ║│ 20250517_0cd8e1               warm │
│                      ││                          │║                            ║│   A001_C002.mov                    │
│                      ││                          │║                            ║│   A001_C004.mov       01:12  01:45 │
│                      ││                          │║                            ║│ 20250412_55d0aa               cold │
│                      ││                          │║                            ║│   B002_C010.mov                    │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│ card updated on every add          │
│                      ││                          │║                            ║│ previous version kept as .backup   │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│ e starts the media copy.           │
│                      ││                          │║                            ║│ Cold clips create a cold-pull      │
│                      ││                          │║                            ║│ request for the Zmag manager.      │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│                                    │
│                      ││ warm = online on server  │║ + already on the export list│                                    │
│ open + closed shown  ││ cold = on a zmag only    │║ a add to list              ║│                                    │
└──────────────────────┘└──────────────────────────┘╚════════════════════════════╝└────────────────────────────────────┘
 Export list   warm 2   cold 1   pulling 0
 Tab pane · ↑↓ move · Enter select · a add to list · e export · Esc dashboard
```

## Client library, 150x42

```text
 MAGVAULT  ·  Library (client)                                                                                              ● server syncing · odofad
┌─ 1 Projects ───────────┐┌─ 2 Mags ───────────────────┐╔═ 3 Clips ════════════════════════════════╗┌─ 4 Player and export list ─────────────────────┐
│                        ││                            │║                                          ║│                                                │
│   ACME_Campaign_2025   ││ ▶ 20250517_0cd8e1    warm  │║   clip                        proxy      ║│                                                │
│   open                 ││   20250412_55d0aa    cold  │║   A001_C001.mov               ● local    ║│                                                │
│ ▶ Bamba_Cutaways       ││   20250410_11ab90    warm  │║  +A001_C002.mov               ● local    ║│                   video area                   │
│   open                 ││                            │║ ▶ A001_C003.mov               ○ missing  ║│                   320p proxy                   │
│   Karoo_Doc_2024       ││                            │║  +A001_C004.mov               ◐ pulling  ║│                                                │
│   closed               ││                            │║   A001_C005.mov               ○ missing  ║│                                                │
│   Studio_Promo         ││                            │║   A001_C006.mov               ● local    ║│                                                │
│   closed               ││                            │║   A001_C007.mov               ● local    ║│ ▶  A001_C003.mov                               │
│                        ││                            │║   A001_C008.mov               ● local    ║│ ████████░░░░░░░░░░░░░░░░░░  00:12 / 00:36      │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ ────────────────────────────────────────────── │
│                        ││                            │║                                          ║│ Export list (exportcard.txt)                   │
│                        ││                            │║                                          ║│ name  Bamba-Cutaways                           │
│                        ││                            │║                                          ║│ mag / clip                        in     out   │
│                        ││                            │║                                          ║│ 20250517_0cd8e1                           warm │
│                        ││                            │║                                          ║│   A001_C002.mov                                │
│                        ││                            │║                                          ║│   A001_C004.mov                   01:12  01:45 │
│                        ││                            │║                                          ║│ 20250412_55d0aa                        pulling │
│                        ││                            │║                                          ║│   B002_C010.mov                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ card updated on every add                      │
│                        ││                            │║                                          ║│ previous version kept as .backup               │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│ Pending request                                │
│                        ││                            │║                                          ║│ Export sent to server.                         │
│                        ││                            │║                                          ║│ Waiting for cold pull of 55d0aa.               │
│                        ││                            │║                                          ║│ Finished files can be pulled                   │
│                        ││                            │║                                          ║│ when the server is done.                       │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││                            │║                                          ║│                                                │
│                        ││ warm = online on server    │║ + already on the export list             ║│                                                │
│ open + closed shown    ││ cold = on a zmag only      │║ a add to list                            ║│                                                │
└────────────────────────┘└────────────────────────────┘╚══════════════════════════════════════════╝└────────────────────────────────────────────────┘
 Export list   warm 2   cold 0   pulling 1      proxies: pulling 1 · missing 2      export request pending
 Tab pane · ↑↓ move · Enter select · a add to list · e export · p pull proxies · Esc dashboard
```

## Client library, 120x36 (minimum)

```text
 MAGVAULT  ·  Library (client)                                                                ● server syncing · odofad
┌─ 1 Projects ─────────┐┌─ 2 Mags ─────────────────┐╔═ 3 Clips ══════════════════╗┌─ 4 Player and export list ─────────┐
│                      ││                          │║                            ║│                                    │
│   ACME_Campaign_2025 ││ ▶ 20250517_0cd8e1  warm  │║   clip          proxy      ║│                                    │
│   open               ││   20250412_55d0aa  cold  │║   A001_C001.mov ● local    ║│             video area             │
│ ▶ Bamba_Cutaways     ││   20250410_11ab90  warm  │║  +A001_C002.mov ● local    ║│             320p proxy             │
│   open               ││                          │║ ▶ A001_C003.mov ○ missing  ║│                                    │
│   Karoo_Doc_2024     ││                          │║  +A001_C004.mov ◐ pulling  ║│                                    │
│   closed             ││                          │║   A001_C005.mov ○ missing  ║│ ▶  A001_C003.mov                   │
│   Studio_Promo       ││                          │║   A001_C006.mov ● local    ║│ ████░░░░░░░░░░  00:12 / 00:36      │
│   closed             ││                          │║   A001_C007.mov ● local    ║│                                    │
│                      ││                          │║   A001_C008.mov ● local    ║│ ────────────────────────────────── │
│                      ││                          │║                            ║│ Export list (exportcard.txt)       │
│                      ││                          │║                            ║│ name  Bamba-Cutaways               │
│                      ││                          │║                            ║│ mag / clip            in     out   │
│                      ││                          │║                            ║│ 20250517_0cd8e1               warm │
│                      ││                          │║                            ║│   A001_C002.mov                    │
│                      ││                          │║                            ║│   A001_C004.mov       01:12  01:45 │
│                      ││                          │║                            ║│ 20250412_55d0aa            pulling │
│                      ││                          │║                            ║│   B002_C010.mov                    │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│ card updated on every add          │
│                      ││                          │║                            ║│ previous version kept as .backup   │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│ Pending request                    │
│                      ││                          │║                            ║│ Export sent to server.             │
│                      ││                          │║                            ║│ Waiting for cold pull of 55d0aa.   │
│                      ││                          │║                            ║│ Finished files can be pulled       │
│                      ││                          │║                            ║│ when the server is done.           │
│                      ││                          │║                            ║│                                    │
│                      ││                          │║                            ║│                                    │
│                      ││ warm = online on server  │║ + already on the export list│                                    │
│ open + closed shown  ││ cold = on a zmag only    │║ a add to list              ║│                                    │
└──────────────────────┘└──────────────────────────┘╚════════════════════════════╝└────────────────────────────────────┘
 Export list   warm 2   cold 0   pulling 1      proxies: pulling 1 · missing 2      export request pending
 Tab pane · ↑↓ move · Enter select · a add to list · e export · p pull proxies · Esc dashboard
```

The server screens show an export list that includes a cold clip, so the cold-pull behaviour is visible. The client screens show the same list after Export, with a pending request and the cold clip being pulled.

## Panes (server and client)

| # | Pane | Notes |
|---|------|-------|
| 1 | Projects | Projects with their open / closed status. The library is the one place closed projects appear. |
| 2 | Mags | Mags of the selected project. Each is warm (online on the server) or cold (on a zmag only). |
| 3 | Clips | Clips of the selected mag. A `+` marks clips already on the export list. On the client each clip also shows its proxy status: local / missing / pulling. |
| 4 | Player and export list | The player (320p proxy) above the export list. The export list is the export card (`exportcard.txt`): name, then clips grouped by mag folder, with optional in / out points. |

A status strip at the bottom shows warm / cold / pulling for the clips on the export list.

## Export list (the export card)

- The list the operator sees is `exportcard.txt`. The program uses the card to know which mags and clips to pull.
- Add to list updates the card immediately. The current card is first copied to `exportcard.txt.backup` (single previous version).
- Export starts the media copy into the export bin. If any clip is cold, a cold-pull request is created for the Zmag manager.
- Card fields shown: name, mag folder, original filename, optional in / out.

## Client differences

- Keeps a local cache of 320p proxies (path in the client `path.conf`, for example `client-proxies/`).
- Clip list shows proxy status: local / missing / pulling.
- Pull proxies fetches missing 320p proxies for the mags being browsed (also automatic on connect).
- Export creates a request on the server. When the server finishes, including any cold pull, the client can pull the finished files.
- Offline: browse recently synced mags and build a list. Export is queued until the client is connected.

## Keys (proposals)

| Key | Action |
|-----|--------|
| `Tab` / `Shift+Tab` | Next / previous pane |
| `Up` / `Down` | Move within a list |
| `Enter` | Select the project / mag / clip |
| `a` | Add the selected clip to the export list |
| `e` | Export (start the media copy, or create the request on a client) |
| `p` | Pull proxies (client only) |
| `Esc` | Return to the dashboard (shared convention) |

All sample values (projects, mags, clips, in / out points, proxy states) are placeholders.

## Implementation notes (first pass)

What the screens do today, where it differs from the drawings above.

Both:
- The player is a placeholder ("Playback comes in a later pass"). There is no progress bar.
- `e` records the export and asks the Zmag manager for its cold mags; the media copy comes later. After `e` the list shows `started <time>`, and `pull requested: <mag folder>` for each cold mag.
- Keys line: `Tab pane · ↑↓ move · Enter next pane · a add to list · e export · r refresh · F1 · Esc dashboard` (the client adds `p pull proxies`).
- With no export open, the first `a` asks for the export's name in a popup that lists the project's exports. A new name creates the export; the name of one of them reopens it and adds the clip (leaving the Library closes the open export; this is how it comes back, as well as Export bins → `e`). A name another project's export has is refused in the popup and nothing is sent. In another project, `a` closes the open export (its name reopens it) and asks for a name.
- A cold mag whose folder is still on the server (evicted, not cleared) shows `hot & cold`, in the Mags pane and on the export list; the Mags legend has a third line, `hot & cold = both`. Exporting a clip of it brings it online without a copy.

Client (the gate commands make these visible):
- The title is `Library`. The client reads everything through the gate (`library-projects`, `library-mags`, `library-clips`, `library-exports`, `library-export`); while a read is on its way the Clips pane says `reading from the server …`. A read that fails shows its reason under the export list.
- Clips: no `clip / proxy` heading and no dot glyphs; the proxy state is a word at the right of the row: `local` (in `proxy_cache`), `missing` (on the server, not here), `pulling`, and a fourth state, `not made`: the server has no proxy for the clip yet, so there is nothing to pull. Only a proxy the server has made can be pulled.
- The status strip adds `Proxies   local N   missing N   pulling N`, counted over the browsed mag's clips (not the export list). There is no `export request pending` word: a request waits for serve's answer (up to 30 s) and the keys line says `sending to the server …` meanwhile.
- `p` pulls the browsed mag's missing proxies (not every mag being browsed, and not automatically on connect).
- `a` and `e` are requests sent through the gate into this key's queue; serve applies them as the server's own (logged with the key's label) and the gate hands back the answer. A refusal shows under the export list. Online only.
- The export list adds `(on the server: serve writes it)` under the card lines, and `waiting for its cold mags` once started while a cold pull is open.

Not done (described only):
- Offline browsing and building a list: the client would keep the gate's last answers per project and mag beside the proxy cache, and queue export requests in a local file, sent in order with their sequence numbers once the gate answers.
- Pulling the finished files when the server is done (the media copy comes first).
