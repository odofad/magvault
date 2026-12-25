# Logging module mockup (ratatui)

> **Mockup only.** Design reference for the Logging module as D39 changes it (Phase 8). There is no code for this yet.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs and all sample values are placeholders.

Behaviour source of truth is `PLAN.md`: D39 (the absolutes), D41 (the client dumps and logs), D42 (logging requests v2, lists for clients), D56 (MagPlay), D31 (imports), D8 (shared keys), D9 (clip numbers, Complete), and `docs/magplay-answers.md` (Q10 keys, Q11 to Q13, Q15, H2 to H5).

This replaces the Phase 3 mockup (free tags, in-terminal video area, director / producer). D39 says the key map is settled on this mockup before it is built. The key map below is still a draft: see Open points.

Canvas: https://claude.ai/artifact/6RcSwxPebAGJk9UQBfy2jM

## What changed from the Phase 3 mockup

- No video area in the terminal. MagPlay plays the selected clip in its own window beside the terminal. The Player pane only shows state.
- Fields are D39's: Type, Shot, People, Animals, Location, Description, Rating, Slow motion, Notes. Tags, Content, Behaviour and Director / Producer are gone.
- Mag facts (date, location, camera, primary project, camera operator) sit in their own pane. They are set at ingest.
- Clips show their readable name once logged (D25, D39), `Clip_NNN` before.
- Mags show their display name (D2), the logged count and the claim (D41).
- Carry-forward, marking several clips, the Complete offer, claims, the outbox and the import preview are drawn.

## Client, carry-forward, 150x42

Clip 005 is selected and not logged. The grey values are the previous clip's Type, Shot and Animals. `Enter` accepts them and moves to the next unlogged clip.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  yours ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  yours until 16:40 · renewed every 15 minutes while the mag is open                    │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged │
│                                                    ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted                               │
│ • yours   × claimed by another logger              ││                                                                                              │
│                                                    ││ Type *        Wildlife                                                                       │
│ Enter open and claim · u release · c complete      ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide + Pan   s movements: Zoom Pan Tilt Tracking Handheld Aerial               │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       Lion   a picker · needed for Wildlife                                          │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana_Pools  the mag's · another from the locations list                        │
║▶ ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text                                                            │ │
║  ○ Clip_007                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_008                           ☆☆☆☆☆        ║│ Rating        ☆☆☆☆☆   r then 1-5                                                             │
║  ○ Clip_009                           ☆☆☆☆☆        ║│ Slow motion   [ ] automatic · recorded 25 fps, playback 25 fps · the logger can correct it   │
║  ○ Clip_010                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_011                           ☆☆☆☆☆        ║│ Notes         ┌────────────────────────────────────────────────────────────────────────────┐ │
║                                                    ║│ x add         │ 27/11/2026 18:02  field-1  Ranger in clip 011 is not on the people list    │ │
║                                                    ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║                                                    ║│                                                                                              │
║                                                    ║│ Grey = suggested from clip 004. Enter accepts and goes to the next unlogged clip.            │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│ saved ✓ on field exit · Ctrl+Z undoes the field                                              │
║                                                    ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                                    ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:41 · audio lr CH1 CH2 · 8 channels        │
║ 4 of 11 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Client, carry-forward, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  yours until 16:40 · renews while the mag is open                │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged │
│ • yours   × claimed by another logger      ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted         │
│ Enter open+claim · u release · c complete  ││ Type *        Wildlife                                                 │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide + Pan   s movements                                 │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       Lion   a · for Wildlife                                  │
║▶ ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana_Pools  the mag's                                    │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text                                      │ │
║  ○ Clip_008                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_009                       ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║                                            ║│ x add         │ 27/11 18:02 field-1  Ranger in clip 011 not on list  │ │
║                                            ║│               └──────────────────────────────────────────────────────┘ │
║                                            ║│ Grey = suggested from clip 004 · Enter accepts, then next unlogged     │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│ saved ✓ on field exit · Ctrl+Z undoes the field                        │
║                                            ║└────────────────────────────────────────────────────────────────────────┘
║                                            ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:41 · lr CH1 CH2     │
║ 4 of 11 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s                                │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Animals picker, 150x42

