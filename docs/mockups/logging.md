# Logging mockup (ratatui)

> **Settled by the owner on 25 December 2026 (PLAN.md D60), to be adjusted once it is on the screen.**
> Built on the server and the clients, with the player (steps 1 to 3 of D60). Where the screen and this file differ, D60 says why (the drawings are from before the usability test of that day); the import comes in step 4.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs and all sample values are placeholders.

Behaviour source of truth is `PLAN.md`: D39 (the absolutes) and D60 (what this mockup settled), D41 (the client dumps and logs), D42 (logging requests v2, lists for clients), D56 (MagPlay), D31 (imports), D8 (shared keys), and `docs/magplay-answers.md` (Q10 keys, Q11 to Q13, Q15, H2 to H5).

Canvas: https://claude.ai/artifact/6RcSwxPebAGJk9UQBfy2jM (its texts are from before the settling; it also draws the movements picker)

## What changed from the Phase 3 mockup

- No video area in the terminal. MagPlay plays the selected clip in its own window beside the terminal. The Player pane only shows state.
- Fields are D39's: Type, Shot, People, Animals, Location, Description, Rating, Slow motion, Notes. Tags, Content, Behaviour and Director / Producer are gone.
- Mag facts (date, location, camera, primary project, camera operator) sit in their own pane. They are set at ingest.
- Clips show their readable name once logged (D25, D39), `Clip_NNN` before.
- Mags show their display name (D2), the logged count and who is logging it (D41).
- Carry-forward, marking several clips, the Complete offer, a mag that another logger is logging, the outbox and the import preview are drawn.

## Client, carry-forward, 150x42

Clip 005 is selected and not logged. The grey values are the previous clip's Type, Shot and Animals. `Enter` accepts them and moves to the next unlogged clip.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  you   ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Being logged by you until 16:40 · renewed every 15 minutes while the mag is open             │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged │
│                                                    ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted                               │
│ • being logged by you   × by another               ││                                                                                              │
│                                                    ││ Type *        Wildlife                                                                       │
│ Enter open · u let it go · c complete              ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide + Pan   s movements: Zoom Pan Tilt Tracking Handheld Aerial               │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       Lion   a picker · needed for Wildlife                                          │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana-Pools  the mag's · g another from the list                                │
║▶ ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text · d                                                        │ │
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
║ 4 of 11 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Client, carry-forward, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by you until 16:40 · renews while the mag is open         │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged │
│ • being logged by you   × by another       ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted         │
│ Enter open · u let it go · c complete      ││ Type *        Wildlife                                                 │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide + Pan   s movements                                 │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       Lion   a · for Wildlife                                  │
║▶ ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana-Pools  the mag's · g another                        │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text · d                                  │ │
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
║ 4 of 11 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Animals picker, 150x42

Type and size are set. The Animals picker is open and `wil` is typed. The project's short list comes first, then the catalogue. The search matches common, scientific and alternative names.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  you   ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Being logged by you until 16:40 · renewed every 15 minutes while the mag is open             │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │╔═ Clip ═══════════════════════════════════════════════════════════════════════════════════════╗
│  2026_11_25_Unassigned_FX6_Mag07        0/9        │║ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged ║
│                                                    │║ Name          Clip_005  → Wildlife_Lion_Wide_005 with an animal                              ║
│ • being logged by you   × by another               │║                                                                                              ║
│                                                    │║ Type *        Wildlife                                                                       ║
│ Enter open · u let it go · c complete              │║ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    ║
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
│ 4 of 11 logged                                     ││ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
│ n next unlogged · m mark · Shift+↓ marks a run     ││ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
└────────────────────────────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Animals picker, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by you until 16:40 · renews while the mag is open         │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│╔═ Clip ═════════════════════════════════════════════════════════════════╗
│  2026_11_25_Unassigned_FX6_Mag07       0/9 │║ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged ║
│ • being logged by you   × by another       │║ Name          Clip_005  → Wildlife_Lion_Wide_005 with an animal        ║
│ Enter open · u let it go · c complete      │║ Type *        Wildlife                                                 ║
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
│ 4 of 11 logged                             ││ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
│ n next unlogged · m mark · Shift+↓ run     ││ Fetch as you play · cache 41 of 200 GB                                 │
└────────────────────────────────────────────┘└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Several clips at once, 150x42

