# Logging photos, mockup (ratatui)

> **Settled: the owner on 26 December 2026, the designer's review on 27 December (Forgejo issue 33; PLAN.md D30, D40, D64).** Built in Phase 8b.
> Drawings at 150x42 and 120x36. All sample values are placeholders. The look, the mags' names and the panes around the photo are those of D65, so the screen differs from these drawings there.

What the review settled:

- **One layout, with the large picture.** `Space` shows it on the whole screen. The terminal is asked what it can draw, through SSH too; where it cannot draw pictures there are half blocks and no warning.
- **`l` and `b` keep the word's letter:** Landscape and Detail on a photo. On a clip `l` never sets a type, and on a photo it never plays. A value goes only to the kind under the cursor, also with marks on both kinds, and the screen says so.
- **The count is in photos.** A burst adds all its photos when it is logged.
- **No filter** for clips or photos. `n` goes to the next one that is not logged.
- **MagPlay's window** stays open and empty while a photo is selected.
- **A burst is open while the cursor is in it.** Leaving it closes it.

## The idea in one line

A photo card is handled exactly like a video card. Nobody answers a new question anywhere. The only new thing a person sees is the picture, inside the Logging screen, where the player's line used to be.

## Who does what

### 1. The person who dumps the card (Ingest, on a client)

1. Puts the card in. Magvault reads it and says what it is: `Photos · 1,480 photos (212 with RAW + JPEG) · 61 GB`. A card with both says `Mixed · 38 clips · 212 photos`.
2. Picks the project and the location, as today. The camera is found by itself. The row "Camera operator" reads **Photographer** on a photo card; it is the same field.
3. Presses the one key to copy. Copy, check and the two backups run as for video.

What is different from a video card, all of it by leaving things out:
- Format, Gamma and Gamut are not shown for a photo card. They are video facts.
- The project's frame rate and resolution are not checked against photos, so no warning appears. On a mixed card they are checked against the clips only.
- The full mag name shows its kind before the copy starts (`…_A7III_photo_…`, D37). It is shown, not asked.

### 2. The server, by itself

1. Makes one preview per photo (1024 px) in the same job as the 320p proxies. A RAW + JPEG pair is one photo with one preview.
2. The Encoder screen counts them in the mag's job: `previews 1,480 of 1,480`. No new key, no new job kind to start by hand.
3. A photo whose preview cannot be made is a problem in the health line, like a clip whose proxy fails. Logging shows "no preview" in the Picture pane and the photo can still be logged.

### 3. The logger (Logging, on a client or the server)

1. Opens the mag. The previews are fetched into the client's cache as proxies are. The count beside the mag is photos logged of photos.
2. The picture of the selected photo is on the screen at once. Moving down the list changes it.
3. Sets Type and Size with one key each, or presses `Enter` to take what the photo before had. Wildlife asks for the animal, Portrait for the person. This is Logging as it is for video, minus movements and slow motion.
4. `Space` shows the picture as large as the terminal allows, to judge it. Every logging key still works there. `Space` or `Esc` goes back. In video `Space` plays; for a photo it looks closer. One key, one meaning: "show me this one".
5. **A burst is one row.** A value set on it goes to every photo in it (D40). `→` opens the burst to see and rate single photos, `←` closes it. That is how the pick of a burst is chosen: open it, look with `Space`, step with `←` `→`, rate the good ones.
6. When every photo is logged, the Complete offer appears as for video.

A mixed mag: clips and photos are one list in the card's order, with one numbering. On a clip the right side is the clip and the player's line as today; on a photo it is the picture and the photo's fields. MagPlay's window stays open and empty while a photo is selected (`close` keeps the window, `docs/protocol.md`).

### 4. The producer and the admin (Library, Export bins)

Nothing new to do. A photo is part of its mag and is exported with it (D35). The Library's Details pane says `38 clips · 212 photos` where it says clips today, and the search finds photos by their logged fields as it finds clips.

## The Logging screen on a photo mag, 150x42