Type and size are set. The Animals picker is open and `wil` is typed. The project's short list comes first, then the catalogue. The search matches common, scientific and alternative names.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  yours ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  yours until 16:40 · renewed every 15 minutes while the mag is open                    │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │╔═ Clip ═══════════════════════════════════════════════════════════════════════════════════════╗
│  2026_11_25_Unassigned_FX6_Mag07        0/9        │║ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged ║
│                                                    │║ Name          Clip_005  → Wildlife_Lion_Wide_005 with an animal                              ║
│ • yours   × claimed by another logger              │║                                                                                              ║
│                                                    │║ Type *        Wildlife                                                                       ║
│ Enter open and claim · u release · c complete      │║ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    ║
└────────────────────────────────────────────────────┘║ Shot *        Wide   s movements: Zoom Pan Tilt Tracking Handheld Aerial                     ║
┌─ Clips ────────────────────────────────────────────┐║ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               ║
│  ✓ Wildlife_Lion_Wide_001             ★★★★☆        │║                                                                                              ║
│  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     │║ People        —   h picker · needed for Interview and Presenter                              ║
│  ✓ Wildlife_Elephant_Wide_003         ★★★★★        │║ Animals       [Lion ×] wil▏   a picker · needed for Wildlife                                 ║
│  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        │║ Location     ╔═ Animals ══════════════════════════════════════════════════════╗              ║
│▶ ○ Clip_005                           ☆☆☆☆☆        │║ Description  ║ wil▏                                                           ║────────────┐ ║
│  ○ Clip_006                           ☆☆☆☆☆        │║              ║ Short list for Lions_At_Home                                   ║            │ ║
│  ○ Clip_007                           ☆☆☆☆☆        │║              ║ ▶ African_Wild_Dog    Lycaon pictus           also: painted dog║────────────┘ ║
│  ○ Clip_008                           ☆☆☆☆☆        │║ Rating       ║ Catalogue                                                      ║              ║
│  ○ Clip_009                           ☆☆☆☆☆        │║ Slow motion  ║   African_Wildcat     Felis lybica                             ║ correct it   ║
│  ○ Clip_010                           ☆☆☆☆☆        │║              ║   Black_Wildebeest    Connochaetes gnou                        ║              ║
│  ○ Clip_011                           ☆☆☆☆☆        │║ Notes        ║   Blue_Wildebeest     Connochaetes taurinus                    ║────────────┐ ║
│                                                    │║ x add        ║ Unsure: pick a broader level, like Antelope (unidentified)     ║ple list    │ ║
│                                                    │║              ║ ↑↓ move · Enter picks · Esc closes                             ║────────────┘ ║
│                                                    │║              ╚════════════════════════════════════════════════════════════════╝              ║
│                                                    │║                                                                                              ║
│                                                    │║                                                                                              ║
│                                                    │║                                                                                              ║
│                                                    │║                                                                                              ║
│                                                    │║                                                                                              ║
│                                                    │║                                                                                              ║
│                                                    │║ saved ✓ on field exit · Ctrl+Z undoes the field                                              ║
│                                                    │╚══════════════════════════════════════════════════════════════════════════════════════════════╝
│                                                    │┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
│                                                    ││ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:12 · audio lr CH1 CH2 · 8 channels        │
│ 4 of 11 logged                                     ││ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
│ n next unlogged · m mark · Shift+↓ marks a run     ││ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
└────────────────────────────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Animals picker, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  yours until 16:40 · renews while the mag is open                │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│╔═ Clip ═════════════════════════════════════════════════════════════════╗
│  2026_11_25_Unassigned_FX6_Mag07       0/9 │║ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged ║
│ • yours   × claimed by another logger      │║ Name          Clip_005  → Wildlife_Lion_Wide_005 with an animal        ║
│ Enter open+claim · u release · c complete  │║ Type *        Wildlife                                                 ║
└────────────────────────────────────────────┘║ i Interview · p Presenter · w Wildlife · b B-roll                      ║
┌─ Clips ────────────────────────────────────┐║ e Establishing · o Voice-over · t BTS                                  ║
│  ✓ Wildlife_Lion_Wide_001         ★★★★☆    │║ Shot *        Wide   s movements                                       ║
│  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM │║ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         ║
│  ✓ Wildlife_Elephant_Wide_003     ★★★★★    │║ People        —   h · for Interview, Presenter                         ║
│  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    │║ Animals       [Lion ×] wil▏   a · for Wildlife                         ║
│▶ ○ Clip_005                       ☆☆☆☆☆    │║ Location     ╔═ Animals ════════════════════════════════════════════╗  ║
│  ○ Clip_006                       ☆☆☆☆☆    │║ Description  ║ wil▏                                                 ║┐ ║
│  ○ Clip_007                       ☆☆☆☆☆    │║              ║ Short list for Lions_At_Home                         ║│ ║
│  ○ Clip_008                       ☆☆☆☆☆    │║              ║ ▶ African_Wild_Dog    Lycaon pictus   painted dog    ║┘ ║
│  ○ Clip_009                       ☆☆☆☆☆    │║ Rating       ║ Catalogue                                            ║  ║
│  ○ Clip_010                       ☆☆☆☆☆    │║ Slow motion  ║   African_Wildcat     Felis lybica                   ║  ║
│  ○ Clip_011                       ☆☆☆☆☆    │║ Notes        ║   Black_Wildebeest    Connochaetes gnou              ║┐ ║
│                                            │║ x add        ║   Blue_Wildebeest     Connochaetes taurinus          ║│ ║
│                                            │║              ║ Unsure: pick a broader level, like Bird              ║┘ ║
│                                            │║              ║ ↑↓ move · Enter picks · Esc closes                   ║  ║
│                                            │║              ╚══════════════════════════════════════════════════════╝  ║
│                                            │║                                                                        ║
│                                            │║ saved ✓ on field exit · Ctrl+Z undoes the field                        ║
│                                            │╚════════════════════════════════════════════════════════════════════════╝
│                                            │┌─ Player ───────────────────────────────────────────────────────────────┐
│                                            ││ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:12 · lr CH1 CH2     │
│ 4 of 11 logged                             ││ Space  j k l play · ←/→ frame · [ ] 5 s                                │
│ n next unlogged · m mark · Shift+↓ run     ││ Fetch as you play · cache 41 of 200 GB                                 │
└────────────────────────────────────────────┘└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Several clips at once, 150x42

