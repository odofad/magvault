# Zmag manager mockup (ratatui)

> **Mockup.** Design reference for the Zmag manager. The server screens exist (first pass, `src/tui/server/zmag/`); where they differ is in "Implementation notes" at the end.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, key letters and all sample values are placeholders until the shared theme is defined.

Behaviour source of truth is `PLAN.md` ("Zmag manager"). The module runs on the server. Anything that touches `zpool` / `zfs` asks for your password. Remote zmag stations appear as additional zmags but their pool health is not managed from here.

## Main two-pane view, 150x42

```text
 MAGVAULT  ·  Zmag manager  ·  two-pane                                                               zmag-01 ● zmag-02 ● zmag-03 (remote) ● · odofad
╔═ 1 Server mags ════════════════════════════════════════════╗┌─ 2 Zmag contents ────────────────────────────────────────────────────────────────────┐
║                                                            ║│                                                                                      │
║ project ACME_Campaign_2025 ▾                               ║│  zmag-01    [zmag-02]    zmag-03                                                     │
║                                                            ║│                                                                                      │
║ mag                 size      copies  01  02  03           ║│ zmag-02  backup · local · ONLINE                                                     │
║   20250520_a3f9c2   84 GB      0      ·   ·   ·            ║│ 3.2 TB used of 14.5 TB · 48 mags · one drive may fail                                │
║   20250519_c41d77   212 GB     1      ●   ·   ·            ║│                                                                                      │
║ ▶ 20250518_7be410   96 GB      2      ●   ●   ·            ║│ mag                 size                                                             │
║   20250517_0cd8e1   140 GB     2      ●   ●   ·            ║│   20250518_7be410   96 GB                                                            │
║   20250412_55d0aa   61 GB      2      ●   ·   ●            ║│   20250517_0cd8e1   140 GB                                                           │
║   20250410_11ab90   118 GB     1      ·   ●   ·            ║│   20250408_9e0042   77 GB                                                            │
║   20250408_9e0042   77 GB      2      ●   ●   ·            ║│   20250301_aa31f0   203 GB                                                           │
║                                                            ║│   20250227_71c2de   58 GB                                                            │
║ copies = placements across zmags. 0 or 1 shown in amber.   ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║ c copy to selected zmag (whole mag)                        ║│ ← → switch zmag                                                                      │
║ s snapshots   p pool health   n new zmag                   ║│ zmag-03 is a remote station (SSH)                                                    │
╚════════════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────┘
┌─ 3 Operations ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Auto-backup   ON  zmag-02 inserted: copying everything that needs a second copy                                                                    │
│ ▶ 20250519_c41d77 → zmag-02   rsync · whole mag directory · hash check after copy                                                                  │
│ ██████████████████████████████████████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  41%  87 GB / 212 GB            │
│ queued  20250410_11ab90 · 20250412_55d0aa → zmag-02                                                                                                │
│                                                                                                                                                    │
│ Cold pull requests  1 pending: 20250412_55d0aa → Bamba_Cutaways (zmag-03 remote, dock needed)                                                      │
│                                                                                                                                                    │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · ←→ zmag · c copy · f project · n new zmag · s snapshots · p health · Esc dashboard
```

## Main two-pane view, 120x36 (minimum)