Clips 006 to 009 are marked. `b` and `2` were pressed once and applied to all four. Each is now logged as `Broll_Wide_NNN`.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                  client logger-ws1 · online · 1 change waiting · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    8/11  you   ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Being logged by you until 16:40 · renewed every 15 minutes while the mag is open             │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ 4 clips marked · 006 to 009                                                         ◆ marked │
│                                                    ││ Name          Broll_Wide_006 … Broll_Wide_009                                                │
│ • being logged by you   × by another               ││                                                                                              │
│                                                    ││ Type *        B-roll                                                                         │
│ Enter open · u let it go · c complete              ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide   s movements: Zoom Pan Tilt Tracking Handheld Aerial                     │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana-Pools  the mag's · g another from the list                                │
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
║ 8 of 11 logged · 4 marked                          ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Several clips at once, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                        online · 1 change waiting · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   8/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by you until 16:40 · renews while the mag is open         │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ 4 clips marked · 006 to 009                                   ◆ marked │
│ • being logged by you   × by another       ││ Name          Broll_Wide_006 … Broll_Wide_009                          │
│ Enter open · u let it go · c complete      ││ Type *        B-roll                                                   │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide   s movements                                       │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       —   a · for Wildlife                                     │
║  ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana-Pools  the mag's · g another                        │
║ ◆✓ Broll_Wide_006                 ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║ ◆✓ Broll_Wide_007                 ☆☆☆☆☆    ║│               │ (differs per clip)                                   │ │
║ ◆✓ Broll_Wide_008                 ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║▶◆✓ Broll_Wide_009                 ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║                                            ║│ x add         │ 27/11 18:02 field-1  Ranger in clip 011 not on list  │ │
║                                            ║│               └──────────────────────────────────────────────────────┘ │
║                                            ║│ Next value applies to all 4 marked clips · Esc unmarks                 │
║                                            ║│                                                                        │
║                                            ║│                                                                        │
║                                            ║│ saved ✓ on field exit · Ctrl+Z undoes the field                        │
║                                            ║└────────────────────────────────────────────────────────────────────────┘
║                                            ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:09 · lr CH1 CH2     │
║ 8 of 11 logged · 4 marked                  ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Complete offer, 150x42

The last clip is logged, so the screen offers Complete. Complete is a manual sign-off, and it lets the mag go.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                                                     client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   11/11  you   ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Being logged by you until 16:40 · ends when the mag is Complete                              │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 011 · A001C011_261127XY.MXF · 00:01:52 · 25 fps                                ✓ logged │
│                                                    ││ Name          Interview_John-Smith_Tight_011                                                 │
│ • being logged by you   × by another               ││                                                                                              │
│                                                    ││ Type *        Interview                                                                      │
│ Enter open · u let it go · c complete              ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Tight   s movements: Zoom Pan Tilt Tracking Handheld Aerial                    │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        [John Smith ×]   h picker · needed for Interview and Presenter                 │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆    ╔═ Complete ═══════════════════════════════════════╗ from the locations list                        │
║  ✓ Wildlife_Lion_Wide_005             ☆☆☆☆☆    ║ All 11 clips are logged.                         ║──────────────────────────────────────────────┐ │
║  ✓ Broll_Wide_006                     ☆☆☆☆☆    ║ Mark this mag Complete?                          ║                                              │ │
║  ✓ Broll_Wide_007                     ☆☆☆☆☆    ║ It is a manual sign-off.                         ║──────────────────────────────────────────────┘ │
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
║ 11 of 11 logged                                    ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Complete offer, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                       client logger-ws1 · online · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03  11/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by you until 16:40 · ends when the mag is Complete        │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 011 · A001C011_261127XY.MXF · 00:01:52 · 25 fps          ✓ logged │
│ • being logged by you   × by another       ││ Name          Interview_John-Smith_Tight_011                           │
│ Enter open · u let it go · c complete      ││ Type *        Interview                                                │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Tight   s movements                                      │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003   ╔═ Complete ═══════════════════════════════════════╗ Interview, Presenter            │
║  ✓ Wildlife_Lion_Wide_004       ║ All 11 clips are logged.                         ║                                 │
║  ✓ Wildlife_Lion_Wide_005       ║ Mark this mag Complete?                          ║                                 │
║  ✓ Broll_Wide_006               ║ It is a manual sign-off.                         ║───────────────────────────────┐ │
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
║ 11 of 11 logged                            ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Being logged by another, 150x42