Clips 006 to 009 are marked. `b` and `2` were pressed once and applied to all four. Each is now logged as `Broll_Wide_NNN`.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                  client logger-ws1 · online · 1 change waiting · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    8/11  yours ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  yours until 16:40 · renewed every 15 minutes while the mag is open                    │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ 4 clips marked · 006 to 009                                                         ◆ marked │
│                                                    ││ Name          Broll_Wide_006 … Broll_Wide_009                                                │
│ • yours   × claimed by another logger              ││                                                                                              │
│                                                    ││ Type *        B-roll                                                                         │
│ Enter open and claim · u release · c complete      ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide   s movements: Zoom Pan Tilt Tracking Handheld Aerial                     │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana_Pools  the mag's · another from the locations list                        │
║  ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║ ◆✓ Broll_Wide_006                     ☆☆☆☆☆        ║│               │ (differs per clip)                                                         │ │
║ ◆✓ Broll_Wide_007                     ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║ ◆✓ Broll_Wide_008                     ☆☆☆☆☆        ║│ Rating        ☆☆☆☆☆   r then 1-5                                                             │
║▶◆✓ Broll_Wide_009                     ☆☆☆☆☆        ║│ Slow motion   [ ] automatic · recorded 25 fps, playback 25 fps · the logger can correct it   │
║  ○ Clip_010                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_011                           ☆☆☆☆☆        ║│ Notes         ┌────────────────────────────────────────────────────────────────────────────┐ │
║                                                    ║│ x add         │ 27/11/2026 18:02  field-1  Ranger in clip 011 is not on the people list    │ │
║                                                    ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║                                                    ║│                                                                                              │
║                                                    ║│ The next value applies to all 4 marked clips. So far: Type B-roll, Shot Wide. m unmarks.     │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│ saved ✓ on field exit · Ctrl+Z undoes the field                                              │
║                                                    ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                                    ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:09 · audio lr CH1 CH2 · 8 channels        │
║ 8 of 11 logged · 4 marked                          ║│ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Several clips at once, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                        online · 1 change waiting · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   8/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  yours until 16:40 · renews while the mag is open                │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ 4 clips marked · 006 to 009                                   ◆ marked │
│ • yours   × claimed by another logger      ││ Name          Broll_Wide_006 … Broll_Wide_009                          │
│ Enter open+claim · u release · c complete  ││ Type *        B-roll                                                   │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide   s movements                                       │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       —   a · for Wildlife                                     │
║  ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana_Pools  the mag's                                    │
║ ◆✓ Broll_Wide_006                 ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║ ◆✓ Broll_Wide_007                 ☆☆☆☆☆    ║│               │ (differs per clip)                                   │ │
║ ◆✓ Broll_Wide_008                 ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║▶◆✓ Broll_Wide_009                 ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║                                            ║│ x add         │ 27/11 18:02 field-1  Ranger in clip 011 not on list  │ │
║                                            ║│               └──────────────────────────────────────────────────────┘ │
║                                            ║│ Next value applies to all 4 marked clips · m unmarks                   │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│ saved ✓ on field exit · Ctrl+Z undoes the field                        │
║                                            ║└────────────────────────────────────────────────────────────────────────┘
║                                            ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:09 · lr CH1 CH2     │
║ 8 of 11 logged · 4 marked                  ║│ Space  j k l play · ←/→ frame · [ ] 5 s                                │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Complete offer, 150x42