```text
 MAGVAULT  ·  Zmag manager  ·  two-pane                                 zmag-01 ● zmag-02 ● zmag-03 (remote) ● · odofad
╔═ 1 Server mags ════════════════════════════════╗┌─ 2 Zmag contents ──────────────────────────────────────────────────┐
║                                                ║│                                                                    │
║ project ACME_Campaign_2025 ▾                   ║│  zmag-01  [zmag-02]  zmag-03                                       │
║                                                ║│                                                                    │
║ mag                 size      copies  01  02   ║│ zmag-02  backup · local · ONLINE                                   │
║   20250520_a3f9c2   84 GB      0      ·   ·    ║│ 3.2 TB used of 14.5 TB · 48 mags · one drive may fail              │
║   20250519_c41d77   212 GB     1      ●   ·    ║│                                                                    │
║ ▶ 20250518_7be410   96 GB      2      ●   ●    ║│ mag                 size                                           │
║   20250517_0cd8e1   140 GB     2      ●   ●    ║│   20250518_7be410   96 GB                                          │
║   20250412_55d0aa   61 GB      2      ●   ·    ║│   20250517_0cd8e1   140 GB                                         │
║   20250410_11ab90   118 GB     1      ·   ●    ║│   20250408_9e0042   77 GB                                          │
║   20250408_9e0042   77 GB      2      ●   ●    ║│   20250301_aa31f0   203 GB                                         │
║                                                ║│   20250227_71c2de   58 GB                                          │
║ copies = placements across zmags. 0 or 1 shown i│ amber.                                                             │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║                                                ║│                                                                    │
║ c copy to selected zmag (whole mag)            ║│ ← → switch zmag                                                    │
║ s snapshots   p pool health   n new zmag       ║│ zmag-03 is a remote station (SSH)                                  │
╚════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────┘
┌─ 3 Operations ───────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Auto-backup   ON  zmag-02 inserted: copying everything that needs a second copy                                      │
│ ▶ 20250519_c41d77 → zmag-02   rsync · whole mag directory · hash check after copy                                    │
│ ███████████████████████████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  41%  87 GB / 212 GB          │
│ queued  20250410_11ab90 · 20250412_55d0aa → zmag-02                                                                  │
│                                                                                                                      │
│ Cold pull requests  1 pending: 20250412_55d0aa → Bamba_Cutaways (zmag-03 remote, dock needed)                        │
│                                                                                                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · ←→ · c copy · n new · s snaps · p health · Esc dash
```

## Snapshots (`s`), 150x42

```text
 MAGVAULT  ·  Zmag manager  ·  snapshots                                                                                      scope: zmag-02 · odofad
┌─ 1 Scope ──────────────────┐╔═ 2 Snapshots · zmag-02 ══════════════════════════════════════════════════════════════════════════════════════════════╗
│                            │║                                                                                                                      ║
│ zmag-01                    │║ snapshot                          created           used      hold                                                   ║
│ ▶ zmag-02                  │║ zmag-02@auto-20251122-0200        2025-11-22 02:00  1.2 GB    no                                                     ║
│ zmag-03  remote            │║ zmag-02@auto-20251115-0200        2025-11-15 02:00  3.8 GB    no                                                     ║
│                            │║ zmag-02@pre-scrub-20251101        2025-11-01 18:14  0.4 GB    yes                                                    ║
│ selected mag               │║ zmag-02@auto-20251025-0200        2025-10-25 02:00  5.1 GB    no                                                     ║
│ 20250518_7be410            │║ zmag-02@first-copy-complete       2025-09-30 11:42  12 GB     yes                                                    ║
│                            │║                                                                                                                      ║
│ m mag snapshots            │║                                                                                                                      ║
│ z zmag snapshots           │║ h  hold / release      d  destroy (asks)                                                                             ║
│                            │║                                                                                                                      ║
│                            │║ ┌─ Confirm destroy ──────────────────────────────────────────────────────┐                                           ║
│                            │║ │                                                                        │                                           ║
│                            │║ │ Destroy zmag-02@auto-20251115-0200 ?                                   │                                           ║
│                            │║ │ Frees about 3.8 GB. This cannot be undone.                             │                                           ║
│                            │║ │ Needs sudo password.   y confirm   n cancel                            │                                           ║
│                            │║ └────────────────────────────────────────────────────────────────────────┘                                           ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║                                                                                                                      ║
│                            │║ Held snapshots cannot be destroyed until released.                                                                   ║
│                            │║                                                                                                                      ║
└────────────────────────────┘╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 ↑↓ move · h hold/release · x destroy · m mag · z zmag · Tab pane · Esc back to zmag manager
```

## Snapshots (`s`), 120x36 (minimum)