Another logger is logging the selected mag. Its fields are read only. Notes can still be added.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                                             client logger-ws1 · online
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera A7III · Primary project Lions_At_Home         │
│ •2026_11_27_Lions_At_Home_FX6_Mag03    4/11  you   ││ Camera operator Naledi Dube · once per mag, set at ingest · the logger can correct it        │
│▶×2026_11_27_Lions_At_Home_A7III_Mag04  0/38  ws2   ││ Being logged by logger-ws2 until 15:10 · read only until then                                │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                                        ○ not logged │
│                                                    ││ Name          Clip_001                                                                       │
│ • being logged by you   × by another               ││                                                                                              │
│                                                    ││ Type *        —                                                                              │
│ Enter open · u let it go · c complete              ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        —   s movements: Zoom Pan Tilt Tracking Handheld Aerial                        │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║▶ ○ Clip_001                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_002                           ☆☆☆☆☆        ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ○ Clip_003                           ☆☆☆☆☆        ║│ Animals       —   a picker · needed for Wildlife                                             │
║  ○ Clip_004                           ☆☆☆☆☆        ║│ Location      Mana-Pools  the mag's · g another from the list                                │
║  ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text · d                                                        │ │
║  ○ Clip_007                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_008                           ☆☆☆☆☆        ║│ Rating        ☆☆☆☆☆   r then 1-5                                                             │
║  ○ Clip_009                           ☆☆☆☆☆        ║│ Slow motion   [ ] automatic · recorded 25 fps, playback 25 fps · the logger can correct it   │
║  ○ Clip_010                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_011                           ☆☆☆☆☆        ║│ Notes         ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_012                           ☆☆☆☆☆        ║│ x add         │ (none)                                                                     │ │
║  ○ Clip_013                           ☆☆☆☆☆        ║│               └────────────────────────────────────────────────────────────────────────────┘ │
║  ○ Clip_014                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_015                           ☆☆☆☆☆        ║│ Being logged by logger-ws2 until 15:10. Fields are read only. Notes can still be added (x).  │
║  ○ Clip_016                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_017                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_018                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_019                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_020                           ☆☆☆☆☆        ║│                                                                                              │
║  ○ Clip_021                           ☆☆☆☆☆        ║│ read only                                                                                    │
║  ○ Clip_022                           ☆☆☆☆☆        ║└──────────────────────────────────────────────────────────────────────────────────────────────┘
║                                          ↓ 16 more ║┌─ Player ─────────────────────────────────────────────────────────────────────────────────────┐
║                                                    ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:15 · audio lr CH1 CH2 · 8 channels        │
║ 0 of 38 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch as you play · cache 41 of 200 GB · the player window sits beside this terminal         │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Being logged by another, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                               client logger-ws1 · online
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · A7III · project Lions_At_Home                │
│ •2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Naledi Dube · the logger can correct it                │
│▶×2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by logger-ws2 until 15:10 · read only                     │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                  ○ not logged │
│ • being logged by you   × by another       ││ Name          Clip_001                                                 │
│ Enter open · u let it go · c complete      ││ Type *        —                                                        │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║▶ ○ Clip_001                       ☆☆☆☆☆    ║│ Shot *        —   s movements                                          │
║  ○ Clip_002                       ☆☆☆☆☆    ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ○ Clip_003                       ☆☆☆☆☆    ║│ People        —   h · for Interview, Presenter                         │
║  ○ Clip_004                       ☆☆☆☆☆    ║│ Animals       —   a · for Wildlife                                     │
║  ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana-Pools  the mag's · g another                        │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text · d                                  │ │
║  ○ Clip_008                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_009                       ☆☆☆☆☆    ║│ Rating        ☆☆☆☆☆   r then 1-5                                       │
║  ○ Clip_010                       ☆☆☆☆☆    ║│ Slow motion   [ ] automatic · 25 fps recorded and played               │
║  ○ Clip_011                       ☆☆☆☆☆    ║│ Notes         ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_012                       ☆☆☆☆☆    ║│ x add         │ (none)                                               │ │
║  ○ Clip_013                       ☆☆☆☆☆    ║│               └──────────────────────────────────────────────────────┘ │
║  ○ Clip_014                       ☆☆☆☆☆    ║│ Being logged by logger-ws2 until 15:10 · x adds a note                 │
║  ○ Clip_015                       ☆☆☆☆☆    ║│                                                                        │
║  ○ Clip_016                       ☆☆☆☆☆    ║│                                                                        │
║  ○ Clip_017                       ☆☆☆☆☆    ║│ read only                                                              │
║  ○ Clip_018                       ☆☆☆☆☆    ║└────────────────────────────────────────────────────────────────────────┘
║                                  ↓ 20 more ║┌─ Player ───────────────────────────────────────────────────────────────┐
║                                            ║│ MagPlay  ● proxy ready · paused · 00:00:00 / 00:00:15 · lr CH1 CH2     │
║ 0 of 38 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch as you play · cache 41 of 200 GB                                 │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Client offline, 150x42

