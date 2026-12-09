# Export bins browser mockup (ratatui)

> **Mockup.** Design reference for the Export bins browser. The server screen exists (first pass); where it differs is in "Implementation notes" at the end.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, key letters and all sample values (export names, projects, dates, clips) are placeholders until the shared theme is defined.

Behaviour source of truth is `PLAN.md` ("Export bins", "exportcard.txt", "Export bins browser"). This is a **read-only** viewer for existing exports under the `bins/` path. There is no editing and no delete in this screen. Exports are found by walking `bins/` and reading each `exportcard.txt`; the folders are the record.

Panes: 1 Exports (name, project, date, status), 2 Export card (card fields, then clips grouped by source mag folder with optional in/out and a per-clip status), 3 On disk (the export folder as it exists: `exportcard.txt`, `exportcard.txt.backup`, and the original-named mag subfolders with copied clips).

Status values are the four in PLAN.md: **warm, cold, copying, done**. The sample export `Bamba-Cutaways` has a mix: two clips done or copying from a warm mag, one warm clip and two cold clips in the second mag, so a cold pull is still needed for it.

## Keys

| key | action |
|---|---|
| Tab / Shift+Tab | cycle panes |
| Up / Down | move in the list |
| Enter | open the selected export (focus the card and file panes) |
| `e` or `l` | jump to the Library module with this export open for editing |
| Esc | back to dashboard |

`e` / `l` come from PLAN.md (`l` matches the dashboard letter for Library; `e` matches the dashboard letter for Export bins itself, so here it means "edit"). The other keys follow the shared convention.

## Export bins, 150x42

```text
 MAGVAULT  ·  Export bins                                                                                                          read-only · server
╔═ 1 Exports (bins/) ══════════════════════════════════════════════╗┌─ 2 Export card · Bamba-Cutaways ───────────────────────────────────────────────┐
║                                                                  ║│                                                                                │
║   name              project             date       status        ║│ name          Bamba-Cutaways                                                   │
║ ▶ Bamba-Cutaways    Bamba_Cutaways      2026-11-22 cold          ║│ project_name  Bamba_Cutaways                                                   │
║   Karoo-Selects     Karoo_Doc_2024      2026-11-20 copying       ║│ created       2026-11-22T14:30:00 by odofad                                    │
║   ACME-Teaser-v2    ACME_Campaign_2025  2026-11-18 done          ║│ updated       2026-11-22T16:15:00                                              │
║   ACME-Alt-Takes    ACME_Campaign_2025  2026-11-10 warm          ║│ notes         rough cut cutaways                                               │
║   Studio-Promo-Cut  Studio_Promo        2026-11-02 done          ║│                                                                                │
║                                                                  ║│ Clips                                                                          │
║ status: warm · cold · copying · done                             ║│   original_filename in        out       status                                 │
║                                                                  ║│ 20261118_abc123                                                                │
║                                                                  ║│   A001_C001.mov     ·         ·         done                                   │
║                                                                  ║│   A001_C002.mov     00:01:12  00:01:45  done                                   │
║                                                                  ║│   A001_C003.mov     ·         ·         copying                                │
║                                                                  ║│ 20261120_f4e219                                                                │
║                                                                  ║│   B002_C004.mov     ·         ·         warm                                   │
║                                                                  ║│   B002_C005.mov     00:00:20  00:00:48  cold                                   │
║                                                                  ║│   B002_C006.mov     ·         ·         cold                                   │
║                                                                  ║│ Export status: cold                                                            │
║                                                                  ║│ clips: 2 done · 1 copying · 1 warm · 2 cold                                    │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║└────────────────────────────────────────────────────────────────────────────────┘
║                                                                  ║┌─ 3 On disk ────────────────────────────────────────────────────────────────────┐
║                                                                  ║│ bins/Bamba-Cutaways/                                                           │
║                                                                  ║│   exportcard.txt                                                               │
║                                                                  ║│   exportcard.txt.backup                                                        │
║                                                                  ║│   20261118_abc123/                                                             │
║                                                                  ║│     A001_C001.mov                                                              │
║                                                                  ║│     A001_C002.mov                                                              │
║                                                                  ║│     A001_C003.mov (copying)                                                    │
║                                                                  ║│   20261120_f4e219/  (no files yet)                                             │
║ Read-only. No editing and no delete here.                        ║│                                                                                │
║ Exports are found by walking bins/ and                           ║│                                                                                │
║ reading each exportcard.txt.                                     ║│                                                                                │
║                                                                  ║│ e / l  open in Library for editing                                             │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter open · e / l edit in Library · Esc dashboard
```

## Export bins, 120x36 (minimum)