```text
 MAGVAULT  ·  Zmag manager  ·  snapshots                                                        scope: zmag-02 · odofad
┌─ 1 Scope ──────────────┐╔═ 2 Snapshots · zmag-02 ════════════════════════════════════════════════════════════════════╗
│                        │║                                                                                            ║
│ zmag-01                │║ snapshot                          created           used      hold                         ║
│ ▶ zmag-02              │║ zmag-02@auto-20251122-0200        2025-11-22 02:00  1.2 GB    no                           ║
│ zmag-03  remote        │║ zmag-02@auto-20251115-0200        2025-11-15 02:00  3.8 GB    no                           ║
│                        │║ zmag-02@pre-scrub-20251101        2025-11-01 18:14  0.4 GB    yes                          ║
│ selected mag           │║ zmag-02@auto-20251025-0200        2025-10-25 02:00  5.1 GB    no                           ║
│ 20250518_7be410        │║ zmag-02@first-copy-complete       2025-09-30 11:42  12 GB     yes                          ║
│                        │║                                                                                            ║
│ m mag snapshots        │║                                                                                            ║
│ z zmag snapshots       │║ h  hold / release      d  destroy (asks)                                                   ║
│                        │║                                                                                            ║
│                        │║ ┌─ Confirm destroy ──────────────────────────────────────────────────────┐                 ║
│                        │║ │                                                                        │                 ║
│                        │║ │ Destroy zmag-02@auto-20251115-0200 ?                                   │                 ║
│                        │║ │ Frees about 3.8 GB. This cannot be undone.                             │                 ║
│                        │║ │ Needs sudo password.   y confirm   n cancel                            │                 ║
│                        │║ └────────────────────────────────────────────────────────────────────────┘                 ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║                                                                                            ║
│                        │║ Held snapshots cannot be destroyed until released.                                         ║
│                        │║                                                                                            ║
└────────────────────────┘╚════════════════════════════════════════════════════════════════════════════════════════════╝
 ↑↓ move · h hold/release · x destroy · m mag · z zmag · Tab pane · Esc back to zmag manager
```

## Pool / drive health (`p`), 150x42

```text
 MAGVAULT  ·  Zmag manager  ·  pool health                                                                                  local pools only · odofad
┌─ 1 Pools ──────────────────┐╔═ 2 zmag-02 status ═══════════════════════════════════════════════════════════════════════════════════════════════════╗
│                            │║                                                                                                                      ║
│ zmag-01          ONLINE    │║ state   DEGRADED    raidz1 · 4 drives · 14.5 TB · 3.2 TB used                                                        ║
│ ▶ zmag-02       DEGRADED   │║ errors  none known                                                                                                   ║
│ zmag-03  remote            │║ scrub   last finished 2025-11-01 · 0 errors                                                                          ║
│   not managed here         │║                                                                                                                      ║
│                            │║ drive       state       read/write/cksum                                                                             ║
│                            │║ sde         ONLINE      0 0 0                                                                                        ║
│ zmag-02 is DEGRADED        │║ sdf         ONLINE      0 0 0                                                                                        ║
│ sdg FAULTED                │║ sdg         FAULTED     12 4 0                                                                                       ║
│                            │║ sdh         ONLINE      0 0 0                                                                                        ║
│                            │║                                                                                                                      ║
│                            │║ [!] replace sdg, then resilver runs automatically                                                                    ║
│                            │║                                                                                                                      ║
│                            │╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
│                            │
│                            │┌─ 3 SMART · selected drive sdg ───────────────────────────────────────────────────────────────────────────────────────┐
│                            ││                                                                                                                      │
│                            ││ model                 ST4000VN006                                                                                    │
│                            ││ health                FAILING (pre-fail)                                                                             │
│                            ││ temperature           41 C                                                                                           │
│                            ││ power-on hours        31 402                                                                                         │
│                            ││ reallocated sectors   288                                                                                            │
│                            ││ pending sectors       16                                                                                             │
│                            ││ last self-test        read failure, 2025-11-20                                                                       │
│                            ││                                                                                                                      │
│                            ││ b  scrub   r  replace drive   t  SMART self-test   m  refresh SMART                                                  │
│                            ││ zpool actions need your password. Local pools only.                                                              │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
│                            ││                                                                                                                      │
└────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ move · b scrub · r replace drive · t self-test · m refresh · Tab pane · Esc back to zmag manager
```