The client reads its catalogue copy and plays from the proxy cache. Changes wait in the outbox. The reservation is not renewed until the client reconnects.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                              client logger-ws1 · offline since 13:52 · 6 changes waiting
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera FX6 · Primary project Lions_At_Home           │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03    4/11  you   ││ Camera operator Thabo Nkosi · once per mag, set at ingest · the logger can correct it        │
│  2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Being logged by you until 16:40 · not renewed offline · lists and catalogue copy from 13:50  │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps                            ○ not logged │
│                                                    ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted                               │
│ • being logged by you   × by another               ││                                                                                              │
│                                                    ││ Type *        Wildlife                                                                       │
│ Enter open · u let it go · c complete              ││ i Interview · p Presenter · w Wildlife · b B-roll · e Establishing · o Voice-over · t BTS    │
└────────────────────────────────────────────────────┘│ Shot *        Wide + Pan   s movements: Zoom Pan Tilt Tracking Handheld Aerial               │
╔═ Clips ════════════════════════════════════════════╗│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close                               │
║  ✓ Wildlife_Lion_Wide_001             ★★★★☆        ║│                                                                                              │
║  ✓ Wildlife_Lion_Tight_002            ★★★☆☆ SM     ║│ People        —   h picker · needed for Interview and Presenter                              │
║  ✓ Wildlife_Elephant_Wide_003         ★★★★★        ║│ Animals       Lion   a picker · needed for Wildlife                                          │
║  ✓ Wildlife_Lion_Wide_004             ★★☆☆☆        ║│ Location      Mana-Pools  the mag's · g another from the list                                │
║▶ ○ Clip_005                           ☆☆☆☆☆        ║│ Description   ┌────────────────────────────────────────────────────────────────────────────┐ │
║  ○ Clip_006                           ☆☆☆☆☆        ║│               │ short free text · d                                                        │ │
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
║ 4 of 11 logged                                     ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window  │
║ n next unlogged · m mark · Shift+↓ marks a run     ║│ Fetch whole mag · cache 41 of 200 GB · proxies play from the cache                           │
╚════════════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Client offline, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_FX6_Mag03                    offline since 13:52 · 6 changes waiting
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · FX6 · project Lions_At_Home                  │
│▶•2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Thabo Nkosi · the logger can correct it                │
│  2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Being logged by you until 16:40 · offline · copy from 13:50            │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 005 · A001C005_261127XY.MXF · 00:00:41 · 25 fps      ○ not logged │
│ • being logged by you   × by another       ││ Name          Clip_005  → Wildlife_Lion_Wide_005 when accepted         │
│ Enter open · u let it go · c complete      ││ Type *        Wildlife                                                 │
└────────────────────────────────────────────┘│ i Interview · p Presenter · w Wildlife · b B-roll                      │
╔═ Clips ════════════════════════════════════╗│ e Establishing · o Voice-over · t BTS                                  │
║  ✓ Wildlife_Lion_Wide_001         ★★★★☆    ║│ Shot *        Wide + Pan   s movements                                 │
║  ✓ Wildlife_Lion_Tight_002        ★★★☆☆ SM ║│ 1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close         │
║  ✓ Wildlife_Elephant_Wide_003     ★★★★★    ║│ People        —   h · for Interview, Presenter                         │
║  ✓ Wildlife_Lion_Wide_004         ★★☆☆☆    ║│ Animals       Lion   a · for Wildlife                                  │
║▶ ○ Clip_005                       ☆☆☆☆☆    ║│ Location      Mana-Pools  the mag's · g another                        │
║  ○ Clip_006                       ☆☆☆☆☆    ║│ Description   ┌──────────────────────────────────────────────────────┐ │
║  ○ Clip_007                       ☆☆☆☆☆    ║│               │ short free text · d                                  │ │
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
║ 4 of 11 logged                             ║│ Space  j k l play · ←/→ frame · [ ] 5 s · . sound                      │
║ n next unlogged · m mark · Shift+↓ run     ║│ Fetch whole mag · cache 41 of 200 GB · proxies play from the cache     │
╚════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────┘
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Server, import preview, 150x42

