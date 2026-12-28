# Dashboard mockup (ratatui)

> The dashboard (landing screen). The screens are built: the sections marked "as built" and the program's own F1 help say how they work now. The other drawings are the first design.
> Drawn on character grids at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, shortcut letters and all sample values are placeholders until the shared theme is defined.

Source of truth for behaviour is `PLAN.md` ("Dashboard (landing screen)", "Telemetry", "Media playback"). This file shows layout, focus order and keys only.

## What the dashboard is

The first screen after launch. It shows status and is the way into every other module. There are two versions, both ratatui.

- **Server (or standalone) dashboard:** full status from the local telemetry file plus light local checks.
- **Client dashboard:** thin status only. It does **not** show full encoder progress or zmag drive health. Those stay on the server and can be opened over SSH.

Keyboard first (arrows + Enter, or a single-letter shortcut). Mouse optional. `Esc` or `q` returns to the dashboard from any module. On the dashboard itself, `q` quits.

## The server's dashboard as it is built (Phase 9, PLAN.md D70)

On a new server:

```text
 MAGVAULT   Dashboard                                                                                 admin   ● running
╭─ Modules ──────────────────╮╭─ Status ───────────────────────────────────────────────────────────────────────────────╮
│                            ││                                                                                        │
│  ▶ m  Project manager      ││  Server       ● running                                                                │
│    g  Logging              ││                                                                                        │
│    l  Library              ││  Projects     0 open · 0 from the field · 0 closed                                     │
│    e  Export bins          ││  Encoder      0 jobs queued · running 2026-12-02_A001 37%                              │
│    v  Logs                 ││                                                                                        │
│    t  Encoder              ││                                                                                        │
│    s  Settings             ││                                                                                        │
│    k  Access               ││                                                                                        │
│    z  Zmag manager         ││                                                                                        │
│    p  Profile editor       ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            │╰────────────────────────────────────────────────────────────────────────────────────────╯
│                            │╭─ Still to do ──────────────────────────────────────────────────────────────────────────╮
│                            ││  1  Let the computers in that will send mags              k                            │
│                            ││  2  Make the first two zmags, for the cold copies         z                            │
│                            ││  This block goes away when it is done.                                                 │
│                            │╰────────────────────────────────────────────────────────────────────────────────────────╯
│                            │╭─ Storage ──────────────────────────────────────────────────────────────────────────────╮
│                            ││  Database     ● copied 27 Dec 2026 23:04                                               │
╰────────────────────────────╯╰────────────────────────────────────────────────────────────────────────────────────────╯
 Enter Project manager   ↑↓ move   f snapshots   F1 all keys   q quit
```

On a working one, with a problem:

```text
 MAGVAULT   Dashboard                                                                                 admin   ● running
╭─ Modules ──────────────────╮╭─ Status ───────────────────────────────────────────────────────────────────────────────╮
│                            ││                                                                                        │
│  ▶ m  Project manager      ││  Server       ● running                                                                │
│    g  Logging              ││                                                                                        │
│    l  Library              ││  Projects     0 open · 0 from the field · 0 closed                                     │
│    e  Export bins          ││  Encoder      0 jobs queued · running 2026-12-02_A001 37%                              │
│    v  Logs                 ││  Health       ! 1 problem                                                              │
│    t  Encoder              ││               ! a drive of zmag-02 failed or is missing; nothing is lost yet           │
│    s  Settings             ││                 put a new drive in its place: z, then p                                │
│    k  Access               ││                                                                                        │
│    z  Zmag manager         ││                                                                                        │
│    p  Profile editor       ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            ││                                                                                        │
│                            │╰────────────────────────────────────────────────────────────────────────────────────────╯
│                            │╭─ Storage ──────────────────────────────────────────────────────────────────────────────╮
│                            ││  Database     ! copied 27 Dec 2026 19:14; a snapshot is due every hour                 │
│                            ││  Mags         1204 · 310 here · 894 cold                                               │
│                            ││  Zmags        zmag-01 docked · 1 not docked                                            │
│                            ││               3 mags do not have two cold copies yet                                   │
│                            ││  z, then p: the drives, one by one                                                     │
╰────────────────────────────╯╰────────────────────────────────────────────────────────────────────────────────────────╯
 Enter Project manager   ↑↓ move   f snapshots   F1 all keys   q quit
```