## Pool / drive health (`p`), 120x36 (minimum)

```text
 MAGVAULT  ·  Zmag manager  ·  pool health                                                    local pools only · odofad
┌─ 1 Pools ──────────────┐╔═ 2 zmag-02 status ═════════════════════════════════════════════════════════════════════════╗
│                        │║                                                                                            ║
│ zmag-01      ONLINE    │║ state   DEGRADED    raidz1 · 4 drives · 14.5 TB · 3.2 TB used                              ║
│ ▶ zmag-02   DEGRADED   │║ errors  none known                                                                         ║
│ zmag-03  remote        │║ scrub   last finished 2025-11-01 · 0 errors                                                ║
│   not managed here     │║                                                                                            ║
│                        │║ drive       state       read/write/cksum                                                   ║
│                        │║ sde         ONLINE      0 0 0                                                              ║
│ zmag-02 is DEGRADED    │║ sdf         ONLINE      0 0 0                                                              ║
│ sdg FAULTED            │║ sdg         FAULTED     12 4 0                                                             ║
│                        │║ sdh         ONLINE      0 0 0                                                              ║
│                        │║                                                                                            ║
│                        │║ [!] replace sdg, then resilver runs automatically                                          ║
│                        │║                                                                                            ║
│                        │╚════════════════════════════════════════════════════════════════════════════════════════════╝
│                        │
│                        │┌─ 3 SMART · selected drive sdg ─────────────────────────────────────────────────────────────┐
│                        ││                                                                                            │
│                        ││ model                 ST4000VN006                                                          │
│                        ││ health                FAILING (pre-fail)                                                   │
│                        ││ temperature           41 C                                                                 │
│                        ││ power-on hours        31 402                                                               │
│                        ││ reallocated sectors   288                                                                  │
│                        ││ pending sectors       16                                                                   │
│                        ││ last self-test        read failure, 2025-11-20                                             │
│                        ││                                                                                            │
│                        ││ b  scrub   r  replace drive   t  SMART self-test   m  refresh SMART                        │
│                        ││ zpool actions need your password. Local pools only.                                    │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││                                                                                            │
└────────────────────────┘└────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ move · b scrub · r replace drive · t self-test · m refresh · Tab pane · Esc back to zmag manager
```

## New zmag (`n`), 150x42

```text
 MAGVAULT  ·  Zmag manager  ·  new zmag                                                                                          server only · odofad
╔═ 1 Raw drives (mark 2 to 12) ═══════════════════════════════════════════════╗┌─ 2 Confirm ─────────────────────────────────────────────────────────┐
║                                                                             ║│                                                                     │
║ drive      model            size     state                                  ║│ name          zmag-04  (auto-generated, next free)                  │
║ [x] sdi     ST4000VN006      4.0 TB   raw, unused                           ║│ layout        ▶ One drive may fail · room for 11.6 TB               │
║ [x] sdj     ST4000VN006      4.0 TB   raw, unused                           ║│                 Two drives may fail · room for 7.8 TB               │
║ [x] sdk     ST4000VN006      4.0 TB   raw, unused                           ║│ fixed properties                                                    │
║ [x] sdl     ST4000VN006      4.0 TB   raw, unused                           ║│   recordsize=1M                                                     │
║ [ ] sdm     WD40EFAX         4.0 TB   raw, unused                           ║│   compression=lz4                                                   │
║ [ ] sdn     USB flash        64 GB    raw, unused                           ║│   atime=off                                                         │
║                                                                             ║│   primarycache=metadata                                             │
║ 4 marked (2 to 12)                                                          ║│   magvault:type=zmag                                                │
║                                                                             ║│ [!] Drives ZA1 (sdi), ZA2 (sdj), ZA3 (sdk) and ZA4                  │
║ Space mark / unmark                                                         ║│ (sdl) will be erased.                                               │
║ Only drives with no pool and no partitions are listed.                      ║│ This cannot be undone.                                              │
║                                                                             ║│ Needs your password (zpool create).                             │
║ Pools already on the system (not listed, never touched):                    ║│                                                                     │
║   tank      not a zmag, ignored                                             ║│  Enter  CREATE ZMAG      Esc  cancel                                │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│ 3  Create the pool and mount it.                                    │
║                                                                             ║│     New zmag then appears in the contents pane.                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
╚═════════════════════════════════════════════════════════════════════════════╝└─────────────────────────────────────────────────────────────────────┘
 ↑↓ move · Space mark · Tab pane · Enter create (asks sudo password) · Esc back to zmag manager
```