The last clip is logged, so the screen offers Complete. Complete is a manual sign-off and ends the claim.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   11/11  yours ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  yours until 16:40 · ends when the mag is Complete                                     │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 011 · A001C011_261127XY.MXF · 00:01:52 · 25 fps                                ✓ logged │
│                                                    ││ Name          Interview_John-Smith_Tight_011                                                 │
│ • yours   × claimed by another logger              ││                                                                                              │
│                                                    ││ Type *        Interview                                                                      │
│ Enter open and claim · u release · c complete      ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Tight   s movements: Zoom Pan Tilt Tracking Handheld Aerial                    │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        [John Smith ×]   h picker · needed for Interview and Presenter                 │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆    ╔═ Complete ═══════════════════════════════════════╗ from the locations list                        │
║  ✓ Wildlife_Lion_Wide_005             ☆☆☆☆☆    ║ All 11 clips are logged.                         ║──────────────────────────────────────────────┐ │
║  ✓ Broll_Wide_006                     ☆☆☆☆☆    ║ Mark this mag Complete?                          ║                                              │ │
║  ✓ Broll_Wide_007                     ☆☆☆☆☆    ║ It is a manual sign-off. It ends your claim.     ║──────────────────────────────────────────────┘ │
║  ✓ Broll_Wide_008                     ☆☆☆☆☆    ║                                                  ║                                                │
║  ✓ Broll_Wide_009                     ☆☆☆☆☆    ║  Enter  Complete     Esc  Not yet                ║, playback 25 fps · the logger can correct it   │
║  ✓ Establishing_Mana-Pools_Wide_010   ★★★★☆    ║ Later: c completes, v undoes.                    ║                                                │
║▶ ✓ Interview_John-Smith_Tight_011     ★★★☆☆    ╚══════════════════════════════════════════════════╝──────────────────────────────────────────────┐ │
║                                                    ║│ x add         │ 27/11/2026 18:02  field-1  Ranger in clip 011 is not on the people list    │ │
║                                                    ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│ saved ✓ on field exit · Ctrl+Z undoes the field                                              │
║                                                    ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                                    ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:01:52 · audio lr CH1 CH2 · 8 channels        │
║ 11 of 11 logged                                    ║│ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Complete offer, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03  11/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  yours until 16:40 · ends when the mag is Complete               │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 011 · A001C011_261127XY.MXF · 00:01:52 · 25 fps          ✓ logged │
│ • yours   × claimed by another logger      ││ Name          Interview_John-Smith_Tight_011                           │
│ Enter open+claim · u release · c complete  ││ Type *        Interview                                                │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Tight   s movements                                      │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003   ╔═ Complete ═══════════════════════════════════════╗ Interview, Presenter            │
║  ✓ Wildlife_Lion_Wide_004       ║ All 11 clips are logged.                         ║                                 │
║  ✓ Wildlife_Lion_Wide_005       ║ Mark this mag Complete?                          ║                                 │
║  ✓ Broll_Wide_006               ║ It is a manual sign-off. It ends your claim.     ║───────────────────────────────┐ │
║  ✓ Broll_Wide_007               ║                                                  ║patrol                         │ │
║  ✓ Broll_Wide_008               ║  Enter  Complete     Esc  Not yet                ║───────────────────────────────┘ │
║  ✓ Broll_Wide_009               ║ Later: c completes, v undoes.                    ║                                 │
║  ✓ Establishing_Mana-Pools_Wide_╚══════════════════════════════════════════════════╝ecorded and played               │
║▶ ✓ Interview_John-Smith_Tight_011 ★★★☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║                                            ║│ x add         │ 27/11 18:02 field-1  Ranger in clip 011 not on list  │ │
║                                            ║│               └──────────────────────────────────────────────────────┘ │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│ saved ✓ on field exit · Ctrl+Z undoes the field                        │
║                                            ║└────────────────────────────────────────────────────────────────────────┘
║                                            ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:01:52 · lr CH1 CH2     │
║ 11 of 11 logged                            ║│ Space  j k l play · ←/→ frame · [ ] 5 s                                │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Claimed by another logger, 150x42

