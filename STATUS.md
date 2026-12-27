# Where Magvault stands

One page, kept up to date with each batch of work. Updated 27 December 2026.
Why things are as they are is in `PLAN.md` (D62 has the order of work). How to work here is in `CLAUDE.md`. Open problems are issues on Forgejo.

## The road to alpha

| Step | What | Stands |
|---|---|---|
| 1 | Hand over to one builder | done 26 December |
| 2 | Tidy the project | done 26 December |
| 3 | Close the five safety gaps (issues 16 to 20) | done 26 December, with issues 21 and 22, and the reviewer's findings (40 to 44); tried on the test server the same evening |
| 4 | Finish Logging (Phase 8) | built, and tested on the test server on 26 December; the real player and a real SpeciesNet file are left |
| | The design review's fixes (D63 to D66) | built: Logging, Ingest, the letters, the Encoder, always-on backup, the Library and Export bins, the look and the splash (38), "Ready for the field" (36), a cold mag back with one key and the damaged mag screen (53). Tested on the test server on 27 December, issue 55 fixed since. After that test: every question is Enter or Esc, a wrong record is put right with one key, answers name mags, "1 file" in place of "file(s)" (51, 53), and Logging says who else has a mag (38). Left: what the server still asks of the admin (52), with Phase 9. Settings with Phase 9 (30) |
| 5 | Photos (Phase 8b) | built: read, paired and grouped into bursts at ingest, previewed with the proxies, found in the Library, and logged with the picture in the terminal. Tested on the test server on 27 December, with pictures through SSH. The one failure is fixed since: photos taken in without exiftool now get their time, burst and camera settings once it is there |
| 6 | Installer, Ubuntu package, ZFS screens (Phase 9) | next. Begun with the one window (D67): closing it ends everything safely, also during a copy |
| 7 | One account per person (Phase 10) | not started; its security review comes first |
| 8 | Usability review of the whole app | not started |
| 9 | Test everything as one on the test server | not started |
| 10 | **Alpha**: the alpha server, real cards, beside the old system | |
| 11 | **Beta**: live on the production server | |
| 12 | After alpha: soft lock, encoder split, polish | the soft lock is begun, on its own branch |

Steps 4 to 7 each end with a short test on the test server. Phases 0 to 5, 7 and 8a are built and tested there.

## What runs where

| | |
|---|---|
| `dev2` | everything; schema 19 |
| `dev` | `8cdf07c`, 27 December: `dev2` at `b1943ea` |
| `main` | the old public tree; the owner's |
| `soft-lock-after-alpha` | the soft lock, begun; its schema 18 is taken by `dev2` since, so it needs a new number; no suite has run on it |
| The test server and its test client | `d391da0`, schema 19 |
| The alpha server | an older version; its upgrade is the owner's to do (below) |

The last hardware test there, 27 December: photos from the card to Logging, 14 of 15 checks passed (`odofad/test-evidence`). None is open. At the next install there, the four photos of `P-Photo … Mag01` should get their time and settings by themselves: the live check of that fix.

## Waiting for the owner

1. The real MagPlay's first try: the stick's public key, to be added on the test server with `magvault keys add`.
2. The AviList file, for the full bird list.
3. Logging's letters for a note and a description.
4. The public tree, when they want it: `scripts/publish-main.sh`, and the push to `main` is theirs.

For the day the alpha server is upgraded: back up first. Try the database upgrade on a copy (D3). Rename a client key labelled `admin` or `producer`. Set `audio_bitrate: 48k` in both 320p profiles. Add `RestartPreventExitStatus=78` to serve's unit (`docs/formats.md`). Then press `U` on the Encoder screen.

MagPlay's licence question (its Q22) waits for a legal adviser.