The older drawings below show panes that were not built.

## Server dashboard, 150x42

```text
 MAGVAULT  ·  Dashboard  ·  server                                                                               telemetry updated 12s ago  ·  odofad
╔═ 1 Modules ════════════════╗┌─ 2 Encoder queue ────────────────────────────────────────┐┌─ 3 Zmag health ──────────────────────────────────────────┐
║                            ║│                                                          ││                                                          │
║ ▶ [i] Ingest               ║│ Depth 3   Active 1                                       ││ zmag-01  primary   ONLINE                                │
║                            ║│                                                          ││   sda ●   sdb ●   sdc ●   sdd ●                          │
║   [g] Logging              ║│ ▶ 320p  20250520_a3f9c2                                  ││                                                          │
║                            ║│   ACME_Campaign_2025 · clip 3 of 6                       ││ zmag-02  backup    DEGRADED                              │
║   [l] Library              ║│   ██████████████████████████████░░░░░░░░░░░░░░░░░░ 62%   ││   sde ●   sdf ●   sdg ✖   sdh ●                          │
║                            ║│                                                          ││   [!] sdg FAULTED · replace drive                        │
║   [e] Export bins          ║│ next                                                     ││                                                          │
║                            ║│ · 320p  20250519_c41d77  ACME_Campaign_2025              ││ 2 mounted · only recognised zmags shown                  │
║   [z] Zmag manager         ║│ · 320p  20250517_0cd8e1  Bamba_Cutaways                  ││                                                          │
║                            ║│                                                          ││                                                          │
║   [p] Profile editor *     ║│                                                          ││                                                          │
║                            ║│                                                          ││                                                          │
║   [v] Logs                 ║└──────────────────────────────────────────────────────────┘└──────────────────────────────────────────────────────────┘
║                            ║┌─ Status ─────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║   [s] Settings             ║│ Open projects                         Online mags                           Pending requests                         │
║                            ║│ 4                                     37                                    2                                        │
║                            ║│                                                                                                                      │
║                            ║└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
║                            ║┌─ 4 Recent events ────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│ 19:21  proxy started       320p · 20250520_a3f9c2                                                                    │
║                            ║│ 19:20  ingest committed    20250520_a3f9c2 · ACME_Campaign_2025                                                      │
║                            ║│ 19:18  proxy done          320p · 20250518_7be410                                                                    │
║                            ║│ 19:02  zmag-02 degraded    sdg FAULTED                                                                               │
║                            ║│ 18:40  request pending     cold pull · 20250412_55d0aa → Bamba-Cutaways                                              │
║                            ║│ 18:12  export created      Bamba-Cutaways · 6 clips                                                                  │
║                            ║│ 17:55  zmag-01 mounted     4/4 drives ONLINE                                                                         │
║                            ║│ 17:31  project opened      Bamba_Cutaways                                                                            │
║                            ║│ 16:48  ingest committed    20250518_7be410 · ACME_Campaign_2025                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║ * admin only               ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║ ↑↓ move   Enter open       ║│                                                                                                                      │
║ Esc / q: back here         ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open  ·  letter = module  ·  Tab pane  ·  r refresh  ·  q quit  ·  Esc/q in a module returns here
```

## Server dashboard, 120x36 (minimum)