The selected mag is claimed by another logger. Its fields are read only. Notes can still be added.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                                             client logger-ws1 · online
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera A7III · Primary project Lions_At_Home         │
│ •2026_11_27_Lions_At_Home_FX6_Mag03    4/11  yours ││ Camera operator Naledi Dube · once per mag, set at ingest · the logger can correct it        │
│▶×2026_11_27_Lions_At_Home_A7III_Mag04  0/38  ws2   ││ Claim  logger-ws2 until 15:10 · this mag is read only for you                                │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                                        ○ not logged │
│                                                    ││ Name          Clip_001                                                                       │
│ • yours   × claimed by another logger              ││                                                                                              │
│                                                    ││ Type *        —                                                                              │
│ Enter open and claim · u release · c complete      ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        —   s movements: Zoom Pan Tilt Tracking Handheld Aerial                        │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║▶ ○ Clip_001                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_002                           ☆☆☆☆☆        ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ○ Clip_003                           ☆☆☆☆☆        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ○ Clip_004                           ☆☆☆☆☆        ║│ Location      Mana_Pools  the mag's · another from the locations list                        │
║  ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text                                                            │ │
║  ○ Clip_007                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_008                           ☆☆☆☆☆        ║│ Rating        ☆☆☆☆☆   r then 1-5                                                             │
║  ○ Clip_009                           ☆☆☆☆☆        ║│ Slow motion   [ ] automatic · recorded 25 fps, playback 25 fps · the logger can correct it   │
║  ○ Clip_010                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_011                           ☆☆☆☆☆        ║│ Notes         ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_012                           ☆☆☆☆☆        ║│ x add         │ (none)                                                                     │ │
║  ○ Clip_013                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_014                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_015                           ☆☆☆☆☆        ║│ Claimed by logger-ws2 until 15:10. Fields are read only. Notes can still be added (x).       │
║  ○ Clip_016                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_017                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_018                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_019                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_020                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_021                           ☆☆☆☆☆        ║│ read only                                                                                    │
║  ○ Clip_022                           ☆☆☆☆☆        ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                          ↓ 16 more ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:15 · audio lr CH1 CH2 · 8 channels        │
║ 0 of 38 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Claimed by another logger, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                               client logger-ws1 · online
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · A7III · project Lions_At_Home                │
│ •2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Naledi Dube · the logger can correct it                │
│▶×2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  logger-ws2 until 15:10 · read only for you                      │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                  ○ not logged │
│ • yours   × claimed by another logger      ││ Name          Clip_001                                                 │
│ Enter open+claim · u release · c complete  ││ Type *        —                                                        │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║▶ ○ Clip_001                       ☆☆☆☆☆    ║│ Shot *        —   s movements                                          │
║  ○ Clip_002                       ☆☆☆☆☆    ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ○ Clip_003                       ☆☆☆☆☆    ║│ People        —   h · for Interview, Presenter                         │
║  ○ Clip_004                       ☆☆☆☆☆    ║│ Animals       —   a · for Wildlife                                     │
║  ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana_Pools  the mag's                                    │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text                                      │ │
║  ○ Clip_008                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_009                       ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_012                       ☆☆☆☆☆    ║│ x add         │ (none)                                               │ │
║  ○ Clip_013                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_014                       ☆☆☆☆☆    ║│ Claimed by logger-ws2 until 15:10 · read only · x adds a note          │
║  ○ Clip_015                       ☆☆☆☆☆    ║│                                                                        │
║  ○ Clip_016                       ☆☆☆☆☆    ║│                                                                        │
║  ○ Clip_017                       ☆☆☆☆☆    ║│ read only                                                              │
║  ○ Clip_018                       ☆☆☆☆☆    ║└────────────────────────────────────────────────────────────────────────┘
║                                  ↓ 20 more ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:15 · lr CH1 CH2     │
║ 0 of 38 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s                                │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Client offline, 150x42

The client reads its catalogue copy and plays from the proxy cache. Changes wait in the outbox. The claim cannot be renewed until the client reconnects.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                              client logger-ws1 · offline since 13:52 · 6 changes waiting
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  yours ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  yours until 16:40 · cannot be renewed offline · lists and catalogue copy from 13:50   │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged │
│                                                    ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted                               │
│ • yours   × claimed by another logger              ││                                                                                              │
│                                                    ││ Type *        Wildlife                                                                       │
│ Enter open and claim · u release · c complete      ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide + Pan   s movements: Zoom Pan Tilt Tracking Handheld Aerial               │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       Lion   a picker · needed for Wildlife                                          │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana_Pools  the mag's · another from the locations list                        │
║▶ ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text                                                            │ │
║  ○ Clip_007                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_008                           ☆☆☆☆☆        ║│ Rating        ☆☆☆☆☆   r then 1-5                                                             │
║  ○ Clip_009                           ☆☆☆☆☆        ║│ Slow motion   [ ] automatic · recorded 25 fps, playback 25 fps · the logger can correct it   │
║  ○ Clip_010                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_011                           ☆☆☆☆☆        ║│ Notes         ┌────────────────────────────────────────────────────────────────────────────┐ │
║                                                    ║│ x add         │ 27/11/2026 18:02  field-1  Ranger in clip 011 is not on the people list    │ │
║                                                    ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║                                                    ║│                                                                                              │
║                                                    ║│ Grey = suggested from clip 004. Enter accepts and goes to the next unlogged clip.            │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│                                                                                              │
║                                                    ║│ saved ✓ in the outbox · sent through the gate when connected                                 │
║                                                    ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                                    ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:41 · audio lr CH1 CH2 · 8 channels        │
║ 4 of 11 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · the same keys work in the player window            │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch whole mag · cache 41 of 200 GB · proxies play from the cache                           │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Client offline, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                    offline since 13:52 · 6 changes waiting
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  yours until 16:40 · cannot renew offline · copy from 13:50      │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged │
│ • yours   × claimed by another logger      ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted         │
│ Enter open+claim · u release · c complete  ││ Type *        Wildlife                                                 │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide + Pan   s movements                                 │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       Lion   a · for Wildlife                                  │
║▶ ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana_Pools  the mag's                                    │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text                                      │ │
║  ○ Clip_008                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_009                       ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║                                            ║│ x add         │ 27/11 18:02 field-1  Ranger in clip 011 not on list  │ │
║                                            ║│               └──────────────────────────────────────────────────────┘ │
║                                            ║│ Grey = suggested from clip 004 · Enter accepts, then next unlogged     │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│ saved ✓ in the outbox · sent when connected                            │
║                                            ║└────────────────────────────────────────────────────────────────────────┘
║                                            ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:41 · lr CH1 CH2     │
║ 4 of 11 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s                                │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch whole mag · cache 41 of 200 GB · proxies play from the cache     │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Server, import preview, 150x42