## New zmag (`n`), 120x36 (minimum)

```text
 MAGVAULT  ·  Zmag manager  ·  new zmag                                                            server only · odofad
╔═ 1 Raw drives (mark 2 to 12) ══════════════════════════════╗┌─ 2 Confirm ────────────────────────────────────────────┐
║                                                            ║│                                                        │
║ drive      model            size     state                 ║│ name          zmag-04  (auto-generated, next free)     │
║ [x] sdi     ST4000VN006      4.0 TB   raw, unused          ║│ layout        ▶ One drive may fail · room for 11.6 TB  │
║ [x] sdj     ST4000VN006      4.0 TB   raw, unused          ║│                 Two drives may fail · room for 7.8 TB  │
║ [x] sdk     ST4000VN006      4.0 TB   raw, unused          ║│ fixed properties                                       │
║ [x] sdl     ST4000VN006      4.0 TB   raw, unused          ║│   recordsize=1M                                        │
║ [ ] sdm     WD40EFAX         4.0 TB   raw, unused          ║│   compression=lz4                                      │
║ [ ] sdn     USB flash        64 GB    raw, unused          ║│   atime=off                                            │
║                                                            ║│   primarycache=metadata                                │
║ 4 marked (2 to 12)                                         ║│   magvault:type=zmag                                   │
║                                                            ║│ [!] Drives ZA1 (sdi), ZA2 (sdj), ZA3 (sdk) and ZA4     │
║ Space mark / unmark                                        ║│ (sdl) will be erased.                                  │
║ Only drives with no pool and no partitions are listed.     ║│ This cannot be undone.                                 │
║                                                            ║│ Needs your password (zpool create).                │
║ Pools already on the system (not listed, never touched):   ║│                                                        │
║   tank      not a zmag, ignored                            ║│  Enter  CREATE ZMAG      Esc  cancel                   │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│ 3  Create the pool and mount it.                       │
║                                                            ║│     New zmag then appears in the contents pane.        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
║                                                            ║│                                                        │
╚════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────┘
 ↑↓ move · Space mark · Tab pane · Enter create (asks sudo password) · Esc back to zmag manager
```

## Main view panes

| # | Pane | Notes |
|---|------|-------|
| 1 | Server mags | Online server mags, filterable by project. A copies column shows how many zmags hold each mag (0 or 1 in amber, 2+ in green) with a dot per zmag, so the backup view is visible at a glance. |
| 2 | Zmag contents | Tabs for each mounted zmag (local and remote). Shows id, role (primary / backup), where it lives, state, usage, and the mags it holds. A remote zmag is a read-only status view here. |
| 3 | Operations | Auto-backup state and the active copy with rsync progress, queued copies, and pending cold-pull requests (with a note when a dock is needed). |

- Copy is whole-mag only (`c` copies the selected mag to the selected zmag). Copies use `rsync` on the whole mag directory, with progress shown in the operations strip. The ASC MHL / hash check runs after rsync finishes (see "Copy method" in `PLAN.md`).
- Auto-backup: inserting the first zmag copies everything that needs a first copy; inserting the second copies everything that needs a second copy.
- Only recognised zmags (property `magvault:type=zmag`) are ever imported or mounted. Other pools are ignored.

## Create flow (`n`)