```text
 MAGVAULT  ·  Export bins                                                                            read-only · server
╔═ 1 Exports (bins/) ════════════════════════════════╗┌─ 2 Export card · Bamba-Cutaways ───────────────────────────────┐
║                                                    ║│                                                                │
║   name             project      date       status  ║│ name          Bamba-Cutaways                                   │
║ ▶ Bamba-Cutaways   Bamba_Cutaw… 2026-11-22 cold    ║│ project_name  Bamba_Cutaways                                   │
║   Karoo-Selects    Karoo_Doc_2… 2026-11-20 copying ║│ created       2026-11-22T14:30:00 by odofad                    │
║   ACME-Teaser-v2   ACME_Campai… 2026-11-18 done    ║│ updated       2026-11-22T16:15:00                              │
║   ACME-Alt-Takes   ACME_Campai… 2026-11-10 warm    ║│ notes         rough cut cutaways                               │
║   Studio-Promo-Cut Studio_Promo 2026-11-02 done    ║│                                                                │
║                                                    ║│ Clips                                                          │
║ status: warm · cold · copying · done               ║│   original_filename in        out       status                 │
║                                                    ║│ 20261118_abc123                                                │
║                                                    ║│   A001_C001.mov     ·         ·         done                   │
║                                                    ║│   A001_C002.mov     00:01:12  00:01:45  done                   │
║                                                    ║│   A001_C003.mov     ·         ·         copying                │
║                                                    ║│ 20261120_f4e219                                                │
║                                                    ║│   B002_C004.mov     ·         ·         warm                   │
║                                                    ║│   B002_C005.mov     00:00:20  00:00:48  cold                   │
║                                                    ║│   B002_C006.mov     ·         ·         cold                   │
║                                                    ║│ Export status: cold                                            │
║                                                    ║│ clips: 2 done · 1 copying · 1 warm · 2 cold                    │
║                                                    ║│                                                                │
║                                                    ║└────────────────────────────────────────────────────────────────┘
║                                                    ║┌─ 3 On disk ────────────────────────────────────────────────────┐
║                                                    ║│ bins/Bamba-Cutaways/                                           │
║                                                    ║│   exportcard.txt                                               │
║                                                    ║│   exportcard.txt.backup                                        │
║                                                    ║│   20261118_abc123/                                             │
║                                                    ║│     A001_C001.mov                                              │
║                                                    ║│     A001_C002.mov                                              │
║ Read-only. No editing and no delete here.          ║│     A001_C003.mov (copying)                                    │
║ Exports are found by walking bins/ and             ║│   20261120_f4e219/  (no files yet)                             │
║ reading each exportcard.txt.                       ║│                                                                │
║                                                    ║│ e / l  open in Library for editing                             │
╚════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter open · e / l edit in Library · Esc dashboard
```

## Open points for the plan

- **Export-level status rule.** PLAN.md lists the four statuses "per clip or per export" but does not say how an export's status is derived from its clips. The mockup shows `cold` when any clip is cold; the rule needs deciding.
- **Date column.** The list shows the `created` date from the card. PLAN.md says "date" without naming which card field.
- **Status of finished-looking exports.** PLAN.md does not say whether `done` means copied and hash/MHL-verified; the mockup treats it as all clips copied.
- **Sidecars.** The On disk pane lists only the clip files; sidecar names are not specified in PLAN.md.

## Implementation notes (server, first pass)

The open points above are settled by PLAN.md "Status rules"; the screen does this:

- **Clip status.** `done` once copied, `copying` while it is; otherwise `cold` when the clip's mag is not online (cold, being pulled back, or not on the server) and `warm` when it is. "Copied" is the database's `copy_status: done`, set by the copy step once a file is copied and checked (a later pass). A failed copy counts as not copied.
- **Export status.** `cold` if any clip is cold; `done` when every clip is copied; `copying` while some clips are copied or being copied; `warm` otherwise (an empty card too). Until the copy step exists, an export is `warm` or `cold`.
- **Date** is the card's `created` date.
- **On disk** lists every file under the export folder (clips and sidecars, as they are named), each source mag's folder with the files under it, and the card's mags with no folder yet as `(no files yet)`. A file being copied is marked `(copying)`.
- A folder under `bins/` without a readable `exportcard.txt` is listed as `no card`; its card pane says what is wrong. `e` / `l` on it, or on a folder the database does not know, says why instead of opening the Library.
- The header is the server TUI's own (title, account, serve state), not `read-only · server`; F1 has the screen's help. The keys line adds `r refresh · F1`: `r` reads `bins/` again, says `refreshed · N export(s)` in the status line and writes an INFO line (module `bins`) to the server log when the account may write it (the producer's may not; the status line then says it was not logged).
- `e` / `l` open the Library on the export's project with its export list in focus. Esc there returns to the dashboard.