The server has no display, so there is no player. The mag has an import file. The preview shows what would be added, the minimum confidence and the items left out.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                                               server · admin · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged claim ││ Date 27/11/2026 · Location Mana_Pools · Camera A7III · Primary project Lions_At_Home         │
│  2026_11_27_Lions_At_Home_FX6_Mag03    4/11        ││ Camera operator Naledi Dube · once per mag, set at ingest · the logger can correct it        │
│▶ 2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Claim  none                                                                                  │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                                        ○ not logged │
│                                                    ││ Name          Clip_001                                                                       │
│                                                    ││                                                                                              │
│ Import: speciesnet · 143 values for 37 items       ││ Type *        —                                                                              │
│ Enter open and cl╔═ Import: speciesnet · 2026_11_27_Lions_At_Home_A7III_Mag04 ══════════════════════════════════════════════════╗e-over · t BTS    │
└──────────────────║ 143 values for 37 items · created 27/11/2026 21:04                                                           ║                  │
╔═ Clips ══════════║ Minimum confidence  0.80    96 values would be added to 31 items                                             ║                  │
║▶ ○ Clip_001      ║                                                                                                              ║                  │
║  ○ Clip_002      ║       item      camera file   would add (animal)                         confidence                          ║                  │
║  ○ Clip_003      ║ ▶ [x] Clip_001  C0001.MP4     Lion                                       0.97                                ║                  │
║  ○ Clip_004      ║   [x] Clip_002  C0002.MP4     Lion, Spotted_Hyena                        0.91  0.84                          ║                  │
║  ○ Clip_005      ║   [ ] Clip_003  C0003.MP4     Impala                                     0.88        left out                ║────────────────┐ │
║  ○ Clip_006      ║   [x] Clip_004  C0004.MP4     Impala, Plains_Zebra                       0.93  0.90                          ║                │ │
║  ○ Clip_007      ║   [x] Clip_005  C0005.MP4     African_Elephant                           0.99                                ║────────────────┘ │
║  ○ Clip_008      ║   [x] Clip_006  C0006.MP4     (nothing over 0.80)                                                            ║                  │
║  ○ Clip_009      ║   [x] Clip_007  C0007.MP4     Lion                                       0.95                                ║ can correct it   │
║  ○ Clip_010      ║   [x] Clip_008  C0008.MP4     Bird                                       0.82                                ║                  │
║  ○ Clip_011      ║                                                                                                              ║────────────────┐ │
║  ○ Clip_012      ║                                                                                                              ║                │ │
║  ○ Clip_013      ║    ↓ 27 more items                                                                                           ║────────────────┘ │
║  ○ Clip_014      ║                                                                                                              ║                  │
║  ○ Clip_015      ║ Values are only added. Nothing a person logged is replaced or removed. Apply is all or nothing.              ║                  │
║  ○ Clip_016      ║ ↑↓ item · Space leave out / put back · + - confidence · Enter apply · Esc close                              ║                  │
║  ○ Clip_017      ╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════╝                  │
║  ○ Clip_018                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_019                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_020                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_021                           ☆☆☆☆☆        ║│ saved ✓ on field exit · Ctrl+Z undoes the field                                              │
║  ○ Clip_022                           ☆☆☆☆☆        ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                          ↓ 16 more ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  no player: no display                                                               │
║ 0 of 38 logged                                     ║│ Logging works without the player. Loggers use a client workstation with MagPlay.             │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│                                                                                              │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · x note · m mark · n next · c complete · F1 help · Esc dashboard
```

## Server, import preview, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                 server · admin · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana_Pools · A7III · project Lions_At_Home                │
│  2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Naledi Dube · the logger can correct it                │
│▶ 2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Claim  none                                                            │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                  ○ not logged │
│ Import: speciesnet · 143 values, 37 items  ││ Name          Clip_001                                                 │
│ Enter op╔═ Import: speciesnet · 2026_11_27_Lions_At_Home_A7III_Mag04 ══════════════════════════════════════╗         │
└─────────║ 143 values for 37 items · created 27/11/2026 21:04                                               ║         │
╔═ Clips ═║ Minimum confidence  0.80    96 values would be added to 31 items                                 ║         │
║▶ ○ Clip_║                                                                                                  ║         │
║  ○ Clip_║       item      camera file   would add (animal)                         confidence              ║         │
║  ○ Clip_║ ▶ [x] Clip_001  C0001.MP4     Lion                                       0.97                    ║         │
║  ○ Clip_║   [x] Clip_002  C0002.MP4     Lion, Spotted_Hyena                        0.91  0.84              ║         │
║  ○ Clip_║   [ ] Clip_003  C0003.MP4     Impala                                     0.88        left out    ║         │
║  ○ Clip_║   [x] Clip_004  C0004.MP4     Impala, Plains_Zebra                       0.93  0.90              ║───────┐ │
║  ○ Clip_║   [x] Clip_005  C0005.MP4     African_Elephant                           0.99                    ║       │ │
║  ○ Clip_║   [x] Clip_006  C0006.MP4     (nothing over 0.80)                                                ║───────┘ │
║  ○ Clip_║   [x] Clip_007  C0007.MP4     Lion                                       0.95                    ║         │
║  ○ Clip_║   [x] Clip_008  C0008.MP4     Bird                                       0.82                    ║         │
║  ○ Clip_║    ↓ 29 more items                                                                               ║───────┐ │
║  ○ Clip_║                                                                                                  ║       │ │
║  ○ Clip_║ Values are only added. Nothing a person logged is replaced or removed. Apply is all or nothing.  ║───────┘ │
║  ○ Clip_║ ↑↓ item · Space leave out / put back · + - confidence · Enter apply · Esc close                  ║         │
║  ○ Clip_╚══════════════════════════════════════════════════════════════════════════════════════════════════╝         │
║  ○ Clip_016                       ☆☆☆☆☆    ║│                                                                        │
║  ○ Clip_017                       ☆☆☆☆☆    ║│ saved ✓ on field exit · Ctrl+Z undoes the field                        │
║  ○ Clip_018                       ☆☆☆☆☆    ║└────────────────────────────────────────────────────────────────────────┘
║                                  ↓ 20 more ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  no player: no display                                         │
║ 0 of 38 logged                             ║│ Logging works without the player.                                      │
║ n next unlogged · m mark · Shift+↓ run     ║│                                                                        │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · ↑↓ · Enter accept · ipwbeot type · 1-5 size · s a h pick · r rate · m mark · n next · c done · F1 help · Esc back
```