Per `PLAN.md` (D33): list the available raw drives, mark 2 to 12, with 4 to 6 say whether one or two drives may fail (`l`; one is chosen already, and a quiet line under it says "With a second zmag as backup, one is enough."; nothing is asked for another count: a mirror of 2, raidz1 of 3, raidz2 from 7), confirm the auto-generated name (`zmag-NN`) and the fixed properties (`recordsize=1M`, `compression=lz4`, `atime=off`, `primarycache=metadata`, `magvault:type=zmag`), enter your password, create and mount the pool. The new zmag then appears in the zmag contents pane. Only drives with no pool and no partitions are listed, and pools that are not zmags are never touched.

## Secondary screens

Opened by key from the main view. `Esc` returns to the main two-pane view (not the dashboard).

- **Snapshots (`s`)**: scope list (each zmag, or the selected mag) and a snapshot table with name, created, used and hold. Actions: hold / release, destroy with confirmation (shows the space it frees). Held snapshots cannot be destroyed until released.
- **Pool / drive health (`p`)**: pool state, error counts, last scrub, drive table (state and read/write/checksum errors) and a SMART panel for the selected drive. Actions: scrub, replace drive, SMART self-test, refresh SMART. Local pools only. A remote zmag station shows "not managed here".

## Keys (proposals)

| Key | Action |
|-----|--------|
| `Tab` / `Shift+Tab` | Next / previous pane |
| `Up` / `Down` | Move within a list |
| `Left` / `Right` | Switch zmag |
| `c` | Copy selected mag to selected zmag |
| `f` | Cycle project filter |
| `n` | New zmag from four raw drives |
| `s` | Snapshots screen |
| `p` | Pool / drive health screen |
| `Esc` | Main view: return to the dashboard. Secondary screens: back to the main view. |

**New zmag screen:** `Space` mark / unmark a drive, `Enter` create (asks for your password), `Esc` back to the zmag manager.
**Snapshots screen:** `h` hold / release, `d` destroy (asks), `m` mag snapshots, `z` zmag snapshots, `y` / `n` answer the confirmation.
**Pool health screen:** `b` scrub, `r` replace drive, `t` SMART self-test, `m` refresh SMART.

## Not covered yet

- Remote zmag station management and the Key module (Phase 5).
- All sample values (mags, sizes, drive names, SMART numbers, dates) are placeholders.

## Implementation notes (first pass)