Photo 014 is selected and not logged. The values in brackets are photo 013's.

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                                                    client logger-ws1 · online · saved ✓
┌─ Mags ───────────────────────────────────────────┐┌─ Mag ──────────────────────────────────────────────────────────────────────────────────────────┐
│  mag                                  logged by  ││ 27 Nov 2026 · Mana-Pools · A7III · Primary project Lions_At_Home · Photographer Jan Botha      │
│▶•2026_11_27_Lions_At_Home_A7III_Mag04 13/1480 you││ Being logged by you until 16:40                                                                │
│  2026_11_27_Lions_At_Home_FX6_Mag03   11/11✓     │└────────────────────────────────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag02   22/22✓     │┌─ Picture ──────────────────────────────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07        0/9      ││               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
│                                                  ││               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
│ • being logged by you   × by another             ││               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
│ Enter open · u let it go · c complete            ││               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
└──────────────────────────────────────────────────┘│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
╔═ Photos ═════════════════════════════════════════╗│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ✓ Landscape_Mana-Pools_Extreme-wide_009 ★★★☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ✓ Wildlife_Elephant_Wide_010            ★★☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ✓ Wildlife_Lion_Wide_011                ★★★★☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ✓ Wildlife_Lion_Wide_012                ★★★☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ✓ Wildlife_Lion_Wide_013                ★★★★★   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║▶ ○ Photo_014                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░  the photo, 3:2  ░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Burst 015-032 · 18 photos          →  ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_033                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_034                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Burst 035-041 · 7 photos           →  ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_042                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_043                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_044                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_045                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_046                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_047                             ☆☆☆☆☆   ║│               ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               │
║  ○ Photo_048                             ☆☆☆☆☆   ║│ DSC_0142 · RAW + JPEG · 200 mm · 1/2000 s · f/4 · ISO 800              Space  the whole screen │
║  ○ Photo_049                             ☆☆☆☆☆   ║└────────────────────────────────────────────────────────────────────────────────────────────────┘
║  ○ Photo_050                             ☆☆☆☆☆   ║┌─ Photo ────────────────────────────────────────────────────────────────────────────────────────┐
║  ○ Photo_051                             ☆☆☆☆☆   ║│ Photo 014 · 27 Nov 2026 06:41:12                                                  ○ not logged │
║  ○ Photo_052                             ☆☆☆☆☆   ║│ Name         Photo_014  → Wildlife_Lion_Wide_014 when accepted                                 │
║  ○ Photo_053                             ☆☆☆☆☆   ║│ Type *       (Wildlife?)   w Wildlife · p Portrait · l Landscape · b Detail · t BTS            │
║  ○ Photo_054                             ☆☆☆☆☆   ║│ Size *       (Wide?)       1 Extreme wide · 2 Wide · 3 Medium · 4 Tight · 5 Extreme close      │
║  ○ Photo_055                             ☆☆☆☆☆   ║│ Animals      (Lion?)       a picker · needed for Wildlife          People  —  h · for Portrait │
║                                                  ║│ Location     Mana-Pools    the mag's · g another                   Rating  ☆☆☆☆☆  r then 1-5   │
║ 13 of 1,480 photos logged                        ║│ Description  —  d                                                                              │
║ → opens a burst · m mark · Shift+↓ marks a run   ║│ Notes        —  x add                                                                          │
║                                                  ║│ In brackets = suggested from photo 013. Enter accepts and goes to the next unlogged photo.     │
╚══════════════════════════════════════════════════╝└────────────────────────────────────────────────────────────────────────────────────────────────┘
 Next: Enter accepts Wildlife, Wide, Lion · or a type: w p l b t · r rate · Space whole screen · n next unlogged · c complete · F1 all keys · Esc back