The server has no display, so there is no player. The mag has an import file. The preview shows what would be added, the minimum confidence and the items left out.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                                               server · admin · saved ✓
┌─ Mags ─────────────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by    ││ Date 27/11/2026 · Location Mana-Pools · Camera A7III · Primary project Lions_At_Home         │
│  2026_11_27_Lions_At_Home_FX6_Mag03    4/11        ││ Camera operator Naledi Dube · once per mag, set at ingest · the logger can correct it        │
│▶ 2026_11_27_Lions_At_Home_A7III_Mag04  0/38        ││ Nobody is logging this mag                                                                   │
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓       │└──────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01   12/12✓       │┌─ Clip ───────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9        ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                                        ○ not logged │
│                                                    ││ Name          Clip_001                                                                       │
│                                                    ││                                                                                              │
│ i Import: speciesnet · 143 values for 37 items     ││ Type *        —                                                                              │
│ Enter open · u le╔═ Import: speciesnet · 2026_11_27_Lions_At_Home_A7III_Mag04 ══════════════════════════════════════════════════╗e-over · t BTS    │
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
 Tab pane · ↑↓ move · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc back
```

## Server, import preview, 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                 server · admin · saved ✓
┌─ Mags ─────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────┐
│  mag                                 logged││ 27/11/2026 · Mana-Pools · A7III · project Lions_At_Home                │
│  2026_11_27_Lions_At_Home_FX6_Mag03   4/11 ││ Camera operator Naledi Dube · the logger can correct it                │
│▶ 2026_11_27_Lions_At_Home_A7III_Mag04 0/38 ││ Nobody is logging this mag                                             │
│  2026_11_26_Lions_At_Home_FX6_Mag02  22/22✓│└────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag01  12/12✓│┌─ Clip ─────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07       0/9 ││ Clip 001 · C0001.MP4 · 00:00:15 · 25 fps                  ○ not logged │
│ i Import: speciesnet · 143 values          ││ Name          Clip_001                                                 │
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
 Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc
```

## Panes

| Pane | Notes |
|------|-------|
| Mags | Display name (D2), logged count, done mark, who is logging it. `•` is you, `×` is another logger. On the server a mag with an import file says so. |
| Clips | Clips of the selected mag: logged marker, name, rating, `SM` for slow motion, `◆` for a marked clip. No filter. |
| Mag | The mag-level facts every clip inherits, and who is logging it. |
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
| Notes | no | A list. Notes are only added (D41, D42). Anyone may add one, at any time. |