- **Header and footer** are the server TUI's own (`MAGVAULT · server · Zmag manager · two-pane · <user> · admin … server running`); the zmags are the tab strip in pane 2, not the header.
- **Copies column**: complete placements; a column per zmag as room allows (three at 150x42, two at 120x36): `●` copy, `…` copying, `✗` failed, `·` none. 0 or 1 copies in amber, 2+ in green. At 120 the note reads "copies = zmags holding it; 0 or 1 in amber."
- **Tabs**: every local zmag pool, then every zmag the database knows that is not here: a remote station's (`remote station <name> · status only`) or a local one not plugged in (`not plugged in · last seen <date>`). `c` refuses both. Remote stations themselves are Phase 6; today a zmag is remote only by its database row.
- **Operations strip**: five lines: that every mounted zmag fills by itself, the copy running (or "No copy running." and the last finished copy, with its error when it failed), its bar with percent and bytes, the queue per zmag ("waits until it is mounted" for one that is not), and the oldest cold pull that waits: the mag, who asked, the zmag to dock ("and N more"; `u` lists them all). serve does the copies: `c` is a request (`zmag-copy`).
- **Copy**: rsync of `<mags>/<folder>/` into `<zmag>/mags/<folder>/`, then every file is checked against the SHA-256 stored at ingest; only then is the placement complete. Auto-backup (always on, PLAN.md D63) skips a mag whose copy to that zmag failed (retry with `c`) and one larger than the space left.
- **Snapshots**: `m` lists, for the mag selected in the main view, the snapshots taken since its copy on each zmag holding it (mags are folders on a zmag, not datasets). Magvault does not take snapshots in this pass; the screen lists, holds (tag `magvault`), releases and destroys the ones there are. Hold and release ask for your password too (root only, like destroy). `r` reads again.
- **Sizes**: a zmag's size is what it can hold (its top dataset's used + available, as `zfs list`), and its use is `used`; the raw `zpool list` size (parity counted) shows only when those cannot be read. Drives are named `sdX` on screen (`zpool status -L`); the pool itself is created on their `/dev/disk/by-id` paths.
- **Pool health**: the SMART panel needs root (smartctl), so `m` asks for your password like the other actions. `r` opens a list of raw drives to replace the selected drive with, each with its serial; with two or more nothing is preselected (Enter first says to choose). The helper refuses a new drive SMART calls failing; the screen then has serve remember its serial, and from then on that drive is red, "SMART failing", in `n` and `r`, cannot be marked, and the cursor skips it. The "not listed" lines wrap so their reason shows whole. Copies queued in the same second run in the order queued. A disk whose only children are empty partitions is named under the list (`n` too) as not listed, with why. Remote or unplugged zmags: "not managed here" and no actions. A multipath drive is named `dm-N` (as `zpool status -L` names it) with "multipath (sdm sdo)" beside it; a path that is down (its SCSI device not running) or gone turns it amber, "multipath (sdm offline, sdo) · 1 of 2 paths up", with a `[!]` line, and serve logs a WARN (INFO when back); its SMART is read through its first path, as smartctl cannot read the map. A SAS drive's panel shows its vendor and product as the model, the current drive temperature, the accumulated power-on hours, its grown defects in the reallocated row and "none on SAS" for pending sectors (SAS has no such count).
- **New zmag**: the role (primary / backup, PLAN.md: chosen at creation) is a row of the Confirm pane, `←→` (or Space there). The pool is created with `ashift=12`, the fixed properties and `magvault:role=<role>`, mounted at `/mnt/zmags/<name>` and handed to the calling user with `mags/`; serve then lists it and writes its manifest (`magvault-zmag.txt`). The name is the next free `zmag-NN` over the pools here and the database's zmags.
- **Sudo**: every root action asks for the password in a popup (dots; Enter runs, Esc / Ctrl-C cancels, nothing is run), unless Magvault runs as root. A refusal shows the helper's own messages in a notice; each action is logged under `zmag` with the account.
- **Eject and import**: `x` ejects the selected zmag (`zpool export`, password; refused while a copy, pull or check uses it); `i` imports every `zmag-NN` pool on the attached drives (password), each by its id on by-id paths, and exports again one without `magvault:type=zmag`. The status line says per pool what happened.
- **Evict and the recycle bin**: `e` evicts the selected mag once it has copies on two different zmags (no re-check). It leaves the mag list and shows as `warm & cold` in the contents pane and in `b`, the recycle bin: size, the zmags holding it, Space / `a` to mark, `u` back online, `d` clear after a typed `yes` (only the server's working copy is deleted). serve moves the folder aside at once (`.clearing-<folder>`), then your password lets the helper delete its files, which belong to the client account; if the password is not given then, the bin says what waits and `x` there deletes it.
- **Copies that count**: only complete ones. A copy becomes suspect (✗ with its reason) when its folder is missing from its mounted zmag, when the pool is created again under a known name, or when its zmag is forgotten, or when a cold pull or a check finds it damaged. `v` checks the selected copy again, `V` every copy on the zmag (again: stops those still to come); the contents pane says `check waits` and the operations strip how many are to go. Forgetting is `x` on a zmag not plugged in, its name typed; the tab then says "forgotten · its copies do not count".
- **Cold pull**: `u` lists the mags asked back: who asked (an export, or a program with the right, D36), what each waits for, since when, a program's reason; `x` cancels one after a question. serve's worker completes a cold-pull request when the mag is online or still on disk, copies it back when a zmag holding it is mounted, and otherwise marks it `dock_needed` naming that zmag (the operations strip and the Dashboard show it). A copy that fails its check leaves the mag cold and the request failed.
- **Not built yet**: remote stations, the media copy into an export bin (Library, Phase 3), the client view, a CLI (gap G13 in `docs/tui-cli-parity.md`).
