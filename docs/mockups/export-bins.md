# Export bins mockup (ratatui)

> **The screen as built** (PLAN.md D35, D38; Phase 8a step 5, 22 December 2026). The
> drawings are the screen's own test render, on its fixture (`tui::server::bins::fixtures`):
> three folders under `bins/`, one without a card. Read-only.

Panes: 1 Exports (name, project, card date, status), 2 Export card (the card's fields, then
its mags, whole, each with its status, and the export's status and counts), 3 On disk (the
export folder as it is: `exportcard.txt`, its backup, and the mag folders with their files).

## Export bins, 150x42

```text
 MAGVAULT  ·  server  ·  Export bins  ·  magvault-producer · producer                                                                  server running 
╔ 1 Exports (bins/) ═══════════════════════════════════════════════╗┌ 2 Export card · Bamba-Cutaways ────────────────────────────────────────────────┐
║                                                                  ║│                                                                                │
║   name              project             date       status        ║│ name          Bamba-Cutaways                                                   │
║ ▶ Bamba-Cutaways    Bamba_Cutaways      2026-11-22 cold          ║│ project_name  Bamba_Cutaways                                                   │
║   ACME-Teaser-v2    ACME_Campaign_2025  2026-11-18 done          ║│ created       2026-11-22T14:30:00 by odofad                                    │
║   Loose             —                              no card       ║│ updated       2026-11-22T16:15:00                                              │
║                                                                  ║│ notes         rough cut cutaways                                               │
║ status: warm · cold · copying · done · failed                    ║│                                                                                │
║ dim: being built, hidden from the share                          ║│ Mags (whole, as ingested)                                                      │
║                                                                  ║│   mag                                                                status    │
║                                                                  ║│   2025_11_18_Bamba_Cutaways_FX6_Mag01                                done      │
║                                                                  ║│   2025_11_20_Bamba_Cutaways_FX6_Mag02                                cold      │
║                                                                  ║│   2025_11_21_Bamba_Cutaways_FX6_Mag03                                copying   │
║                                                                  ║│ Export status: cold                                                            │
║                                                                  ║│ mags: 1 done · 1 copying · 1 cold                                              │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║└────────────────────────────────────────────────────────────────────────────────┘
║                                                                  ║┌ 3 On disk ─────────────────────────────────────────────────────────────────────┐
║                                                                  ║│ bins/Bamba-Cutaways/                                                           │
║                                                                  ║│   exportcard.txt                                                               │
║                                                                  ║│   exportcard.txt.backup                                                        │
║                                                                  ║│   20261118_abc123/                                                             │
║                                                                  ║│     A001_C001.mov                                                              │
║                                                                  ║│   20261120_f4e219/  (no files yet)                                             │
║                                                                  ║│   20261121_9c0d11/  (copying)                                                  │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║ Read-only. No editing and no delete here.                        ║│                                                                                │
║ Exports are found by walking bins/ and                           ║│                                                                                │
║ reading each exportcard.txt.                                     ║│                                                                                │
║                                                                  ║│ e / l  open in Library for editing                                             │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter open · e / l its project in the Library · r refresh · F1 · Esc dashboard                                                  
                                                                                                                                                      
```

## Export bins, 120x36 (minimum)

```text
 MAGVAULT  ·  server  ·  Export bins  ·  magvault-producer · producer                                    server running 
╔ 1 Exports (bins/) ═════════════════════════════════╗┌ 2 Export card · Bamba-Cutaways ────────────────────────────────┐
║                                                    ║│                                                                │
║   name             project      date       status  ║│ name          Bamba-Cutaways                                   │
║ ▶ Bamba-Cutaways   Bamba_Cutaw… 2026-11-22 cold    ║│ project_name  Bamba_Cutaways                                   │
║   ACME-Teaser-v2   ACME_Campai… 2026-11-18 done    ║│ created       2026-11-22T14:30:00 by odofad                    │
║   Loose            —                       no card ║│ updated       2026-11-22T16:15:00                              │
║                                                    ║│ notes         rough cut cutaways                               │
║ status: warm · cold · copying · done · failed      ║│                                                                │
║ dim: being built, hidden from the share            ║│ Mags (whole, as ingested)                                      │
║                                                    ║│   mag                                                status    │
║                                                    ║│   2025_11_18_Bamba_Cutaways_FX6_Mag01                done      │
║                                                    ║│   2025_11_20_Bamba_Cutaways_FX6_Mag02                cold      │
║                                                    ║│   2025_11_21_Bamba_Cutaways_FX6_Mag03                copying   │
║                                                    ║│ Export status: cold                                            │
║                                                    ║│ mags: 1 done · 1 copying · 1 cold                              │
║                                                    ║│                                                                │
║                                                    ║│                                                                │
║                                                    ║│                                                                │
║                                                    ║│                                                                │
║                                                    ║│                                                                │
║                                                    ║│                                                                │
║                                                    ║└────────────────────────────────────────────────────────────────┘
║                                                    ║┌ 3 On disk ─────────────────────────────────────────────────────┐
║                                                    ║│ bins/Bamba-Cutaways/                                           │
║                                                    ║│   exportcard.txt                                               │
║                                                    ║│   exportcard.txt.backup                                        │
║                                                    ║│   20261118_abc123/                                             │
║                                                    ║│     A001_C001.mov                                              │
║ Read-only. No editing and no delete here.          ║│   20261120_f4e219/  (no files yet)                             │
║ Exports are found by walking bins/ and             ║│   20261121_9c0d11/  (copying)                                  │
║ reading each exportcard.txt.                       ║│                                                                │
║                                                    ║│ e / l  open in Library for editing                             │
╚════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter open · e / l its project in the Library · r refresh · F1 · Esc dashboard                    
                                                                                                                        
```

## Rules

- **A mag's status:** `done` once copied and every file checked against its stored SHA-256;
  `copying` while it is; `failed` when its copy failed; otherwise `cold` when it is not online
  (cold, or being pulled back) and `warm` when it is.
- **What people did in the bins (D38):** a copied mag is `changed` when it is missing or a file
  has another size or date (`v` checks the hashes too); an export whose folder is gone is
  `removed`, dim, and stays listed.
- **An export's status:** `removed`, then `failed` if any mag failed, `changed` if any is
  changed, then `cold` if any is cold, `done` when
  every mag is copied, `copying` while some are, `warm` otherwise (an empty card too).
- **Being built:** an export is hidden from the share (`bins/.exporting-<name>/`) until every
  mag on it is in. The list shows it dim; its card's title says `(hidden: being built)`.
- **Keys:** Tab pane · ↑↓ export · Enter open its card · `e` / `l` its project in the Library
  (where mags are exported) · `r` read again · `d` details · F1 · Esc dashboard.
- `magvault bins`, `bins show <export>` print the same; `magvault bins grant` sets the bins
  folder's ACL for the group `magvault-bins` (docs/sop/samba-exports.md).

Not built (D38): the removed and changed states, when people delete an export or a mag from
the share.