```text
 MAGVAULT  ·  Dashboard  ·  server                                                 telemetry updated 12s ago  ·  odofad
╔═ 1 Modules ════════════╗┌─ 2 Encoder queue ───────────────────────────┐┌─ 3 Zmag health ─────────────────────────────┐
║                        ║│                                             ││                                             │
║ ▶ [i] Ingest           ║│ Depth 3   Active 1                          ││ zmag-01  primary   ONLINE                   │
║                        ║│                                             ││   sda ●   sdb ●   sdc ●   sdd ●             │
║   [g] Logging          ║│ ▶ 320p  20250520_a3f9c2                     ││                                             │
║                        ║│   ACME_Campaign_2025 · clip 3 of 6          ││ zmag-02  backup    DEGRADED                 │
║   [l] Library          ║│   ██████████████████████░░░░░░░░░░░░░ 62%   ││   sde ●   sdf ●   sdg ✖   sdh ●             │
║                        ║│                                             ││   [!] sdg FAULTED · replace drive           │
║   [e] Export bins      ║│ next                                        ││                                             │
║                        ║│ · 320p  20250519_c41d77  ACME_Campaign_2025 ││ 2 mounted · only recognised zmags shown     │
║   [z] Zmag manager     ║│ · 320p  20250517_0cd8e1  Bamba_Cutaways     ││                                             │
║                        ║│                                             ││                                             │
║   [p] Profile editor * ║└─────────────────────────────────────────────┘└─────────────────────────────────────────────┘
║                        ║┌─ Status ───────────────────────────────────────────────────────────────────────────────────┐
║   [v] Logs             ║│ Open projects                 Online mags                   Pending requests               │
║                        ║│ 4                             37                            2                              │
║   [s] Settings         ║│                                                                                            │
║                        ║└────────────────────────────────────────────────────────────────────────────────────────────┘
║                        ║┌─ 4 Recent events ──────────────────────────────────────────────────────────────────────────┐
║                        ║│ 19:21  proxy started       320p · 20250520_a3f9c2                                          │
║                        ║│ 19:20  ingest committed    20250520_a3f9c2 · ACME_Campaign_2025                            │
║                        ║│ 19:18  proxy done          320p · 20250518_7be410                                          │
║                        ║│ 19:02  zmag-02 degraded    sdg FAULTED                                                     │
║                        ║│ 18:40  request pending     cold pull · 20250412_55d0aa → Bamba-Cutaways                    │
║                        ║│ 18:12  export created      Bamba-Cutaways · 6 clips                                        │
║                        ║│ 17:55  zmag-01 mounted     4/4 drives ONLINE                                               │
║                        ║│ 17:31  project opened      Bamba_Cutaways                                                  │
║                        ║│ 16:48  ingest committed    20250518_7be410 · ACME_Campaign_2025                            │
║                        ║│                                                                                            │
║ * admin only           ║│                                                                                            │
║                        ║│                                                                                            │
║ ↑↓ move   Enter open   ║│                                                                                            │
║ Esc / q: back here     ║│                                                                                            │
╚════════════════════════╝└────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open  ·  letter = module  ·  Tab pane  ·  r refresh  ·  q quit  ·  Esc/q in a module returns here
```

## Client dashboard, as built (D64, issue 36)

A field cart back at base, 120x36:

```text
 MAGVAULT  ·  Dashboard                                                                                  ● server ready 
╔ Modules ═══════════════╗┌ Next ──────────────────────────────────────────────────────────────────────────────────────┐
║                        ║│ A card is in the reader: Sony A7S III, 106.8 MB, not dumped yet.   i ingests it.           │
║▶ [i] Ingest            ║│ Then: FIELD-A can be emptied: 1 mag safe on the server.   c                                │
║                        ║└────────────────────────────────────────────────────────────────────────────────────────────┘
║  [j] Job card          ║┌ Ready for the field ───────────────────────────────────────────────────────────────────────┐
║                        ║│ ✓  The server answers                                                                      │
║  [g] Logging           ║│ !  Projects, places and people are fresh  never fetched                                    │
║                        ║│                                           connect to the server                            │
║  [h] Server dashboard  ║│ ✓  Nothing waits from the last shoot                                                       │
║                        ║│ !  Room for cards on this computer        20.0 GB free                                     │
║  [s] Settings          ║│                                           less than a day of cards: make room on this      │
║                        ║│                                           computer                                         │
║ ↑↓ move   Enter open   ║│ !  The clock is right                     26/12/2026 23:07                                 │
║ r read again           ║│                                           not compared: the server did not tell its time   │
║ d details   F1 help    ║│ !  Field drives FIELD-A                   still hold 1 mag, all safe on the server         │
║ q quit                 ║│                                           c empties both drives for the next shoot         │
║                        ║│ Ready when every line has its tick.                                                        │
║                        ║└────────────────────────────────────────────────────────────────────────────────────────────┘
║                        ║┌ Lately ────────────────────────────────────────────────────────────────────────────────────┐
║                        ║│ nothing logged yet                                                                         │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
║                        ║│                                                                                            │
╚════════════════════════╝└────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · i ingest · g logging · c empty the field drives · l log · r read again · d details · F1 help · q quit  
```