## Panes

| Pane | Notes |
|------|-------|
| Mags | Display name (D2), logged count, done mark, claim. `•` is your claim, `×` is another logger's. On the server a mag with an import file says so. |
| Clips | Clips of the selected mag: logged marker, name, rating, `SM` for slow motion, `◆` for a marked clip. No filter. |
| Mag | The mag-level facts every clip inherits, and the claim line. |
| Clip | The clip fields. The first line is the clip number, the camera file name, the length and the frame rate. |
| Player | MagPlay's state only: proxy state, paused or playing, position, the audio choice, the fetch setting and the cache. |

Panes carry no numbers. D8 gives `1` to `9` to numbered panes, and D39 gives the digits to the shot size.

## Fields (D39)

| Field | Required | Widget |
|-------|----------|--------|
| Type | yes, one | One key per value: `i` Interview, `p` Presenter, `w` Wildlife, `b` B-roll, `e` Establishing, `o` Voice-over, `t` BTS |
| Shot | yes: one size, any movements | Size on `1` to `5`. Movements on a picker. Shown as one field: `Tight + Zoom` |
| People | for Interview and Presenter | Picker on the people list. Chips with `×`. Order kept. |
| Animals | for Wildlife | Picker on the species catalogue, the project's short list first. Chips with `×`. Order kept. |
| Location | no | Empty means the mag's location. Otherwise a picker on the locations list. |
| Description | no | Bordered text box. |
| Rating | no | `r` then a digit. |
| Slow motion | automatic | Worked out from the frame rates. The logger can correct it. |
| Notes | no | A list. Notes are only added (D41, D42). No claim is needed. |

