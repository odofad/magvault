# Dashboard mockup (ratatui)

> **Mockup only.** Design reference for the dashboard (landing screen). There is no code yet.
> Drawn on character grids at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, shortcut letters and all sample values are placeholders until the shared theme is defined.

Source of truth for behaviour is `PLAN.md` ("Dashboard (landing screen)", "Telemetry", "Media playback"). This file shows layout, focus order and keys only.

## What the dashboard is

The first screen after launch. It shows status and is the way into every other module. There are two versions, both ratatui.

- **Server (or standalone) dashboard:** full status from the local telemetry file plus light local checks.
- **Client dashboard:** thin status only. It does **not** show full encoder progress or zmag drive health. Those stay on the server and can be opened over SSH.

Keyboard first (arrows + Enter, or a single-letter shortcut). Mouse optional. `Esc` or `q` returns to the dashboard from any module. On the dashboard itself, `q` quits.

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
║   [p] Profile Editor *     ║│                                                          ││                                                          │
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
║   [p] Profile Editor * ║└─────────────────────────────────────────────┘└─────────────────────────────────────────────┘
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
| 1 | Modules | `List` + `ListState` | Ingest, Logging, Library, Export bins, Zmag manager, Profile Editor (admin only, marked `*`), Logs, Settings. Letter shortcuts are proposals. |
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
| Module letter | Open that module directly (`i` Ingest, `g` Logging, `l` Library, `e` Export bins, `z` Zmag manager, `p` Profile Editor, `v` Logs, `s` Settings; on the client `i` Ingest, `j` Job card, `g` Logging, `h` the server dashboard, `s` Settings) |
| `r` | Refresh now |
| `c` | On the client, when it is offered: empty the field drives |
| `l` | On the client: what happened in this session |
| `Esc` / `q` | In a module: back to the dashboard. On the dashboard: `q` quits. |

## Behaviour notes

- **Server dashboard reads the local telemetry file** (`telemetry_live`, with the periodic disk copy for reboot survival). It needs no root. The header shows how fresh the data is.
- **Client dashboard does not pull the full telemetry file.** It asks the server over SSH whether it takes mags and what time it has.
- **Profile Editor is admin only.** Ordinary operators do not see it in the menu.
- **Degraded pools are loud.** A zmag with any non-ONLINE drive shows its state in the warning colour and names the drive.
- **Offline client.** When the server is unreachable the header and the first check say so; ingest and logging stay usable.
- **Layout flex:** the Modules pane keeps a fixed width (30 at 150x42, 26 at 120x36). The remaining width is split between the two top panes. The Recent events pane takes the leftover height.
- Below 120x36, show a "resize terminal" message instead of a broken layout.
- All sample values (counts, times, mag ids, project names, drive names, percentages) are placeholders.