A logger's workstation has no "Ready for the field": it shows where the computer has field drives or a card, or dumped a card before.

## Server panes

| # | Pane | Suggested widget | Notes |
|---|------|------------------|-------|
| 1 | Modules | `List` + `ListState` | Ingest, Logging, Library, Export bins, Zmag manager, Profile editor (admin only, marked `*`), Logs, Settings. Letter shortcuts are proposals. |
| 2 | Encoder queue | `Paragraph` + `Gauge` | Queue depth, active job with progress, next jobs. From the telemetry file. |
| 3 | Zmag health | `Paragraph` | Overall pool state for every mounted zmag and every drive. Any non-ONLINE drive is called out in a warning line. Only recognised zmags are listed. |
| - | Status | `Paragraph` | Simple counts: open projects, online mags, pending requests. |
| 4 | Recent events | `List` | Newest first. Colour marks the kind (ok, warning, neutral). |

## Client panes

| Pane | Notes |
|------|-------|
| Modules | Ingest, Job card, Logging, Server dashboard, Settings. |
| Next | The first thing that waits on this computer, and the one after it: a card in the reader, mags for the server, field drives that can be emptied (`c`), mags to be logged (`g`). |
| Ready for the field | One line for each check of `docs/sop/field-shoot.md` §1, with its tick or what to do. A day of cards is the most this computer dumped of one shoot day, and never less than one card of 128 GB; the number of days is shown only once it dumped a card. The clock may differ from the server's by a minute. |
| Lately | The newest entries of the daily log. `l` opens what happened in this session. |

## Keys

| Key | Action |
|-----|--------|
| `Tab` / `Shift+Tab` | Next / previous pane |
| `Up` / `Down` | Move within a list |
| `Enter` | Open the selected module |
| Module letter | Open that module directly (`i` Ingest, `g` Logging, `l` Library, `e` Export bins, `z` Zmag manager, `p` Profile editor, `v` Logs, `s` Settings; on the client `i` Ingest, `j` Job card, `g` Logging, `s` Settings, and `a` Archive server for an administrator: the server's own screens, until they are closed there) |
| `r` | Refresh now |
| `c` | On the client, when it is offered: empty the field drives |
| `l` | On the client: what happened in this session |
| `Esc` / `q` | In a module: back to the dashboard. On the dashboard: `q` quits. |

## Behaviour notes

- **Server dashboard reads the local telemetry file** (`telemetry_live`, with the periodic disk copy for reboot survival). It needs no root. The header shows how fresh the data is.
- **Client dashboard does not pull the full telemetry file.** It asks the server over SSH whether it takes mags and what time it has.
- **Profile editor is admin only.** Ordinary operators do not see it in the menu.
- **Degraded pools are loud.** A zmag with any non-ONLINE drive shows its state in the warning colour and names the drive.
- **Offline client.** When the server is unreachable the header and the first check say so; ingest and logging stay usable.
- **Layout flex:** the Modules pane keeps a fixed width (30 at 150x42, 26 at 120x36). The remaining width is split between the two top panes. The Recent events pane takes the leftover height.
- Below 120x36, show a "resize terminal" message instead of a broken layout.
- All sample values (counts, times, mag ids, project names, drive names, percentages) are placeholders.