```

What changed from the video layout, and why:
- **The Picture pane takes the middle.** A photo has fewer fields than a clip, so its fields fit in nine lines at the bottom and the picture gets 22 rows. The Mag pane is two lines.
- **The Player pane is not there** on a photo. Its place is the picture's.
- **The last line says what comes next,** in words, as for video. The full list of keys is in F1.
- The camera's settings (lens, shutter, aperture, ISO) are one line under the picture, shown only.

## The same at 120x36 (minimum)

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                      client logger-ws1 · online · saved ✓
┌─ Mags ───────────────────────────────────────┐┌─ Mag ────────────────────────────────────────────────────────────────┐
│  mag                                   logged││ 27 Nov 2026 · Mana-Pools · A7III · project Lions_At_Home             │
│▶•2026_11_27_Lions_At_Home_A7III_Mag04 13/1480││ Photographer Jan Botha   · being logged by you until 16:40           │
│  2026_11_27_Lions_At_Home_FX6_Mag03    11/11✓│└──────────────────────────────────────────────────────────────────────┘
│  2026_11_26_Lions_At_Home_FX6_Mag02    22/22✓│┌─ Picture ────────────────────────────────────────────────────────────┐
│  2026_11_25_Unassigned_FX6_Mag07         0/9 ││           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
│ • being logged by you   × by another         ││           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
│ Enter open · u let it go · c complete        ││           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
└──────────────────────────────────────────────┘│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
╔═ Photos ═════════════════════════════════════╗│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ✓ Wildlife_Elephant_Wide_010          ★★☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ✓ Wildlife_Lion_Wide_011              ★★★★☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ✓ Wildlife_Lion_Wide_012              ★★★☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ✓ Wildlife_Lion_Wide_013              ★★★★★ ║│           ░░░░░░░░░░░░░░░░ the photo, 3:2 ░░░░░░░░░░░░░░░░           │
║▶ ○ Photo_014                           ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Burst 015-032 · 18 photos        →  ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Photo_033                           ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Photo_034                           ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Burst 035-041 · 7 photos         →  ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Photo_042                           ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Photo_043                           ☆☆☆☆☆ ║│           ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░           │
║  ○ Photo_044                           ☆☆☆☆☆ ║│ DSC_0142 · RAW + JPEG · 200 mm · 1/2000 s · f/4        Space  larger │
║  ○ Photo_045                           ☆☆☆☆☆ ║└──────────────────────────────────────────────────────────────────────┘
║  ○ Photo_046                           ☆☆☆☆☆ ║┌─ Photo ──────────────────────────────────────────────────────────────┐
║  ○ Photo_047                           ☆☆☆☆☆ ║│ Photo 014 · 27 Nov 2026 06:41:12                        ○ not logged │
║  ○ Photo_048                           ☆☆☆☆☆ ║│ Name      Photo_014  → Wildlife_Lion_Wide_014 when accepted          │
║  ○ Photo_049                           ☆☆☆☆☆ ║│ Type *    (Wildlife?)  w Wildlife · p Portrait · l Landscape         │
║  ○ Photo_050                           ☆☆☆☆☆ ║│                        b Detail · t BTS                              │
║  ○ Photo_051                           ☆☆☆☆☆ ║│ Size *    (Wide?)      1 Extreme wide · 2 Wide · 3 Medium · 4 Tight  │
║  ○ Photo_052                           ☆☆☆☆☆ ║│                        5 Extreme close                               │
║                                              ║│ Animals   (Lion?)  a · for Wildlife      People   —  h · for Portrait│
║ 13 of 1,480 photos logged                    ║│ Location  Mana-Pools  the mag's · g      Rating   ☆☆☆☆☆  r then 1-5  │
║ → opens a burst · m mark · Shift+↓ a run     ║│ Description  —  d                        Notes    —  x add           │
╚══════════════════════════════════════════════╝└──────────────────────────────────────────────────────────────────────┘
 Next: Enter accepts Wildlife, Wide, Lion · or a type: w p l b t · Space whole screen · F1 all keys · Esc back
```

## A burst, opened

The burst is logged as a whole (`Wildlife_Lion_Tight`). Two of its photos are rated; the closed row shows the best rating and how many have one.

```text
╔═ Photos ═════════════════════════════════════════╗
║  ✓ Wildlife_Lion_Wide_013                ★★★★★   ║
║  ✓ Wildlife_Lion_Wide_014                ★★★☆☆   ║
║  ✓ Burst 015-032 · Wildlife_Lion_Tight ← ★★★★☆ 2 ║
║      ✓ 015                               ☆☆☆☆☆   ║
║      ✓ 016                               ☆☆☆☆☆   ║
║    ▶ ✓ 017                               ★★★★☆   ║
║      ✓ 018                               ☆☆☆☆☆   ║
║      ✓ 019                               ★★★★☆   ║
║      ✓ 020                               ☆☆☆☆☆   ║
║      … 12 more                                   ║
║  ○ Photo_033                             ☆☆☆☆☆   ║
╚══════════════════════════════════════════════════╝
```

- On the closed row every key sets all 18 photos, the rating too. That is D40's rule with no exception.
- Inside, a key sets the one photo (or the marked ones).
- The count is in photos: a burst adds all its photos when it is logged.

## Looking closer (`Space`), 120x36

```text
 MAGVAULT  ·  Logging  ·  2026_11_27_Lions_At_Home_A7III_Mag04                      client logger-ws1 · online · saved ✓
┌─ Burst 015-032 ──────────────────────────────────────────────────────────────────────────────────────────────────────┐
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░  the photo, as large as the terminal allows  ░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│            ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░             │
│ Wildlife_Lion_Tight_021  ·  photo 7 of 18 in burst 015-032  ·  ★★★★☆                                                 │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 ←/→ the photo before, after · r rate · every logging key works here · Space or Esc back to the fields
```

At 150x42 it is the same with a larger picture. The view stays while moving through the photos, so a logger who prefers it can log a whole mag in it.

## Keys

| Key | On a photo | Note |
|---|---|---|
| `w` `p` `l` `b` `t` | Type: Wildlife, Portrait, Landscape, Detail, BTS | `l` plays a clip and `b` is B-roll there; on a photo they are types |
| `1` to `5` | Size | as video |
| `a` `h` `g` | animal, person, location pickers | as video |
| `d` `r` `x` | description, rating, note | as video |
| `Enter` | accept the suggestion, go to the next unlogged | as video |
| `Space` | look closer, and back | plays, for a clip |
| `→` `←` | open and close a burst; in the large view, the photo after and before | frame steps, for a clip |
| `m`, `Shift+↓`, `n`, `c`, `u`, `Ctrl+Z` | as video | |

Not used on a photo: `s` (movements), `j` `k`, `[` `]`, `.` (sound).