A clip is logged when it has its Type, a size and the subject its Type needs. The Name line shows the name the clip will get.

## Keys

Every key of this screen is a small letter or a digit; none needs Shift.

| Key | Action |
|-----|--------|
| `i` `p` `w` `b` `e` `o` `t` | Set the Type |
| `1` to `5` | Set the shot size, Extreme wide to Extreme close |
| `s` | Movements |
| `a` `h` `g` | Pick Animals, People, the Location |
| `d` | Description |
| `x` | Add a note |
| `r` then `1` to `5` (`0` clears) | Rating |
| `Enter` | Accept the carried-forward values and move to the next unlogged clip |
| `y` | Accept the animal SpeciesNet suggests for this clip |
| `n` | Next unlogged clip, in the next mag when this one has none |
| `m`, `Shift+↓` | Mark or unmark a clip; mark a run |
| `Space`, `j` `k` `l` | Play and pause, playback |
| `←` / `→` | Frame step |
| `[` / `]` | 5 seconds back / forward |
| `.` | Sound: both channels, CH1 only, CH2 only |
| `c` / `v` | Complete / undo Complete |
| `Ctrl+Z` | Undo the last change in the mag, on every clip it was made on |
| `Esc` | Take the marks away; then to the mag list; then to the dashboard |
| `Tab` / `Shift+Tab`, `↑↓`, `F1` | Shared keys |

In the Mags pane:

| Key | Action |
|-----|--------|
| `Enter` | Open the mag |
| `u` | Let the mag go: others may log it |
| `x` | Add a note to the mag |
| `i` | On the server: the preview of an import for this mag (`Space` leaves an item out, `+` `-` change the minimum confidence, `Enter` applies, `Esc` closes) |

The slow-motion correction and the camera operator have no key: `Tab` to the pane, `↑↓`, `Enter`.

**Only in Logging** `Space` plays (elsewhere it marks), the digits set the shot (elsewhere they jump to a pane), and `[` `]` `←` `→` move in the clip (elsewhere they change tab and pane), and `d` is the description (elsewhere it shows the technical details).

## Player line states

| State | Text |
|-------|------|
| Proxy in the cache | `● proxy ready` |
| No player (missing binary, no display, no GPU) | `no player: <why>` (Q15, H4) |
| Player draws on the CPU | a note that it may stutter (H4) |
| More than 16 audio channels | `16 of 24 channels` (H1) |
| Proxy fails to decode | a note on the clip, the proxy is fetched again, then reported to serve if it fails again (D56) |

Only the first two are drawn. The pane also says when the proxy is still being fetched, when the server has none yet, and when the cache is full.

## Behaviour notes

- The player follows the selection. A clip opens paused on its first frame. Magvault keeps no player position.
- Carry-forward shows the previous clip's Type, Shot, People and Animals in grey and in brackets, `(Wide?)`.
- With clips marked, the next value set applies to all of them, and they stay marked until `Esc`. One request carries several items (D42).
- Complete is offered when the last clip is logged. It is allowed only when every clip is logged.
- **A mag belongs to Magvault, never to a logger.** While somebody logs it, others can open it and add notes, but not change its clips. That starts at the first value set, not on opening. It ends after 4 hours (a setting), at `u`, or at Complete. It is renewed while the mag is open and the client is connected. The screen says "being logged by", never "yours".
- Offline, the client shows its catalogue copy with its own pending changes over it. Changes go through the gate when it reconnects.
- Imports of a whole mag are applied on the server only. Values are only added. Apply is all or nothing. `y` works on both.
- Autosave on field exit.
- There is no key to go back to an older mag card. `Ctrl+Z` undoes the last change.
- The client logs the server's mags. It does not log from local staging or USB backups (D41).
- At 120 columns a long mag name is cut in the project's part, so the day, camera and number stay readable.

Photos (D40, Phase 8b) are not drawn.

All sample values (mags, clips, people, species, times, counts) are placeholders.