A clip is logged when it has its Type, a size and the subject its Type needs. The Name line shows the name the clip will get.

## Keys

From D39 and `docs/magplay-answers.md` Q10 (the draft):

| Key | Action |
|-----|--------|
| `i` `p` `w` `b` `e` `o` `t` | Set the Type |
| `1` to `5` | Set the shot size, Extreme wide to Extreme close |
| `r` then `1` to `5` | Set the rating |
| `Enter` | Accept the carried-forward values and move to the next unlogged clip |
| `n` | Next unlogged clip |
| `m` | Mark or unmark a clip |
| `Shift+↓` | Mark a run |
| `Space`, `j` `k` `l` | Play and pause, playback |
| `←` / `→` | Frame step |
| `[` / `]` | 5 seconds back / forward |
| `c` / `v` | Complete / undo Complete (D9) |
| `Ctrl+Z` | Undo the current field |
| `Tab` / `Shift+Tab`, `↑↓`, `F1`, `Esc` | Shared keys |

Proposals of this mockup, not in the plan:

| Key | Action |
|-----|--------|
| `s` | Open the movements picker |
| `a` | Open the Animals picker |
| `h` | Open the People picker |
| `x` | Add a note |
| `Enter` on a mag | Open the mag and claim it |
| `u` | Release your claim |
| `Space`, `+` `-`, `Enter`, `Esc` in the import preview | Leave an item out or put it back, change the minimum confidence, apply, close |

Location, Description, the slow-motion correction and the camera operator correction have no key of their own. They are reached with `Tab` to the pane, `↑↓` and `Enter`.

## Player line states

| State | Text |
|-------|------|
| Proxy in the cache | `● proxy ready` |
| No player (missing binary, no display, no GPU) | `no player: <why>` (Q15, H4) |
| Player draws on the CPU | a note that it may stutter (H4) |
| More than 16 audio channels | `16 of 24 channels` (H1) |
| Proxy fails to decode | a note on the clip, the proxy is fetched again, then reported to serve if it fails again (D56) |

Only the first two are drawn.

## Behaviour notes

- The player follows the selection. A clip opens paused on its first frame. Magvault keeps no player position.
- Carry-forward shows the previous clip's Type, Shot, People and Animals in grey.
- With clips marked, the next value set applies to all of them. One request carries several items (D42).
- Complete is offered when the last clip is logged. It is allowed only when every clip is logged.
- A claim is a lease (default 4 hours), renewed every 15 minutes while the mag is open and the client is connected. Serve applies clip changes only from the holder.
- Offline, the client shows its catalogue copy with its own pending changes over it. Changes go through the gate when it reconnects.
- Imports are applied on the server only. Values are only added. Apply is all or nothing.
- Autosave on field exit, as before.

## Open points

These are the owner's to decide.

1. **D8 against D39.** D8 gives `Space` to Mark, `1` to `9` to numbered panes, `[` `]` to tabs and `←` `→` to panes. D39 gives them to play, shot size, 5 seconds and frame step. The mockup follows D39 and marks with `m` (Q10). D8 says a test fails when a screen gives a shared key another meaning.
2. **`j` `k` `l`.** D39 writes `J`/`K`/`L`. `docs/magplay-answers.md` writes them lower-case. Drawn lower-case.
3. **The proposed letters** in the second key table.
4. **Revert.** "Logging screen behaviour" keeps a revert from the mag file backup. The old mockup used `v`, which D9 gives to undo Complete. No revert key is drawn.
5. **Claims.** When the claim is made (on opening a mag, or on the first change) and how it is released. Whether a mag claimed by another logger can be opened and played read only, as drawn.
6. **Marks.** How marks are cleared, and whether they stay after a value is applied. `Esc` is the dashboard.
7. **Imports.** The key that opens the preview (D31 leaves it to D8). Whether D39's "SpeciesNet's suggestions as one-key accepts" is this preview or something on the clip.
8. **Audio channels.** The logger chooses the channels (Q11, H2). No keys for it are in the plan, so none are drawn.
9. **Mag list at 120 columns.** There is no room for the claim column, so the claim is a mark. A project name longer than the sample overflows 36 characters and needs a cut rule.
10. **Mag notes.** `note-add` takes a clip or a mag (D42). Only clip notes are drawn.
11. **Local media.** "Logging module" still says the client logs against local staging and USB backups. D41 has the client log the server's mags from the catalogue copy and the proxy cache. The old "Logging (local)" screens are dropped.
12. **Photos** (D40, Phase 8b) are not drawn.

All sample values (mags, clips, people, species, times, counts) are placeholders.
