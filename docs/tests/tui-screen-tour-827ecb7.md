# Magvault TUI screen tour: build 827ecb7

**Build:** `magvault 0.1.0 (827ecb7)`, commit `827ecb75deff891a972e34b3ce722d258eb42727` (head of `main` on 22 December 2026). Both hosts ran this build: serval as the server (`magvault ui` as `magvault`, and as `magvault-producer` where noted), claude_vm as the client.

Each screen below has its name, how it opens, and a text capture at 150x42 taken from the running TUI (`tmux capture-pane -p`), with a link to the same screen at 120x36. The captures are from the screen tour of the Phase 5 and 7 close run on 21 December 2026 (UTC; `docs/tests/phase5-close-serval-827ecb7-20261221.md` on branch `claude/phase5-close-serval-827ecb7-20261221`), which has every state of `docs/screen-tour.md` that could be reached (popups, refusals, both sizes). The data on screen is serval's test data (project ServalTest and its mags). The list of states per screen is `docs/screen-tour.md`; this doc shows each screen once.

## Contents

Server TUI (on serval):

1. [Dashboard](#s1)
2. [Help popup](#s2)
3. [About Magvault popup](#s3)
4. [Project manager](#s4)
5. [Project manager · new real project form](#s5)
6. [Project manager · merge temp project popup](#s6)
7. [Locations and people popup](#s7)
8. [Encoder](#s8)
9. [Encoder · new job popup](#s9)
10. [Logging](#s10)
11. [Library](#s11)
12. [Export bins](#s12)
13. [Settings](#s13)
14. [Logs](#s14)
15. [Key module](#s15)
16. [Zmag manager](#s16)
17. [Zmag manager · snapshots](#s17)
18. [Zmag manager · pool health](#s18)
19. [Zmag manager · new zmag](#s19)
20. [Zmag manager · recycle bin](#s20)
21. [Profile Editor · camera profiles](#s21)
22. [Profile Editor · encoder profiles](#s22)
23. [sudo password popup](#s23)
24. [Admin-only notice (as a producer)](#s24)

Client TUI (on claude_vm):

25. [Client dashboard](#s25)
26. [Ingest](#s26)
27. [Ingest · project picker](#s27)
28. [Prepare USB drive popup](#s28)
29. [Job card](#s29)
30. [Client Library](#s30)
31. [Client Settings](#s31)
32. [Logging (stub)](#s32)
33. [Server dashboard (stub)](#s33)
34. [About Magvault popup (client)](#s34)

## Server TUI

<a id="s1"></a>

### 1. Dashboard

Opens with: `magvault ui` as the admin (serve's account). 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-dash-idle-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Dashboard  ·  magvault · admin                                                                                server running
╔ Modules ═══════════════════╗┌ Status ──────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║  ▶ m  Project manager      ║│  Server       running                                                                                                │
║    g  Logging              ║│                                                                                                                      │
║    l  Library              ║│  Projects     1 open real · 2 temp (T) · 0 closed                                                                    │
║    e  Export bins          ║│  Waiting      2 mag(s) in temp projects, for a producer to                                                           │
║    v  Logs                 ║│               merge or approve them (m Project manager)                                                              │
║    t  Encoder              ║│  Encoder      0 job(s) queued                                                                                        │
║    s  Settings             ║│  Health       ok                                                                                                     │
║    k  Key module           ║│                                                                                                                      │
║    z  Zmag manager         ║│                                                                                                                      │
║    p  Profile Editor       ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║  ↑↓ move · Enter open      ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · a module's letter opens it · r refresh · d details · F1 help · q quit
```

<a id="s2"></a>

### 2. Help popup

Opens with: F1 on any screen (here the Dashboard). 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-dash-help-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Dashboard  ·  magvault · admin                                                                                server running
╔ Modules ═══════════════════╗┌ Status ──────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║    m  Project manager      ║│  Server       running                                                                                                │
║    g  Logging              ║│                                                                                                                      │
║  ▶ l  Library              ║│  Projects     1 open real · 2 temp (T) · 0 closed                                                                    │
║    e  Export bins          ║│  Waiting      2 mag(s) in temp projects, for a producer to                                                           │
║    v  Logs                 ║│               merge or approve them (m Project manager)                                                              │
║    t  Encoder              ║│  Encoder      0 job(s) queued                                                                                        │
║    s  Settings             ║│  Health       ok                                                                                                     │
║    k  Key module           ║│    ╔ Help · Dashboard ════════════════════════════════════════════════════════════╗                                  │
║    z  Zmag manager         ║│    ║                                                                              ║                                  │
║    p  Profile Editor       ║│    ║  The Dashboard shows serve's state, the projects, the mags waiting in        ║                                  │
║                            ║│    ║  temp projects and the encoder queue. Each module opens from here:           ║                                  │
║  ↑↓ move · Enter open      ║│    ║                                                                              ║                                  │
║                            ║│    ║  m   Project manager                                                         ║                                  │
║                            ║│    ║  g   Logging                                                                 ║                                  │
║                            ║│    ║  l   Library                                                                 ║                                  │
║                            ║│    ║  e   Export bins                                                             ║                                  │
║                            ║│    ║  v   Logs                                                                    ║                                  │
║                            ║│    ║  t   Encoder                                                                 ║                                  │
║                            ║│    ║  s   Settings                                                                ║                                  │
║                            ║│    ║  k   Key module                                                              ║                                  │
║                            ║│    ║  z   Zmag manager                                                            ║                                  │
║                            ║│    ║  p   Profile Editor                                                          ║                                  │
║                            ║│    ║                                                                              ║                                  │
║                            ║│    ║  ↑↓ and Enter open the selected module, as its letter does.                  ║                                  │
║                            ║│    ║  r refresh · d details · q quit                                              ║                                  │
║                            ║│    ║                                                                              ║                                  │
║                            ║│    ║  F2 About Magvault: version, licence, third-party software                   ║                                  │
║                            ║│    ║  any key closes                                                              ║                                  │
║                            ║│    ╚══════════════════════════════════════════════════════════════════════════════╝                                  │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · a module's letter opens it · r refresh · d details · F1 help · q quit
```

<a id="s3"></a>

### 3. About Magvault popup

Opens with: F2 from any help. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-about-popup-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Dashboard  ·  magvault · admin                                           server not running: stopped at 2026-12-21T20:57:38Z
╔ Modules ═══════════════════╗┌ Status ──────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║    m  Project manager      ║│  Server       not running: stopped at 2026-12-21T20:57:38Z                                                           │
║    g  Logging              ║│                                                                                                                      │
║  ▶ l  Library          ╔ About Magvault ══════════════════════════════════════════════════════════════════════════════════╗                        │
║    e  Export bins      ║                                                                                                  ║                        │
║    v  Logs             ║        /|   ,^.                                                                                  ║                        │
║    t  Encoder          ║       / |_.'   `-._______________                                                                ║                        │
║    s  Settings         ║      <     o                     `-.                                                             ║                        │
║    k  Key module       ║       `-._   ._____________.--.     \~                                                           ║                        │
║    z  Zmag manager     ║           | |               |  |  | |                                                            ║                        │
║    p  Profile Editor   ║           |_|               |__|  |_|                                                            ║                        │
║                        ║                                                                                                  ║                        │
║  ↑↓ move · Enter open  ║     M A G V A U L T      archive system for camera media mags                                    ║                        │
║                        ║                                                                                                  ║                        │
║                        ║  Version    0.1.0, built from commit 827ecb7 of 2026-12-21                                       ║                        │
║                        ║  Copyright  © 2026 Painted Dog TV (Pty) Ltd                                                      ║                        │
║                        ║  Licence    Apache License 2.0, the LICENSE file in the source                                   ║                        │
║                        ║  Source     https://github.com/odofad/magvault                                                   ║                        │
║                        ║  Family     MagPlay (player), Vitalstatistix (machine health), MagStudio (rules, backups)        ║                        │
║                        ║                                                                                                  ║                        │
║                        ║  Built from 163 Rust crates (every one by name: magvault about):                                 ║                        │
║                        ║    103  Apache-2.0 OR MIT                                                                        ║                        │
║                        ║     47  MIT                                                                                      ║                        │
║                        ║      2  Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT                                      ║                        │
║                        ║     11  under other open licences                                                                ║                        │
║                        ║                                                                                                  ║                        │
║                        ║  SQLite (public domain) is linked from the system. Runs, not included:                           ║                        │
║                        ║    rsync and rrsync             GPL-3.0           FFmpeg and ffprobe           GPL-2.0+ (Ubuntu) ║                        │
║                        ║    OpenZFS (zpool, zfs)         CDDL-1.0          OpenSSH (ssh, ssh-keygen)    BSD               ║                        │
║                        ║    smartmontools (smartctl)     GPL-2.0           util-linux (lsblk, findmnt)  GPL-2.0           ║                        │
║                        ║    sudo                         ISC               git (at build time only)     GPL-2.0           ║                        │
║                        ║                                                                                                  ║                        │
║                        ║  any key closes                                                                                  ║                        │
║                        ╚══════════════════════════════════════════════════════════════════════════════════════════════════╝                        │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · a module's letter opens it · r refresh · d details · F1 help · q quit
```

<a id="s4"></a>

### 4. Project manager

Opens with: `m` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-projects-list-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Project manager  ·  magvault · admin                                                                          server running
╔ Projects ════════════════════════════════════════════════════════╗┌ Details ───────────────────────────────────────────────────────────────────────┐
║ Unassigned: mags not sorted into a project yet                   ║│                                                                                │
║ ▶ Unassigned  · 0 mag(s)  · requires none                        ║│  Unassigned                                                                    │
║                                                                  ║│  Kind       Unassigned · mags not sorted into a project yet                    │
║ Open real projects                                               ║│  Requires   none                                                               │
║   ServalTest  · 13 mag(s)  · requires 25 fps                     ║│  Mags       0                                                                  │
║                                                                  ║│  Created    2026-12-21T13:58:09Z                                               │
║ Temp projects (T): waiting for a producer                        ║│                                                                                │
║   P-Close (T)  · 1 mag(s)  · requires 25 fps                     ║│  fixed: never renamed, closed, approved or merged                              │
║   P-LetGo (T)  · 1 mag(s)  · requires 25 fps                     ║│                                                                                │
║                                                                  ║│  Project log (latest first)                                                    │
║                                                                  ║│  (nothing logged)                                                              │
║                                                                  ║│                                                                                │
║                                                                  ║│  Mags (0)                                                                      │
║                                                                  ║│  (none)                                                                        │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen · z to a zmag · l lists · r refresh · Esc · F1
```

<a id="s5"></a>

### 5. Project manager · new real project form

Opens with: `n` in the Project manager. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-projects-new-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Project manager  ·  magvault · admin                                                                          server running
╔ Projects ════════════════════════════════════════════════════════╗┌ Details ───────────────────────────────────────────────────────────────────────┐
║ Unassigned: mags not sorted into a project yet                   ║│                                                                                │
║ ▶ Unassigned  · 0 mag(s)  · requires none                        ║│  Unassigned                                                                    │
║                                                                  ║│  Kind       Unassigned · mags not sorted into a project yet                    │
║ Open real projects                                               ║│  Requires   none                                                               │
║   ServalTest  · 13 mag(s)  · requires 25 fps                     ║│  Mags       0                                                                  │
║                                                                  ║│  Created    2026-12-21T13:58:09Z                                               │
║ Temp projects (T): waiting for a producer                        ║│                                                                                │
║   P-Close (T)  · 1 mag(s)  · requires 25 fps                     ║│  fixed: never renamed, closed, approved or merged                              │
║   P-LetGo (T)  · 1 mag(s)  · requires 25 fps                     ║│                                                                                │
║                                                                  ║│  Project log (latest first)                                                    │
║                                                                  ║│  (nothing logged)                                                              │
║                                                                  ║│                                                                                │
║                                                                  ║│  Mags (0)                                                                      │
║                          ╔ New real project ════════════════════════════════════════════════════════════════════════════╗                          │
║                          ║                                                                                              ║                          │
║                          ║  A real project, offered at ingest.                                                          ║                          │
║                          ║                                                                                              ║                          │
║                          ║  ▶ Name        ▏                                                                             ║                          │
║                          ║    Frame rate  ◀ required ▶                                                                  ║                          │
║                          ║    Resolution  ◀ none ▶                                                                      ║                          │
║                          ║    GOP         ◀ none ▶                                                                      ║                          │
║                          ║    Notes                                                                                     ║                          │
║                          ║                                                                                              ║                          │
║                          ║  ↑↓ row · type the name · ←→ change a list · Enter send to serve · Esc cancel                ║                          │
║                          ╚══════════════════════════════════════════════════════════════════════════════════════════════╝                          │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen · z to a zmag · l lists · r refresh · Esc · F1
```

<a id="s6"></a>

### 6. Project manager · merge temp project popup

Opens with: `m` on a temp (T) project. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-projects-merge-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Project manager  ·  magvault · admin                                                                          server running
╔ Projects ════════════════════════════════════════════════════════╗┌ Details ───────────────────────────────────────────────────────────────────────┐
║ Unassigned: mags not sorted into a project yet                   ║│                                                                                │
║   Unassigned  · 0 mag(s)  · requires none                        ║│  P-Close (T)                                                                   │
║                                                                  ║│  Kind       temp (T) · open · waiting to be merged or approved                 │
║ Open real projects                                               ║│  Requires   25 fps                                                             │
║   ServalTest  · 13 mag(s)  · requires 25 fps                     ║│  Mags       1                                                                  │
║                                                                  ║│  Created    2026-12-21T20:53:39Z                                               │
║ Temp projects (T): waiting for a producer                        ║│                                                                                │
║ ▶ P-Close (T)  · 1 mag(s)  · requires 25 fps                     ║│  a approve as a real project (the name can change)                             │
║   P-LetGo (T)  · 1 mag(s)  · requires 25 fps                     ║│  m merge into a real project · e edit · c close (empty only)                   │
║                                                                  ║│                                                                                │
║                                                                  ║│  Project log (latest first)                                                    │
║                                                                  ║│  2026-12-21T20:53  WARN  Camera footage does not meet project requirements. Mag│
║                                                                  ║│  20110501_Maasai-Mara_VG20_video_1d9f8d8d-111b-430c-a0d5-5acdb7967df8: frame   │
║                                                                  ║│  rate mixed: 50 fps, 25i (project requires 25 fps)                             │
║                                                                  ║│  2026-12-21T20:53  INFO  Temp project created with mag                         │
║                             ╔ Merge temp project ════════════════════════════════════════════════════════════════════╗c-a0d5-5acdb7967df8 (by      │
║                             ║                                                                                        ║                             │
║                             ║  Merge P-Close (T) (1 mag(s)) into:                                                    ║                             │
║                             ║                                                                                        ║                             │
║                             ║  ▶ ServalTest  · requires 25 fps                                                       ║ps  2011-05-01  0/2          │
║                             ║                                                                                        ║                             │
║                             ║  ↑↓ pick · Enter next · Esc cancel                                                     ║                             │
║                             ╚════════════════════════════════════════════════════════════════════════════════════════╝                             │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen · z to a zmag · l lists · r refresh · Esc · F1
```

<a id="s7"></a>

### 7. Locations and people popup

Opens with: `l` in the Project manager (also Ctrl+L in Settings); shown here as `magvault-producer`. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-projects-lists-producer-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Project manager  ·  magvault-producer · producer                                                              server running
╔ Projects ════════════════════════════════════════════════════════╗┌ Details ───────────────────────────────────────────────────────────────────────┐
║ Unassigned: mags not sorted into a project yet                   ║│                                                                                │
║   Unassigned  · 0 mag(s)  · requires none                        ║│  ServalTest                                                                    │
║                                                                  ║│  Kind       real · open                                                        │
║ Open real projects                                               ║│  Requires   25 fps                                                             │
║ ▶ ServalTest  · 13 mag(s)  · requires 25 fps                     ║│  Mags       13                                                                 │
║                                                                  ║│  Created    2026-12-21T13:58:56Z                                               │
║ Temp projects (T): waiting for a producer                        ║│  Approved   2026-12-21T13:58:56Z by magvault                                   │
║   P-Close (T)  · 1 mag(s)  · requires 25 fps                     ║│                                                                                │
║   P-LetGo (T)  · 1 mag(s)  · requires 25 fps                     ║│  e edit name / requirements · c close                                          │
║                                                                  ║│                                                                                │
║                                                                  ║│  Project log (latest first)                                                    │
║                                                                  ║│  2026-12-21T19:05  WARN  Camera footage does not meet project requirements. Mag│
║                                ╔ Locations and people ════════════════════════════════════════════════════════════╗2ff-88c4-d2c5edbc7c84: frame    │
║                                ║                                                                                  ║                                │
║                                ║  [Locations]   People                                                            ║t meet project requirements. Mag│
║                                ║                                                                                  ║4cdf-85f4-d7b9715d573c: frame   │
║                                ║  ▶ Lake-Natron               in use   added by magvault-producer                 ║ps)                             │
║                                ║    Maasai-Mara               in use   added by magvault-producer                 ║valTest --all                   │
║                                ║    Ngorongoro-Crater         in use   added by magvault-producer                 ║                                │
║                                ║    Olduvai-Gorge             in use   added by magvault-producer                 ║                                │
║                                ║    Serengeti                 in use   added by magvault-producer                 ║/25i/… 2026-11-27  0/4          │
║                                ║    Test-Retire               retired  added by magvault-producer                 ║5/50 … 2026-11-27  0/3          │
║                                ║  5 in use                                                                        ║s      2026-11-27  0/2          │
║                                ║                                                                                  ║s      2026-11-27  0/1          │
║                                ║  ↑↓ · a add · r retire (asks) · Tab people · Esc close                           ║0 fps  2011-05-01  0/2          │
║                                ╚══════════════════════════════════════════════════════════════════════════════════╝5/50 … 2015-01-01  0/4          │
║                                                                  ║│  ServalTest_FS7_Mag07           FS7       25i/50 fps  2026-11-27  0/3          │
║                                                                  ║│  ServalTest_FX6_Mag08           FX6                   2024-07-17  0/0          │
║                                                                  ║│  ServalTest_FS7_Mag09           FS7       25i/50 fps  2026-11-27  0/3          │
║                                                                  ║│  ServalTest_A7III_Mag10         A7III     50 fps      2026-11-27  0/1          │
║                                                                  ║│  ServalTest_VG20_Mag11          VG20      25i/50 fps  2011-05-01  0/2          │
║                                                                  ║│  ServalTest_VG20_Mag12          VG20      25i/50 fps  2011-05-01  0/2          │
║                                                                  ║│  ServalTest_A7III_Mag13         A7III     50 fps      2026-11-27  0/1          │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
║                                                                  ║│                                                                                │
╚══════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen · l lists · r refresh · Esc · F1
```

<a id="s8"></a>

### 8. Encoder

Opens with: `t` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-encoder-running-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Encoder  ·  magvault · admin                                                                                  server running
╔ Queue · running · depth 1 ═══════════════════════════════════════════════════════════════════════════════╗┌ Selected job ──────────────────────────┐
║ Active                                                                                                   ║│                                        │
║   custom 2026_11_27_ServalTest_A7III_Mag13  hevc-hq                                                      ║│  320p job a5a42463                     │
║     ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   0%  0/1 clip(s)                                           ║│  Mag      ServalTest_VG20_Mag11        │
║                                                                                                          ║│  Folder   20110501_Maasai-Mara_VG20_vi…│
║ Waiting                                                                                                  ║│  Project  ServalTest                   │
║   custom 2026_11_27_ServalTest_A7III_Mag04  default-320p  · prio +0 · 1 clip(s)                          ║│  Profile  default-320p-gpu             │
║                                                                                                          ║│  Clips    2 of 2                       │
║ Finished (latest)                                                                                        ║│  Status   done                         │
║   320p   2011_05_01_P-Close_VG20_Mag01  default-320p-gpu  · done 20:54                                   ║│  Priority +0                           │
║   320p   2011_05_01_P-LetGo_VG20_Mag01  default-320p-gpu  · done 19:12                                   ║│  Output   …d52d-4a3e-b4db-1d2e2044428a/│
║   320p   2026_11_27_ServalTest_A7III_Mag13  default-320p-gpu  · done 19:05                               ║│                                        │
║   320p   2011_05_01_ServalTest_VG20_Mag12  default-320p-gpu  · done 14:22                                ║│  Encoder                               │
║ ▶ 320p   2011_05_01_ServalTest_VG20_Mag11  default-320p-gpu  · done 14:21                                ║│  GPU · default-320p-gpu · /dev/dri/ren…│
║   320p   2026_11_27_ServalTest_A7III_Mag10  default-320p-gpu  · done 14:19                               ║│  320p CPU  default-320p                │
║   320p   2026_11_27_ServalTest_FS7_Mag09  default-320p-gpu  · done 14:11                                 ║│  320p GPU  default-320p-gpu            │
║   320p   2026_11_27_ServalTest_FS7_Mag07  default-320p-gpu  · done 14:07                                 ║│  Rules: aspect kept, exact fps,        │
║                                                                                                          ║│  no audio downmix.                     │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────┘
 ↑↓ job · n new job · p pause/resume · R retry · c cancel · u re-queue · +/- priority · e profiles · r · Esc
 custom job b49385ed for 20261127_Olduvai-Gorge_A7III_video_a25b4c7b-fce1-411f-8ace-5babb81035cc queued: 1 clip(s), profile default-320p, to custom_en
```

<a id="s9"></a>

### 9. Encoder · new job popup

Opens with: `n` in the Encoder (3 steps: mag, files, profile). 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-encoder-new-1-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Encoder  ·  magvault · admin                                                                                  server running
╔ Queue · running · depth 0 ═══════════════════════════════════════════════════════════════════════════════╗┌ Selected job ──────────────────────────┐
║ Finished (latest)                                                                                        ║│                                        │
║ ▶ 320p   2011_05_01_P-Close_VG20_Mag01  default-320p-gpu  · done 20:54                                   ║│  320p job 27b8021d                     │
║   320p   2011_05_01_P-LetGo_VG20_Mag01  default-320p-gpu  · done 19:12                                   ║│  Mag      2011_05_01_P-Close_VG20_Mag01│
║   320p   2026_11_27_ServalTest_A7III_Mag13  default-320p-gpu  · done 19:05                               ║│  Folder   20110501_Maasai-Mara_VG20_vi…│
║   320p   2011_05_01_ServalTest_VG20_Mag12  default-320p-gpu  · done 14:22                                ║│  Project  P-Close                      │
║   320p   2011_05_01_ServalTest_VG20_Mag11  default-320p-gpu  · done 14:21                                ║│  Profile  default-320p-gpu             │
║   320p   2026_11_27_ServalTest_A7III_Mag10  default-320p-gpu  · done 14:19                               ║│  Clips    2 of 2                       │
║   320p   2026_11_27_ServalTest_FS7_Mag09  default-320p-gpu  · done 14:11                                 ║│  Status   done                         │
║   320p   2026_11_27_ServalTest_FS7_Mag07  default-320p-gpu  · done 14:07                                 ║│  Priority +0                           │
║                                                                                                          ║│  Output   …111b-430c-a0d5-5acdb7967df8/│
║                   ╔ New job · 1 of 3 · mag ════════════════════════════════════════════════════════════════════════════════════╗                   │
║                   ║                                                                                                            ║                   │
║                   ║  ▶ 2026_11_27_ServalTest_FX6_Mag03  ServalTest  · 2 clip(s)                                                ║gpu · /dev/dri/ren…│
║                   ║    2026_11_27_ServalTest_FS7_Mag09  ServalTest  · 3 clip(s)                                                ║20p                │
║                   ║    2026_11_27_ServalTest_A7III_Mag13  ServalTest  · 1 clip(s)                                              ║20p-gpu            │
║                   ║    2026_11_27_ServalTest_A7III_Mag04  ServalTest  · 1 clip(s)                                              ║ exact fps,        │
║                   ║    2026_11_27_ServalTest_A7III_Mag10  ServalTest  · 1 clip(s)                                              ║                   │
║                   ║    2026_11_27_ServalTest_AX53_Mag02  ServalTest  · 3 clip(s)                                               ║                   │
║                   ║    2026_11_27_ServalTest_FS7_Mag07  ServalTest  · 3 clip(s)                                                ║                   │
║                   ║    2026_11_27_ServalTest_CX350_Mag01  ServalTest  · 4 clip(s)                                              ║                   │
║                   ║    2015_01_01_ServalTest_FS5_Mag06  ServalTest  · 4 clip(s)                                                ║                   │
║                   ║    2011_05_01_ServalTest_VG20_Mag11  ServalTest  · 2 clip(s)                                               ║                   │
║                   ║    2011_05_01_ServalTest_VG20_Mag05  ServalTest  · 2 clip(s)                                               ║                   │
║                   ║    2011_05_01_ServalTest_VG20_Mag12  ServalTest  · 2 clip(s)                                               ║                   │
║                   ║                                                                                                            ║                   │
║                   ║  ↑↓ pick a mag · Enter next · Esc cancel                                                                   ║                   │
║                   ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════╝                   │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
║                                                                                                          ║│                                        │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────┘
 ↑↓ job · n new job · p pause/resume · R retry · c cancel · u re-queue · +/- priority · e profiles · r · Esc
```

<a id="s10"></a>

### 10. Logging

Opens with: `g` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-logging-mags-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Logging  ·  ServalTest  ·  magvault · admin                                                                   server running
╔ 1 Mags ══════════════════════════╗┌ 3 Player ──────────────────────────────────────────────────┐┌ 4 Log clip ──────────────────────────────────────┐
║  mag                logged       ║│                                               ● proxy ready││                                                  │
║▶ ServalTest_FX6_Mag03       0/2  ║│                                                            ││  Description                                     │
║  ServalTest_FS7_Mag09       0/3  ║│                                                            ││  ┌─────────────────────────────────────────────┐ │
║  ServalTest_A7III_Mag13     0/1  ║│                                                            ││  │ what is happening                           │ │
║  ServalTest_A7III_Mag04     0/1  ║│                                                            ││  └─────────────────────────────────────────────┘ │
║  ServalTest_A7III_Mag10     0/1  ║│                                                            ││  Tags                                            │
║  ServalTest_AX53_Mag02      0/3  ║│                                                            ││  none · Enter to add                             │
║  ServalTest_FS7_Mag07       0/3  ║│                                                            ││  Rating    ☆☆☆☆☆    1-5 sets · 0 clears          │
║  ServalTest_CX350_Mag01     0/4  ║│                                                            ││  Slow motion   [ ]   m                           │
║  ServalTest_FS5_Mag06       0/4  ║│                                                            ││  Technical note                                  │
║  ServalTest_VG20_Mag11      0/2  ║│                                                            ││  ┌─────────────────────────────────────────────┐ │
║  c  mark mag complete            ║│                                                            ││  │ audio, focus, exposure…                     │ │
╚══════════════════════════════════╝│                                                            ││  └─────────────────────────────────────────────┘ │
┌ 2 Clips ─────────────────────────┐│                                                            ││  Shot type                                       │
│▶ ○ XDROOT/Clip/PDTV-FX6_3985.MXF ││                                                            ││  wide  medium  close  aerial                     │
│  ○ XDROOT/Clip/PDTV-FX6_3986.MXF ││                                                            ││  Camera operator                                 │
│                                  ││              Playback comes in a later pass:               ││  none · Enter to add                             │
│                                  ││                   mpv on the 320p proxy.                   ││  Director / Producer                             │
│                                  ││                                                            ││  none · Enter to add                             │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││                                                            ││                                                  │
│                                  ││ XDROOT/Clip/PDTV-FX6_3985.MXF                              ││                                                  │
│                                  ││ 3840x2160 · 50 fps · 0:05                                  ││                                                  │
│  0 of 2 logged                   ││                                                            ││  Ctrl+Z undo · v revert from mag card            │
│  ] next unlogged  [ previous     ││                                                            ││  saved ✓ on field exit                           │
└──────────────────────────────────┘└────────────────────────────────────────────────────────────┘└──────────────────────────────────────────────────┘
 Tab pane · ↑↓ · Enter edit · 1-5 rate · m slow-mo · t tags · ][ unlogged · c done · v revert · Ctrl+Z undo · Esc
```

<a id="s11"></a>

### 11. Library

Opens with: `l` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-library-clips-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Library  ·  magvault · admin                                                                                  server running
┌ 1 Projects ────────────┐┌ 2 Mags ──────────────────────────┐╔ 3 Clips ═══════════════════════════╗┌ 4 Player and export list ──────────────────────┐
│                        ││                                  │║                                    ║│                                                │
│▶ ServalTest            ││▶ 2011_05_01 VG20 Mag05     warm  │║  +MP_ROOT/100PNV01/M2U00001.MPG    ║│         Playback comes in a later pass         │
│  open                  ││  2011_05_01 VG20 Mag11     warm  │║▶ +…VATE/AVCHD/BDMV/STREAM/00000.MTS║│            (mpv on the 320p proxy)             │
│  P-Close (T)           ││  2011_05_01 VG20 Mag12     warm  │║                                    ║│                                                │
│  open                  ││  2015_01_01 FS5 Mag06      warm  │║                                    ║│ ▶  PRIVATE/AVCHD/BDMV/STREAM/00000.MTS         │
│  P-LetGo (T)           ││  2024_07_17 FX6 Mag08      warm  │║                                    ║│                                                │
│  open                  ││  2026_11_27 A7III Mag04    warm  │║                                    ║│ ────────────────────────────────────────────── │
│                        ││  2026_11_27 A7III Mag10    warm  │║                                    ║│ Export list (exportcard.txt)                   │
│                        ││  2026_11_27 A7III Mag13    warm  │║                                    ║│ name  P5-close                                 │
│                        ││  2026_11_27 AX53 Mag02     warm  │║                                    ║│ mag / clip                        in     out   │
│                        ││  2026_11_27 CX350 Mag01    warm  │║                                    ║│ 20110501_Maasai-Mara_VG20_video_0a7e3094… warm │
│                        ││  2026_11_27 FS7 Mag07      warm  │║                                    ║│   M2U00001.MPG                                 │
│                        ││  2026_11_27 FS7 Mag09      warm  │║                                    ║│   00000.MTS                                    │
│                        ││  2026_11_27 FX6 Mag03      warm  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│ card updated on every add                      │
│                        ││                                  │║                                    ║│ previous version kept as .backup               │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│ e starts the export.                           │
│                        ││                                  │║                                    ║│ Cold clips create a cold-pull                  │
│                        ││                                  │║                                    ║│ request for the Zmag manager.                  │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││ warm = online on server          │║                                    ║│                                                │
│                        ││ cold = on a zmag only            │║ + on the export list               ║│                                                │
│ open + closed shown    ││ hot & cold = both                │║ a add to list                      ║│                                                │
└────────────────────────┘└──────────────────────────────────┘╚════════════════════════════════════╝└────────────────────────────────────────────────┘
 Export list   warm 2   cold 0   pulling 0
 Tab pane · ↑↓ move · Enter next pane · a add to list · e export · r refresh · F1 · Esc dashboard
 PRIVATE/AVCHD/BDMV/STREAM/00000.MTS added to P5-close (2 clip(s))
```

<a id="s12"></a>

### 12. Export bins

Opens with: `e` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-bins-export-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Export bins  ·  magvault · admin                                                                              server running
┌ 1 Exports (bins/) ───────────────────────────────────────────────┐╔ 2 Export card · P5-close ══════════════════════════════════════════════════════╗
│                                                                  │║                                                                                ║
│   name              project             date       status        │║ name          P5-close                                                         ║
│ ▶ P5-close          ServalTest          2026-12-21 warm          │║ project_name  ServalTest                                                       ║
│                                                                  │║ created       2026-12-21T21:10:52Z by magvault                                 ║
│ status: warm · cold · copying · done                             │║ updated       2026-12-21T21:12:36Z                                             ║
│                                                                  │║ notes                                                                          ║
│                                                                  │║                                                                                ║
│                                                                  │║ Clips                                                                          ║
│                                                                  │║   original_filename in        out       status                                 ║
│                                                                  │║ 2011_05_01_ServalTest_VG20_Mag05                                               ║
│                                                                  │║   M2U00001.MPG      ·         ·         warm                                   ║
│                                                                  │║   00000.MTS         ·         ·         warm                                   ║
│                                                                  │║ Export status: warm                                                            ║
│                                                                  │║ clips: 2 warm                                                                  ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │║                                                                                ║
│                                                                  │╚════════════════════════════════════════════════════════════════════════════════╝
│                                                                  │┌ 3 On disk ─────────────────────────────────────────────────────────────────────┐
│                                                                  ││ bins/P5-close/                                                                 │
│                                                                  ││   exportcard.txt                                                               │
│                                                                  ││   exportcard.txt.backup                                                        │
│                                                                  ││   20110501_Maasai-Mara_VG20_video_0a7e3094-f9a1-410e-8606-ac279cb3c7c0/  (no f…│
│                                                                  ││                                                                                │
│                                                                  ││                                                                                │
│                                                                  ││                                                                                │
│                                                                  ││                                                                                │
│                                                                  ││                                                                                │
│                                                                  ││                                                                                │
│ Read-only. No editing and no delete here.                        ││                                                                                │
│ Exports are found by walking bins/ and                           ││                                                                                │
│ reading each exportcard.txt.                                     ││                                                                                │
│                                                                  ││ e / l  open in Library for editing                                             │
└──────────────────────────────────────────────────────────────────┘└────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter open · e / l edit in Library · r refresh · F1 · Esc dashboard
```

<a id="s13"></a>

### 13. Settings

Opens with: `s` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-settings-admin-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Settings (admin)  ·  magvault · admin                                                                         server running
╔ 1 path.conf roots ═══════════════════════════════════════════════════════════════════════════════════╗┌ 2 Selected setting ────────────────────────┐
║                                                                                                      ║│                                            │
║ setting           value                                                                              ║│ file      path.conf                        │
║ ▶ mags             /srv/magvault/mags                                      ✓ exists                  ║│ key       mags                             │
║   proxies          /srv/magvault/proxies                                   ✓ exists                  ║│ on disk   /srv/magvault/mags               │
║   bins             /srv/magvault/bins                                      ✓ exists                  ║│                                            │
║   db               /srv/magvault/db                                        ✓ exists                  ║│ Validation                                 │
║   logs             /srv/magvault/logs                                      ✓ exists                  ║│ ✓ exists                                   │
║   cameras          cameras                                                 ✓ exists                  ║│                                            │
║   encoders         encoders                                                ✓ exists                  ║│ Other roots                                │
║   custom_encode    /srv/magvault/custom_encode                             ✓ exists                  ║│   7 ✓ exist or can be created              │
║                                                                                                      ║│                                            │
║ ✓ exists   + can be created   ✖ error                                                                ║│ Writes                                     │
║                                                                                                      ║│   path.conf (through serve)                │
║ magvault.conf (non-path settings)                                                                    ║│   magvault.conf (nothing yet)              │
║   none defined                                                                                       ║│ Moves no data. Restart serve               │
║   Future settings appear here when a module needs them.                                              ║│ after a save.                              │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║ Ctrl+S writes the files · r reload from disk                                                         ║│                                            │
║ Roots are read from path.conf.                                                                       ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│ Enter edit · Esc dashboard (asks if unsave…│
╚══════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────┘
 ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Ctrl+L lists · F1 · Esc dashboard
```

<a id="s14"></a>

### 14. Logs

Opens with: `v` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-logs-following-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Logs  ·  follow: ON  ·  magvault · admin                                                                      server running
┌ 1 Filter ──────────────────────────────────────────────────────────────────────────────────────┐┌ 3 Entry ─────────────────────────────────────────┐
│ module  all  client  encoder  events  ingest  keys  library  lists  logging  profiles  project ││                                                  │
│ level   all  DEBUG  INFO  WARN  ERROR                                                          ││ time     2026-12-21T21:23:18Z                    │
└────────────────────────────────────────────────────────────────────────────────────────────────┘│ level    INFO                                    │
╔ 2 Log (newest first) ══════════════════════════════════════════════════════════════════════════╗│ module   encoder                                 │
║ time      level  module    message                                                             ║│ file     logs/2026-12-21.log                     │
║ ── logs/2026-12-21.log ─────────────────────────────────────────────────────────────────────── ║│                                                  │
║ ▶ 21:23:18  INFO   encoder   job-new by magvault: custom job b49385ed for 20261127_Olduvai-Gor…║│ Message                                          │
║   21:23:08  INFO   encoder   custom job 48d8c887 for 20261127_Serengeti_A7III_video_85b81c36-f…║│   job-new by magvault: custom job b49385ed for   │
║   21:23:07  INFO   encoder   job-new by magvault: custom job 48d8c887 for 20261127_Serengeti_A…║│   20261127_Olduvai-Gorge_A7III_video_a25b4c7b-fc…│
║   21:14:53  INFO   zmag      zmag-auto by magvault: auto-backup off: copies only when asked (c)║│   queued: 1 clip(s), profile default-320p, to    │
║   21:14:52  INFO   zmag      zmag-auto by magvault: auto-backup on: each mounted zmag receives…║│   custom_encode/20261127_Olduvai-Gorge_A7III_vid…│
║   21:14:51  INFO   events    event 32 zmag-copy-done written: 20261221T211449Z-00000032-zmag-c…║│   (not a proxy)                                  │
║   21:14:49  INFO   zmag      20110501_Maasai-Mara_VG20_video_1d9f8d8d-111b-430c-a0d5-5acdb7967…║│                                                  │
║   21:14:46  INFO   zmag      copy of 20110501_Maasai-Mara_VG20_video_1d9f8d8d-111b-430c-a0d5-5…║│ Context (lines that follow)                      │
║   21:14:43  INFO   zmag      zmag-copy by magvault: copy of 20110501_Maasai-Mara_VG20_video_1d…║│   (none)                                         │
║   21:14:10  INFO   settings  settings-save by magvault: path.conf saved (bins: "" → /srv/magva…║│                                                  │
║   21:13:11  INFO   settings  settings-save by magvault: path.conf saved (bins: /srv/magvault/b…║│                                                  │
║   21:12:36  INFO   events    event 31 export-started written: 20261221T211236Z-00000031-export…║│                                                  │
║   21:12:36  INFO   library   export-start by magvault: export P5-close started: 2 warm clip(s)…║│                                                  │
║   21:10:57  INFO   library   export-add by magvault: PRIVATE/AVCHD/BDMV/STREAM/00000.MTS added…║│                                                  │
║   21:10:52  INFO   library   export-add by magvault: MP_ROOT/100PNV01/M2U00001.MPG added to P5…║│                                                  │
║   21:10:52  INFO   library   export-create by magvault: export P5-close created for ServalTest ║│                                                  │
║   21:05:03  INFO   events    event 30 zmag-copy-done written: 20261221T210503Z-00000030-zmag-c…║│                                                  │
║   21:05:03  INFO   zmag      20261127_Serengeti_A7III_video_85b81c36-f162-42ff-88c4-d2c5edbc7c…║│                                                  │
║   21:05:00  INFO   zmag      copy of 20261127_Serengeti_A7III_video_85b81c36-f162-42ff-88c4-d2…║│                                                  │
║   21:04:57  INFO   zmag      zmag-copy by magvault: copy of 20261127_Serengeti_A7III_video_85b…║│                                                  │
║   21:04:31  INFO   keys      key-revoke by magvault: client key p5-close-test-b revoked (SHA25…║│                                                  │
║   21:04:31  INFO   keys      key-add by magvault: client key p5-close-test-b added (SHA256:ODX…║│                                                  │
║   21:04:20  INFO   keys      key-revoke by magvault: client key p5-close-test revoked (SHA256:…║│                                                  │
║   21:03:55  INFO   keys      key-add by magvault: client key p5-close-test added (SHA256:SE+xG…║│                                                  │
║   21:02:47  WARN   client    claude-vm  [2026-12-21T20:58:33Z] server up, committer down (stop…║│                                                  │
║   21:02:47  WARN   client    claude-vm  [2026-12-21T20:58:33Z] server up, committer down (stop…║│                                                  │
║   21:02:47  WARN   client    claude-vm  [2026-12-21T20:55:12Z] cannot reach the server: server…║│ Reads logs/*.log files only,                     │
║   21:02:47  WARN   client    claude-vm  [2026-12-21T20:58:33Z] server up, committer down (stop…║│ never the database.                              │
║   21:02:47  WARN   client    claude-vm  [2026-12-21T20:55:12Z] cannot reach the server: server…║│ Old day files are removed per                    │
║   21:02:47  INFO   events    event files for outside scripts are written to /srv/magvault/even…║│ log_retention_days: 30                           │
║   21:02:47  INFO   system    serve started (client commits)                                    ║│                                                  │
╚════════════════════════════════════════════════════════════════════════════════════════════════╝└──────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter select · f follow · m module · l level · r refresh · F1 · Esc dashboard
```

<a id="s15"></a>

### 15. Key module

Opens with: `k` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-keys-list-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Key module  ·  server (admin)  ·  magvault · admin                                                            server running
╔ 1 Client keys ═════════════════════════════════════════════════════════════════════════╗┌ 2 Selected key ──────────────────────────────────────────┐
║                                                                                        ║│                                                          │
║   label (client)      fingerprint                                                      ║│ label (client)  serihopper                               │
║ ▶ serihopper          SHA256:H5NnrS4CzforCWboG6dAzubdKgjwPZ+5YPX7lvP250g               ║│ fingerprint                                              │
║   magvault-client     SHA256:Oab+Hj2um8k2JZTL+ZRWMSKVqwd8sNhK0JIyf9ux0qc               ║│   SHA256:H5NnrS4CzforCWboG6dAzubdKgjwPZ+5YPX7lvP250g     │
║   rafiki              SHA256:qFKQTzn6kKkKEkMup3u4F9H+5PxXxowtocFgY1mYpcw               ║│                                                          │
║   claude-vm           SHA256:Ne2ovBxPyfEL4pt9aN0Jl56AX+4XGUgW5cbQeonS/nc               ║│ Actions                                                  │
║                                                                                        ║│   x  Revoke this key (asks first)                        │
║ 4 keys in client-keys.txt                                                              ║│      removes it from client-keys.txt                     │
║                                                                                        ║│                                                          │
║                                                                                        ║│ Add a client key                                         │
║                                                                                        ║│   n  New key   g  Generate   p  Paste                    │
║                                                                                        ║│                                                          │
║                                                                                        ║│ Only an admin (magvault) can grant access.               │
║                                                                                        ║│ No self-service enrollment.                              │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║                                                                                        ║│                                                          │
║ Public keys and labels only. Server-generated private                                  ║│                                                          │
║ keys are never kept after they have been shown.                                        ║│                                                          │
╚════════════════════════════════════════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · n new key · g generate · p paste public key · x revoke (asks) · Esc dashboard
```

<a id="s16"></a>

### 16. Zmag manager

Opens with: `z` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-zmag-main-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  two-pane  ·  magvault · admin                                                                server running
╔ 1 Server mags ═════════════════════════════════════════════╗┌ 2 Zmag contents ─────────────────────────────────────────────────────────────────────┐
║                                                            ║│                                                                                      │
║ project all projects ▾   (f)                               ║│   [zmag-02]                                                                          │
║                                                            ║│                                                                                      │
║   mag               size       copies  02                  ║│ zmag-02  primary · local · ONLINE                                                    │
║ ▶ ServalTest…Mag03  726.3 MB     0     ·                   ║│ 1.6 GB used of 1.9 TB · 2 mags                                                       │
║   ServalTest…Mag09  519.3 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag13  97.6 MB      1     ●                   ║│ mag                 size                                                             │
║   ServalTest…Mag04  97.6 MB      0     ·                   ║│   ServalTest…Mag13  97.6 MB                                                          │
║   ServalTest…Mag10  97.6 MB      0     ·                   ║│   P-Close_VG…Mag01  97.6 MB                                                          │
║   ServalTest…Mag02  165.1 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag07  519.3 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag01  176.6 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag08  755.2 KB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag06  232.0 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag11  97.6 MB      0     ·                   ║│                                                                                      │
║   P-Close_VG…Mag01  97.6 MB      1     ●                   ║│                                                                                      │
║   ServalTest…Mag05  97.6 MB      0     ·                   ║│                                                                                      │
║   ServalTest…Mag12  97.6 MB      0     ·                   ║│                                                                                      │
║   P-LetGo_VG…Mag01  97.6 MB      0     ·                   ║│                                                                                      │
║                                                            ║│                                                                                      │
║ copies = placements across zmags. 0 or 1 shown in amber.   ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║ c copy to selected zmag (whole mag)                        ║│ ← → switch zmag                                                                      │
║ s snapshots   p pool health   n new zmag                   ║│                                                                                      │
╚════════════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────┘
┌ 3 Operations ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Auto-backup   off  a turns it on                                                                                                                   │
│ No copy running.                                                                                                                                   │
│ last: P-Close_VG…Mag01 → zmag-02 done                                                                                                              │
│ queued  nothing                                                                                                                                    │
│ Cold pull requests  none                                                                                                                           │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · ←→ zmag · c copy · e evict · b bin · f project · a auto · i import · x eject · n new · s snaps · p health · F1 · Esc dashboard
```

<a id="s17"></a>

### 17. Zmag manager · snapshots

Opens with: `s` in the Zmag manager. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-zmag-snaps-list-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  snapshots  ·  magvault · admin                                                               server running
┌ 1 Scope ───────────────────┐╔ 2 Snapshots · zmag-02 ═══════════════════════════════════════════════════════════════════════════════════════════════╗
│                            │║                                                                                                                      ║
│ ▶ zmag-02   here           │║   snapshot                                  created           used      hold                                         ║
│                            │║   no snapshots                                                                                                       ║
│ selected mag               │║                                                                                                                      ║
│ ServalTest…Mag03           │║ h  hold / release      d  destroy (asks)                                                                             ║
│                            │║                                                                                                                      ║
│ m mag snapshots            │║                                                                                                                      ║
│ z zmag snapshots           │║                                                                                                                      ║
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
 ↑↓ move · h hold/release · d destroy · m mag · z zmag · Tab pane · r refresh · F1 · Esc back to zmag manager
```

<a id="s18"></a>

### 18. Zmag manager · pool health

Opens with: `p` in the Zmag manager. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-zmag-health-online-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  pool health  ·  magvault · admin                                                             server running
╔ 1 Pools ═══════════════════╗┌ 2 zmag-02 status ────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║ ▶ zmag-02     ONLINE       ║│ state   ONLINE      mirror · 2 drives · 1.9 TB · 1.6 GB used                                                         │
║                            ║│ errors  No known data errors                                                                                         │
║                            ║│ scrub   none yet                                                                                                     │
║                            ║│                                                                                                                      │
║                            ║│ drive       state       read/write/cksum                                                                             │
║                            ║│   sdb       ONLINE      0 0 0                                                                                        │
║                            ║│   sdd       ONLINE      0 0 0                                                                                        │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
║                            ║┌ 3 SMART · selected drive sdb ────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║                            ║│ m reads SMART for the selected drive (sudo password).                                                                │
║                            ║│                                                                                                                      │
║                            ║│ b  scrub   r  replace drive   t  SMART self-test   m  refresh SMART                                                  │
║                            ║│ zpool actions need the sudo password. Local pools only.                                                              │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ move · b scrub · r replace drive · t self-test · m refresh SMART · Tab pane · F1 · Esc back to zmag manager
```

<a id="s19"></a>

### 19. Zmag manager · new zmag

Opens with: `n` in the Zmag manager. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-zmag-create-none-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  new zmag  ·  magvault · admin                                                                server running
╔ 1 Raw drives (mark 2 to 12) ════════════════════════════════════════════════╗┌ 2 Confirm ──────────────────────────────────────────────────────────┐
║                                                                             ║│                                                                     │
║ drive      model      serial       size     state                           ║│ name          zmag-03  (auto-generated, next free)                  │
║   no raw drives                                                             ║│ role          [primary]  backup    ←→ chooses                       │
║                                                                             ║│ layout        2 to 12 drives · 0 marked                             │
║ 0 marked (2 to 12)                                                          ║│                                                                     │
║                                                                             ║│                                                                     │
║ Space mark / unmark                                                         ║│ fixed properties                                                    │
║ Only drives with no pool and no partitions are listed.                      ║│   recordsize=1M                                                     │
║ A disk with two paths is one drive (one row).                               ║│   compression=lz4                                                   │
║                                                                             ║│   atime=off                                                         │
║ Pools already on the system (not listed, never touched):                    ║│   magvault:type=zmag                                                │
║   wildraid  not a zmag, ignored                                             ║│   setuid, devices, exec, sharenfs, sharesmb=off                     │
║                                                                             ║│   magvault:role=primary                                             │
║                                                                             ║│                                                                     │
║                                                                             ║│ Mark 2 to 12 drives (0 marked).                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│ Needs the sudo password (zpool create).                             │
║                                                                             ║│                                                                     │
║                                                                             ║│  Enter  CREATE ZMAG      Esc  cancel                                │
║                                                                             ║│                                                                     │
║                                                                             ║│                                                                     │
║                                                                             ║│ 3  Create the pool and mount it at /mnt/zmags/zmag-03.              │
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
╚═════════════════════════════════════════════════════════════════════════════╝└─────────────────────────────────────────────────────────────────────┘
 ↑↓ move · Space mark · l layout · ←→ role · Tab pane · Enter create (sudo password) · F1 · Esc back
```

<a id="s20"></a>

### 20. Zmag manager · recycle bin

Opens with: `b` in the Zmag manager. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-zmag-bin-empty-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  recycle bin  ·  magvault · admin                                                             server running
╔ Recycle bin · hot & cold ══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
║                                                                                                                                                    ║
║ 0 mag(s) hot & cold, 0 B on the server                                                                                                             ║
║                                                                                                                                                    ║
║     mag                 size        copies on                                                                                                      ║
║   empty: no evicted mag is still on the server                                                                                                     ║
║                                                                                                                                                    ║
║ d deletes only the server's working copy; the zmag copies stay.                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 ↑↓ move · Space mark · a all/none · u back online · d clear (type yes) · x delete what waits (sudo) · F1 · Esc back
```

<a id="s21"></a>

### 21. Profile Editor · camera profiles

Opens with: `p` on the Dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-profiles-camera-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Profile Editor  ·  camera profiles  ·  magvault · admin                                                       server running
┌ 1 Type ────────────┐╔ 2 cameras/ ════════════════╗┌ 3 Edit generic-avchd.cam ────────────────────────────┐┌ 4 File on disk / checks ───────────────┐
│                    │║                            ║│                                                      ││ name: Generic AVCHD                    │
│ ▶ Camera           │║ ▶ generic-avchd.cam        ║│   name                Generic AVCHD                  ││ id: generic-avchd                      │
│                    │║   panasonic-ag-cx350.cam   ║│   id                  generic-avchd                  ││                                        │
│   Encoder          │║   sony-a7siii.cam          ║│   short_name          AVCHD                          ││ vendor: Generic                        │
│                    │║   sony-fdr-ax33.cam        ║│   vendor              Generic                        ││ model: AVCHD                           │
│ future types       │║   sony-fdr-ax53.cam        ║│   model               AVCHD                          ││ card_layout: PRIVATE                   │
│ appear here        │║   sony-ilce-7m3.cam        ║│   card_layout         PRIVATE                        ││ filename_pattern: *.MTS                │
│                    │║   sony-ilme-fx6.cam        ║│   filename_pattern    *.MTS                          ││                                        │
│                    │║   sony-pxw-fs5.cam         ║│   file_formats        AVCHD                          ││ file_formats: AVCHD                    │
│                    │║   sony-pxw-fs7.cam         ║│   default_format      AVCHD                          ││ default_format: AVCHD                  │
│                    │║   sony-vg20.cam            ║│   gamma               Rec.709                        ││                                        │
│                    │║                            ║│   default_gamma       Rec.709                        ││ gamma: Rec.709                         │
│                    │║                            ║│   gamut               Rec.709                        ││ default_gamma: Rec.709                 │
│                    │║                            ║│   default_gamut       Rec.709                        ││                                        │
│                    │║                            ║│   typical_resolutions 1920x1080, 1440x1080           ││ gamut: Rec.709                         │
│                    │║                            ║│   typical_fps         24, 25, 30, 50, 60             ││ default_gamut: Rec.709                 │
│                    │║                            ║│   audio_channels      2, 6                           ││                                        │
│                    │║                            ║│   notes               Fallback when a card is AVCHD-…││ typical_resolutions: 1920x1080, 1440x1…│
│                    │║                            ║│                                                      ││ typical_fps: 24, 25, 30, 50, 60        │
│                    │║                            ║│                                                      ││ audio_channels: 2, 6                   │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││ notes: Fallback when a card is AVCHD-f…│
│                    │║                            ║│                                                      ││ short_name: AVCHD                      │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║                            ║│                                                      ││                                        │
│                    │║ n new                      ║│                                                      ││                                        │
│                    │║ c duplicate                ║│                                                      ││ ────────────────────────────────────── │
│                    │║ x delete (asks)            ║│                                                      ││ Checks                                 │
│ r reload disk      │║ Ctrl+S save                ║│                                                      ││ ✓ required fields present              │
│                    │║                            ║│                                                      ││ ✓ id matches filename                  │
└────────────────────┘╚════════════════════════════╝└──────────────────────────────────────────────────────┘└────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · n new · c duplicate · x delete · r reload · Ctrl+S save · F1 · Esc dashboard
```

<a id="s22"></a>

### 22. Profile Editor · encoder profiles

Opens with: Encoder in the Type pane. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-profiles-encoder-inuse-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Profile Editor  ·  encoder profiles  ·  magvault · admin                                                      server running
╔ 1 Type ════════════╗┌ 2 encoders/ ───────────────┐┌ 3 Edit default-320p-gpu.enc ─────────────────────────┐┌ 4 File on disk / checks ───────────────┐
║                    ║│                            ││                                                      ││ name: default-320p-gpu                 │
║   Camera           ║│ ▶ default-320p-gpu.enc     ││   name                default-320p-gpu               ││ id: default-320p-gpu                   │
║                    ║│   default-320p.enc         ││   id                  default-320p-gpu               ││ type: 320p          # 320p | hq | cust…│
║ ▶ Encoder          ║│   hevc-hq.enc              ││   type                320p                           ││                                        │
║                    ║│                            ││   codec               h264_vaapi                     ││ codec: h264_vaapi                      │
║ future types       ║│                            ││   height              320                            ││ height: 320         # width calculated…│
║ appear here        ║│                            ││   rate_control        qp                             ││ rate_control: qp    # VAAPI constant q…│
║                    ║│                            ││   crf                                                ││ qp: 26                                 │
║                    ║│                            ││   bitrate                                            ││                                        │
║                    ║│                            ││   qp                  26                             ││ audio_codec: aac                       │
║                    ║│                            ││   preset                                             ││ audio_bitrate: 128k                    │
║                    ║│                            ││   audio_codec         aac                            ││                                        │
║                    ║│                            ││   audio_bitrate       128k                           ││ container: mp4                         │
║                    ║│                            ││   container           mp4                            ││                                        │
║                    ║│                            ││   frame rate          source (locked)                ││ notes: Library proxy on the GPU. Same …│
║                    ║│                            ││   aspect              source (locked)                ││                                        │
║                    ║│                            ││   audio channels      source (locked)                ││                                        │
║                    ║│                            ││   notes               Library proxy on the GPU. Same…││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││                                        │
║                    ║│                            ││                                                      ││ ────────────────────────────────────── │
║                    ║│                            ││                                                      ││ Checks                                 │
║                    ║│ n new                      ││                                                      ││ ✓ required fields present              │
║                    ║│ c duplicate                ││                                                      ││ ✓ id matches filename                  │
║                    ║│ x delete (asks)            ││                                                      ││ ⚠ the 320p profile (magvault.conf, or  │
║ r reload disk      ║│ Ctrl+S save                ││                                                      ││   its default): every new mag's        │
║                    ║│                            ││                                                      ││   proxies use it                       │
╚════════════════════╝└────────────────────────────┘└──────────────────────────────────────────────────────┘└────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · n new · c duplicate · x delete · r reload · Ctrl+S save · F1 · Esc dashboard
```

<a id="s23"></a>

### 23. sudo password popup

Opens with: any pool or drive action (here `i` import in the Zmag manager); closed with Esc. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-sudo-popup-import-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Zmag manager  ·  two-pane  ·  magvault · admin                                                                server running
╔ 1 Server mags ═════════════════════════════════════════════╗┌ 2 Zmag contents ─────────────────────────────────────────────────────────────────────┐
║                                                            ║│                                                                                      │
║ project all projects ▾   (f)                               ║│   [zmag-02]                                                                          │
║                                                            ║│                                                                                      │
║   mag               size       copies  02                  ║│ zmag-02  primary · local · ONLINE                                                    │
║ ▶ ServalTest…Mag03  726.3 MB     0     ·                   ║│ 1.6 GB used of 1.9 TB · 2 mags                                                       │
║   ServalTest…Mag09  519.3 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag13  97.6 MB      1     ●                   ║│ mag                 size                                                             │
║   ServalTest…Mag04  97.6 MB      0     ·                   ║│   ServalTest…Mag13  97.6 MB                                                          │
║   ServalTest…Mag10  97.6 MB      0     ·                   ║│   P-Close_VG…Mag01  97.6 MB                                                          │
║   ServalTest…Mag02  165.1 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag07  519.3 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag01  176.6 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag08  755.2 KB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag06  232.0 MB     0     ·                   ║│                                                                                      │
║   ServalTest…Mag11  97.6 MB      0 ╔ sudo ════════════════════════════════════════════════════════════════════╗                                    │
║   P-Close_VG…Mag01  97.6 MB      1 ║                                                                          ║                                    │
║   ServalTest…Mag05  97.6 MB      0 ║  Import the zmags on the attached drives needs your sudo password.       ║                                    │
║   ServalTest…Mag12  97.6 MB      0 ║                                                                          ║                                    │
║   P-LetGo_VG…Mag01  97.6 MB      0 ║  Password  ▏                                                             ║                                    │
║                                    ║                                                                          ║                                    │
║ copies = placements across zmags. 0║  Enter run · Esc or Ctrl-C cancel (nothing is run)                       ║                                    │
║                                    ║  The password goes to sudo only; it is never logged.                     ║                                    │
║                                    ╚══════════════════════════════════════════════════════════════════════════╝                                    │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║                                                            ║│                                                                                      │
║ c copy to selected zmag (whole mag)                        ║│ ← → switch zmag                                                                      │
║ s snapshots   p pool health   n new zmag                   ║│                                                                                      │
╚════════════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────┘
┌ 3 Operations ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Auto-backup   off  a turns it on                                                                                                                   │
│ No copy running.                                                                                                                                   │
│ last: P-Close_VG…Mag01 → zmag-02 done                                                                                                              │
│ queued  nothing                                                                                                                                    │
│ Cold pull requests  none                                                                                                                           │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · ←→ zmag · c copy · e evict · b bin · f project · a auto · i import · x eject · n new · s snaps · p health · F1 · Esc dashboard
```

<a id="s24"></a>

### 24. Admin-only notice (as a producer)

Opens with: `k`, `p`, `s` or `z` as `magvault-producer`. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-dash-producer-k-120x36.txt).

```text
 MAGVAULT  ·  server  ·  Dashboard  ·  magvault-producer · producer                                                                    server running
╔ Modules ═══════════════════╗┌ Status ──────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│                                                                                                                      │
║  ▶ m  Project manager      ║│  Server       running                                                                                                │
║    g  Logging              ║│                                                                                                                      │
║    l  Library              ║│  Projects     1 open real · 2 temp (T) · 0 closed                                                                    │
║    e  Export bins          ║│  Waiting      2 mag(s) in temp projects, for a producer to                                                           │
║    v  Logs                 ║│               merge or approve them (m Project manager)                                                              │
║                            ║│  Encoder      0 job(s) queued                                                                                        │
║  ↑↓ move · Enter open      ║│  Health       ok                                                                                                     │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                          ╔ Key module ══════════════════════════════════════════════════════════════════════════════════╗                          │
║                          ║                                                                                              ║                          │
║                          ║  Client keys are the admin's: only magvault can grant or revoke access.                      ║                          │
║                          ║                                                                                              ║                          │
║                          ║  any key closes                                                                              ║                          │
║                          ╚══════════════════════════════════════════════════════════════════════════════════════════════╝                          │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 m Project manager · g Logging · l Library · e Export bins · v Logs · r refresh · d details · F1 help · q quit
```

## Client TUI

<a id="s25"></a>

### 25. Client dashboard

Opens with: `magvault ui` on the client. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-cdash-connected-120x36.txt).

```text
 MAGVAULT  ·  Dashboard                                                                                                                ● server ready
╔ 1 Modules ═════════════════╗┌ Next ────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│ Insert a camera card, then press i to ingest.                                                                        │
║▶ [i] Ingest                ║└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
║                            ║┌ 2 Server ────────────────────────────────────────────────┐┌ 3 Local media ───────────────────────────────────────────┐
║  [j] Job card              ║│                                                          ││                                                          │
║                            ║│ ● server ready                                           ││ Local staging   14 mag(s) on the server, kept (one backup│
║  [g] Logging               ║│ Uploads are verified and committed.                      ││                 ███░░░░░░░░░░░░░  2.6 GB used / 11.3 GB f│
║                            ║│                                                          ││ No field drive connected.                                │
║  [l] Library               ║│                                                          ││                                                          │
║                            ║│                                                          ││                                                          │
║  [h] Server dashboard      ║│                                                          ││                                                          │
║                            ║└──────────────────────────────────────────────────────────┘└──────────────────────────────────────────────────────────┘
║  [s] Settings              ║┌ 4 Recent activity ───────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│ 20:54  Mag 2011-05-01 Maasai-Mara VG20: magcard now names it 2011_05_01_P-Close_VG20_Mag01 (local staging; previous  │
║ g l h s: later phases      ║│ card backed up)                                                                                                      │
║                            ║│ 20:53  people synced: 2                                                                                              │
║ ↑↓ move   Enter open       ║│ 20:53  locations synced: 5 in use                                                                                    │
║ y sync   r refresh         ║│ 20:53  Mag 2011-05-01 Maasai-Mara VG20 ingested on client (97.6 MB) · 12 files, 2 clips · project P-Close            │
║ d details   F1 help        ║│ 20:53  Mag 2011-05-01 Maasai-Mara VG20 committed on the server (magvaultclient@10.66.0.9)                            │
║ q quit                     ║│ 20:53  ⚠ project P-Close: Camera footage does not meet project requirements. Mag 2011-05-01 Maasai-Mara VG20: frame  │
║                            ║│ rate mixed: 50 fps, 25i (project requires 25 fps)                                                                    │
║                            ║│ 20:53  Mag 2011-05-01 Maasai-Mara VG20 copied to local staging (97.6 MB)                                             │
║                            ║│ 20:53  ⚠ re-ingest of an already dumped card (earlier mag 2011-05-01 Lake-Natron VG20): forced (--force, or confirmed│
║                            ║│ in the TUI)                                                                                                          │
║                            ║│ 20:53  temp project P-Close created (requires 25 fps)                                                                │
║                            ║│ 19:12  Mag 2011-05-01 Lake-Natron VG20: magcard now names it 2011_05_01_P-LetGo_VG20_Mag01 (local staging; previous  │
║                            ║│ card backed up)                                                                                                      │
║                            ║│ 19:12  Mag 2011-05-01 Lake-Natron VG20 committed on the server (from local staging)                                  │
║                            ║│ 19:12  people synced: 2                                                                                              │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · i ingest · y sync · r refresh · d details · h server dashboard · s settings · F1 help · q quit
```

<a id="s26"></a>

### 26. Ingest

Opens with: `i` on the client dashboard (with camera cards detected). 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-ingest-nocard-120x36.txt).

```text
 MAGVAULT  ·  Ingest                                                                                                                   ● server ready
╔ 1 Detected ════════════════════╗┌ 2 Card ──────────────────────────────────────────────────────┐┌ System time ─────────────────────────────────────┐
║                                ║│                                                              ││ 21/12/2026  22:52:41                             │
║▶ Panasonic AG-CX350    176.6 MB║│ pick a card in 1 Detected                                    │└──────────────────────────────────────────────────┘
║  Panasonic-AG-CX350 · directory║│                                                              │┌ 3 Project ───────────────────────────────────────┐
║  ● files match an ingested mag ║│                                                              ││  Project    (pick one)  ▾                        │
║                                ║│                                                              ││  Enter pick · n new temp project                 │
║  Sony FDR-AX53         165.1 MB║│                                                              ││                                                  │
║  Sony-FDR-AX3 · directory      ║│                                                              ││                                                  │
║  ● files match an ingested mag ║│                                                              ││                                                  │
║                                ║│                                                              │└──────────────────────────────────────────────────┘
║  Sony ILME-FX6         726.3 MB║│                                                              │┌ 4 Details ───────────────────────────────────────┐
║  Sony-FX6-ACAE-E116 · directory║│                                                              ││  Camera     (pick one)  ▾                        │
║  ● files match an ingested mag ║│                                                              ││  Format     -  ▾                                 │
║                                ║│                                                              ││  Gamma      -  ▾                                 │
║  Sony A7 III            97.6 MB║│                                                              ││  Gamut      -  ▾                                 │
║  Sony-ILCE-7M3 · directory     ║│                                                              ││  Shoot day  (pick one)                           │
║  ● files match an ingested mag ║│                                                              ││  Notes      (optional)                           │
║                                ║│                                                              ││  Model      (not on the card)                    │
║  Sony NEX-VG20          97.6 MB║│                                                              ││  Location   (pick one)  ▾                        │
║  Sony-NEX-VG20 · directory     ║│                                                              ││  Operator   (not set)  ▾                         │
║  ● files match an ingested mag ║│                                                              ││ ✗ camera  ✗ gamma/gamut  ✗ location              │
║                                ║│                                                              ││ ✗ project  ✗ shoot day  ✓ target                 │
║  Sony PXW-FS5          232.0 MB║│                                                              ││                                                  │
║  Sony-PXW-FS5 · directory      ║│                                                              ││                                                  │
╚════════════════════════════════╝└──────────────────────────────────────────────────────────────┘└──────────────────────────────────────────────────┘
┌ Ingest ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ [ p  PULL ]  card → local staging → server  · SHA-256 verified · folder ?_?_?_?_…                                                                  │
│ Next: Pick a card in 1 Detected (Enter).                                                                                                           │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ 5 Targets ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  [x] Local staging   ████░░░░░░░░░░░░░░░░  2.5 GB used / 11.4 GB free  · 13 on server, kept                                                        │
│  [x] Server          ready                                                                                                                         │
│[!] No field backup selected: keep the card until the server confirms.  ·  Staging auto-cleans after two backups (can be disabled).                 │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Log ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                                                    │
│                                                                                                                                                    │
│                                                                                                                                                    │
│                                                                                                                                                    │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ←→ pane · Enter pick · n new temp · r rescan · p PULL · o prepare · c clean · y sync · l log · F1 help · Esc dashboard
```

<a id="s27"></a>

### 27. Ingest · project picker

Opens with: Enter on the Project pane. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-ingest-project-picker-120x36.txt).

```text
 MAGVAULT  ·  Ingest                                                                                                                   ● server ready
┌ 1 Detected ────────────────────┐┌ 2 Card ──────────────────────────────────────────────────────┐┌ System time ─────────────────────────────────────┐
│                                ││                                                              ││ 21/12/2026  23:35:53                             │
│  no camera card detected       ││ pick a card in 1 Detected                                    │└──────────────────────────────────────────────────┘
│                                ││                                                              │╔ 3 Project ═══════════════════════════════════════╗
│  type a path…                  ││                                                              │║▶ Project    (pick one)  ▾                        ║
│                                ││                                                              │║  Enter pick · n new temp project                 ║
│                                ││                                                              │║                                                  ║
│                                ││                                                              │║                                                  ║
│                                ││                                                              │║                                                  ║
│                                ││                                                              │╚══════════════════════════════════════════════════╝
│                                ││                                                              │┌ 4 Details ───────────────────────────────────────┐
│                                ││                                                              ││  Camera     (pick one)  ▾                        │
│                                ││                                                              ││  Format     -  ▾                                 │
│                                ││                                                              ││  Gamma      -  ▾                                 │
│                                ││     ╔ Project ═══════════════════════════════════════════════════════════╗  -  ▾                                 │
│                                ││     ║                                                                    ║  (pick one)                           │
│                                ││     ║  ▶ ServalTest  · requires 25 fps                                   ║  (optional)                           │
│                                ││     ║    P-Close (T)  · requires 25 fps                                  ║  (not on the card)                    │
│                                ││     ║    P-LetGo (T)  · requires 25 fps                                  ║  (pick one)  ▾                        │
│                                ││     ║    P7-Temp (T)  · requires 25 fps  · local (e edit, Del delete)    ║  (not set)  ▾                         │
│                                ││     ║    + new temp project…                                             ║✗ gamma/gamut  ✗ location              │
│                                ││     ║                                                                    ║ ✗ shoot day  ✓ target                 │
│                                ││     ║  open projects only · (T) temp · Enter pick · e edit · Del delete  ║                                       │
│ r rescan    ↑↓ item            ││     ║  · Esc cancel                                                      ║                                       │
└────────────────────────────────┘└─────╚════════════════════════════════════════════════════════════════════╝───────────────────────────────────────┘
┌ Ingest ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ [ p  PULL ]  card → local staging → server  · SHA-256 verified · folder ?_?_?_?_…                                                                  │
│ Next: Pick a card in 1 Detected (Enter).                                                                                                           │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ 5 Targets ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  [x] Local staging   ████░░░░░░░░░░░░░░░░  2.6 GB used / 11.3 GB free  · 14 on server, kept                                                        │
│  [x] Server          ready                                                                                                                         │
│[!] No field backup selected: keep the card until the server confirms.  ·  Staging auto-cleans after two backups (can be disabled).                 │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Log ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ prepare cancelled; nothing written                                                                                                                 │
│                                                                                                                                                    │
│                                                                                                                                                    │
│                                                                                                                                                    │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ←→ pane · Enter pick · n new temp · r rescan · p PULL · o prepare · c clean · y sync · l log · F1 help · Esc dashboard
```

<a id="s28"></a>

### 28. Prepare USB drive popup

Opens with: `o` in Ingest. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-prepare-drives-120x36.txt).

```text
 MAGVAULT  ·  Ingest                                                                                                                   ● server ready
╔ 1 Detected ════════════════════╗┌ 2 Card ──────────────────────────────────────────────────────┐┌ System time ─────────────────────────────────────┐
║                                ║│                                                              ││ 21/12/2026  23:35:25                             │
║  no camera card detected       ║│ pick a card in 1 Detected                                    │└──────────────────────────────────────────────────┘
║                                ║│                                                              │┌ 3 Project ───────────────────────────────────────┐
║▶ type a path…                  ║│                                                              ││  Project    (pick one)  ▾                        │
║                                ║│                                                              ││  Enter pick · n new temp project                 │
║                                ║│                                                              ││                                                  │
║                                ║│                                                              ││                                                  │
║                                ║│                                                              ││                                                  │
║                                ║│                                                              │└──────────────────────────────────────────────────┘
║                                ║│                                                              │┌ 4 Details ───────────────────────────────────────┐
║                                ║│                                                              ││  Camera     (pick one)  ▾                        │
║                                ║│                                                              ││  Format     -  ▾                                 │
║                          ╔ Prepare USB drive · step 1 of 2 · master ════════════════════════════════════════════════════╗                          │
║                          ║                                                                                              ║                          │
║                          ║  Mount the smaller drive first and prepare it as master.                                     ║                          │
║                          ║                                                                                              ║                          │
║                          ║  Connected drives                                                                            ║ card)                    │
║                          ║    no USB drive found (camera cards are never prepared)                                      ║ ▾                        │
║                          ║                                                                                              ║▾                         │
║                          ║  Enter  pick as master                                                                       ║  ✗ location              │
║                          ║  Pick the master first. Its size becomes the set size.                                       ║ ✓ target                 │
║                          ║  Nothing is written until the sudo password is accepted.                                     ║                          │
║ r rescan    ↑↓ item      ║  d shows device names                                                                        ║                          │
╚══════════════════════════║                                                                                              ║──────────────────────────┘
┌ Ingest ──────────────────║  Esc  Cancel · nothing is written until sudo is accepted                                     ║──────────────────────────┐
│ [ p  PULL ]  card → local╚══════════════════════════════════════════════════════════════════════════════════════════════╝                          │
│ Next: Pick a card in 1 Detected (Enter).                                                                                                           │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ 5 Targets ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  [x] Local staging   ████░░░░░░░░░░░░░░░░  2.6 GB used / 11.3 GB free  · 14 on server, kept                                                        │
│  [x] Server          ready                                                                                                                         │
│[!] No field backup selected: keep the card until the server confirms.  ·  Staging auto-cleans after two backups (can be disabled).                 │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Log ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                                                    │
│                                                                                                                                                    │
│                                                                                                                                                    │
│                                                                                                                                                    │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ←→ pane · Enter pick · n new temp · r rescan · p PULL · o prepare · c clean · y sync · l log · F1 help · Esc dashboard
```

<a id="s29"></a>

### 29. Job card

Opens with: `j` on the client dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-jobcard-120x36.txt).

```text
 MAGVAULT  ·  Job card                                                                                                                 ● server ready
╔ Open projects ═══════════════════════════════════════════╗┌ Job card ──────────────────────────────────────────────────────────────────────────────┐
║                                                          ║│                                                                                        │
║ ▶ ServalTest                                             ║│  ServalTest                                                                            │
║   P-Close (T)                                            ║│  real project                                                                          │
║   P-LetGo (T)                                            ║│                                                                                        │
║   P7-Temp (T)                                            ║│  Frame rate   25 fps                                                                   │
║                                                          ║│  Resolution   any                                                                      │
║                                                          ║│  GOP          any                                                                      │
║                                                          ║│                                                                                        │
║                                                          ║│  A card that does not meet these is a warning at ingest, logged to the project.        │
║                                                          ║│                                                                                        │
║                                                          ║│  This key: read-only (a producer key may change the Job card)                          │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
║                                                          ║│                                                                                        │
╚══════════════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ project · e change (producer key) · r refresh · d details · Esc dashboard · F1 help
```

<a id="s30"></a>

### 30. Client Library

Opens with: `l` on the client dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-clibrary-pulled-120x36.txt).

```text
 MAGVAULT  ·  Library                                                                                                                  ● server ready
┌ 1 Projects ────────────┐┌ 2 Mags ──────────────────────────┐╔ 3 Clips ═══════════════════════════╗┌ 4 Player and export list ──────────────────────┐
│                        ││                                  │║                                    ║│                                                │
│▶ ServalTest            ││▶ 2011_05_01 VG20 Mag05     warm  │║▶  …ROOT/100PNV01/M2U00001.MPG local║│         Playback comes in a later pass         │
│  open                  ││  2011_05_01 VG20 Mag11     warm  │║   …VCHD/BDMV/STREAM/00000.MTS local║│         (mpv on the local 320p proxy)          │
│  P-Close (T)           ││  2011_05_01 VG20 Mag12     warm  │║                                    ║│                                                │
│  open                  ││  2015_01_01 FS5 Mag06      warm  │║                                    ║│ ▶  MP_ROOT/100PNV01/M2U00001.MPG               │
│  P-LetGo (T)           ││  2024_07_17 FX6 Mag08      warm  │║                                    ║│                                                │
│  open                  ││  2026_11_27 A7III Mag04    warm  │║                                    ║│ ────────────────────────────────────────────── │
│                        ││  2026_11_27 A7III Mag10    warm  │║                                    ║│ Export list (exportcard.txt)                   │
│                        ││  2026_11_27 A7III Mag13    warm  │║                                    ║│ no export open: a asks for its name            │
│                        ││  2026_11_27 AX53 Mag02     warm  │║                                    ║│ (1 earlier: its name reopens it)               │
│                        ││  2026_11_27 CX350 Mag01    warm  │║                                    ║│                                                │
│                        ││  2026_11_27 FS7 Mag07      warm  │║                                    ║│ pulled 2 proxies of 20110501_Maasai-Mara_VG20_…│
│                        ││  2026_11_27 FS7 Mag09      warm  │║                                    ║│                                                │
│                        ││  2026_11_27 FX6 Mag03      warm  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││                                  │║                                    ║│                                                │
│                        ││ warm = online on server          │║                                    ║│                                                │
│                        ││ cold = on a zmag only            │║ + on the export list               ║│                                                │
│ open + closed shown    ││ hot & cold = both                │║ p pull missing proxies             ║│                                                │
└────────────────────────┘└──────────────────────────────────┘╚════════════════════════════════════╝└────────────────────────────────────────────────┘
 Export list   warm 0   cold 0   pulling 0      Proxies   local 2   missing 0   pulling 0
 Tab pane · ↑↓ move · a add to list · e export · p pull proxies · r refresh · F1 · Esc dashboard
```

<a id="s31"></a>

### 31. Client Settings

Opens with: `s` on the client dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-csettings-120x36.txt).

```text
 MAGVAULT  ·  Settings  ·  CLIENT VIEW                                                                                                 ● server ready
╔ 1 Client settings ═══════════════════════════════════════════════════════════════════════════════════╗┌ 2 Selected setting ────────────────────────┐
║                                                                                                      ║│                                            │
║ setting       value                                                                                  ║│ file      client path.conf                 │
║ ▶ proxy cache  /home/ubuntu/mvclient-serval/client-proxies                                           ║│ key       proxy cache                      │
║                ✓ exists                                                                              ║│ value     /home/ubuntu/mvclient-serval/cli…│
║   server host  10.66.0.9                                                                             ║│                                            │
║                limited edit                                                                          ║│ Validation                                 │
║   server user  magvaultclient                                                                        ║│ ✓ folder exists                            │
║                limited edit                                                                          ║│                                            │
║                                                                                                      ║│ Holds the local 320p proxy cache.          │
║ Not shown on the client                                                                              ║│                                            │
║   server paths, admin settings                                                                       ║│                                            │
║                                                                                                      ║│                                            │
║ Proxy cache path comes from the client path.conf.                                                    ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║ Ctrl+S saves · r reload from disk                                                                    ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│ Enter edit · Esc dashboard                 │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────┘
 ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · F1 · Esc dashboard
```

<a id="s32"></a>

### 32. Logging (stub)

Opens with: `g` on the client dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-cstub-logging-120x36.txt).

```text
 MAGVAULT  ·  Logging                                                                                                                  ● server ready
╔ Logging ═══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
║                                                                                                                                                    ║
║  Logging comes in Phase 3 (PLAN.md roadmap).                                                                                                       ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 Esc dashboard
```

<a id="s33"></a>

### 33. Server dashboard (stub)

Opens with: `h` on the client dashboard. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-cstub-serverdash-120x36.txt).

```text
 MAGVAULT  ·  Server dashboard                                                                                                         ● server ready
╔ Server dashboard ══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
║                                                                                                                                                    ║
║  The server dashboard comes in Phase 2. It will open on the server over SSH (key h).                                                               ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
║                                                                                                                                                    ║
╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 Esc dashboard
```

<a id="s34"></a>

### 34. About Magvault popup (client)

Opens with: F2 from any client help. 150x42 below; [120x36](tui-screen-tour-827ecb7/cap-cabout-popup-120x36.txt).

```text
 MAGVAULT  ·  Dashboard                                                                                                   ◐ server up, committer down
╔ 1 Modules ═════════════════╗┌ Next ────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
║                            ║│ The server's committer is down: ingest still copies locally; sync waits.                                             │
║▶ [i] Ingest                ║└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
║                            ║┌ 2 Server ────────────────────────────────────────────────┐┌ 3 Local media ───────────────────────────────────────────┐
║  [j] Job card          ╔ About Magvault ══════════════════════════════════════════════════════════════════════════════════╗                        │
║                        ║                                                                                                  ║server, kept (one backup│
║  [g] Logging           ║        /|   ,^.                                                                                  ║ 2.6 GB used / 11.3 GB f│
║                        ║       / |_.'   `-._______________                                                                ║                        │
║  [l] Library           ║      <     o                     `-.                                                             ║                        │
║                        ║       `-._   ._____________.--.     \~                                                           ║                        │
║  [h] Server dashboard  ║           | |               |  |  | |                                                            ║                        │
║                        ║           |_|               |__|  |_|                                                            ║────────────────────────┘
║  [s] Settings          ║                                                                                                  ║────────────────────────┐
║                        ║     M A G V A U L T      archive system for camera media mags                                    ║ocal staging; previous  │
║ g l h s: later phases  ║                                                                                                  ║                        │
║                        ║  Version    0.1.0, built from commit 827ecb7 of 2026-12-21                                       ║                        │
║ ↑↓ move   Enter open   ║  Copyright  © 2026 Painted Dog TV (Pty) Ltd                                                      ║                        │
║ y sync   r refresh     ║  Licence    Apache License 2.0, the LICENSE file in the source                                   ║ject P-Close            │
║ d details   F1 help    ║  Source     https://github.com/odofad/magvault                                                   ║                        │
║ q quit                 ║  Family     MagPlay (player), Vitalstatistix (machine health), MagStudio (rules, backups)        ║aasai-Mara VG20: frame  │
║                        ║                                                                                                  ║                        │
║                        ║  Built from 163 Rust crates (every one by name: magvault about):                                 ║                        │
║                        ║    103  Apache-2.0 OR MIT                                                                        ║d (--force, or confirmed│
║                        ║     47  MIT                                                                                      ║                        │
║                        ║      2  Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT                                      ║                        │
║                        ║     11  under other open licences                                                                ║ocal staging; previous  │
║                        ║                                                                                                  ║                        │
║                        ║  SQLite (public domain) is linked from the system. Runs, not included:                           ║                        │
║                        ║    rsync and rrsync             GPL-3.0           FFmpeg and ffprobe           GPL-2.0+ (Ubuntu) ║                        │
║                        ║    OpenZFS (zpool, zfs)         CDDL-1.0          OpenSSH (ssh, ssh-keygen)    BSD               ║                        │
║                        ║    smartmontools (smartctl)     GPL-2.0           util-linux (lsblk, findmnt)  GPL-2.0           ║                        │
║                        ║    sudo                         ISC               git (at build time only)     GPL-2.0           ║                        │
║                        ║                                                                                                  ║                        │
║                        ║  any key closes                                                                                  ║                        │
║                        ╚══════════════════════════════════════════════════════════════════════════════════════════════════╝                        │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
║                            ║│                                                                                                                      │
╚════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ↑↓ Enter open · i ingest · y sync · r refresh · d details · h server dashboard · s settings · F1 help · q quit
```

## Screens not shown, and why

- **Clean (client):** `c` in Ingest needs a USB field set row in Targets; claude_vm has no USB drive, so only its notice opens.
- **Prepare USB, later steps (client):** confirm, password and done need a USB drive.
- **SMART panel (Zmag pool health, `m`):** needs the `magvault` sudo password; the popup was closed with Esc (sudo test, Wednesday 23 December).
- **Zmag forget popup, eject confirm:** forget needs a zmag that is not plugged in; `x` eject goes straight to the sudo popup (closed with Esc).
- **Zmag snapshots with snapshots, recycle bin with mags, new zmag with drives, a DEGRADED pool:** serval has no snapshot, no evicted mag and no raw drive within the test's bounds, and making them would change data (or need sudo).
- **Key module, a generated key shown:** not opened, to keep private keys out of the captures.
- **Library and Logging states that change data** (a hot & cold mag, a cold export, Logging's mark-complete refusal): not reached without changing data.

The full list of states, captured and not, is in the run's `index.md` (`docs/tests/assets/phase5-close-serval-827ecb7-20261221/index.md` on the run's branch).
