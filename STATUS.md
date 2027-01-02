# Where Magvault stands

One page, kept up to date with each batch of work. Updated 2 January 2027.
Why things are as they are is in `PLAN.md` (D62 has the order of work). How to work here is in `CLAUDE.md`. Open problems are issues on Forgejo.

## The road to alpha

| Step | What | Stands |
|---|---|---|
| 1 | Hand over to one builder | done 26 December |
| 2 | Tidy the project | done 26 December |
| 3 | Close the five safety gaps (issues 16 to 20) | done 26 December, with issues 21 and 22, and the reviewer's findings (40 to 44); tried on the test server the same evening |
| 4 | Finish Logging (Phase 8) | built, and tested on the test server on 26 December; the real player and a real SpeciesNet file are left |
| | The design review's fixes (D63 to D66) | built: Logging, Ingest, the letters, the Encoder, always-on backup, the Library and Export bins, the look and the splash (38), "Ready for the field" (36), a cold mag back with one key and the damaged mag screen (53). Tested on the test server on 27 December, issue 55 fixed since. After that test: every question is Enter or Esc, a wrong record is put right with one key, answers name mags, "1 file" in place of "file(s)" (51, 53), and Logging says who else has a mag (38). What the server still asked of the admin (52) and Settings (30) came with Phase 9 |
| 5 | Photos (Phase 8b) | built: read, paired and grouped into bursts at ingest, previewed with the proxies, found in the Library, and logged with the picture in the terminal. Tested on the test server on 27 December, with pictures through SSH. The one failure is fixed since: photos taken in without exiftool now get their time, burst and camera settings once it is there |
| 6 | Installer, Ubuntu packages, ZFS screens (Phase 9) | being built (D68). Done: the packages `magvault` and `magvault-server`, and a new server set up on a screen, from empty drives to the dashboard, tried on a virtual machine with virtual drives; closing the one window ends everything safely and saves a text still being typed (D67). An older server is brought up to date on a screen too, tried from a version of 20 December. Drives moved to another server are found and taken over (D69), tried on the virtual machine with other account numbers. The Dashboard says what is wrong in plain words with what to do, starts the server again with a key, and shows the storage; a docked zmag is taken in by itself; Settings shows facts (D70; issues 52 and 30). A client has its two packages and its one window, with the player beside the screens (D71), tried on two virtual machines: an ordinary Ubuntu desktop, and one without a desktop that starts straight into Magvault. Left: the short test on the test server |
| 7 | One account per person (Phase 10) | being built, in the order of D72. The design's security review (`docs/audits/phase10-design-review.md`) was read by the reviewer and the designer. Done, and tried between two virtual machines: a person or a shared computer is let in with a code that works once ("Access" on the server, "Welcome" on the computer), works under an account of their own, and loses it with one key. A computer's old key works until it joins with a code, and goes then. An administrator types a password of their own, opens the server's screens from their own computer, and a moved server brings everybody's access along. The built code's security review is done and its two findings are fixed (issue 71). Left: the procedures, and the short test on the test server |
| 8 | Usability review of the whole app | built and tested on claude_vm, full suite passed (issues 72 to 78). Done: plain words, the project's log, everything that reads in one place (Access), one lost computer taken out, "This computer" without typed settings (D73), one small package to double-click (D74), a place made in the field (D75), first and second drive, a lost database brought back on a screen (D76), the manual inside Magvault (D77). Before the first-use runs (issue 81), built and waiting for the full suite: the screens say Place, Unsorted and Projects; Ingest shows the stages and takes the next card while it sends; a project for photos alone asks no frame rate. After the alpha: Samba and programs' accounts on the Access screen (issue 78), Welcome finds the server by itself (issue 73, point 1). Since 29 December every proxy, HQ too, is 8-bit 4:2:0 H.264, and a file for people may be of any format (D80, D82; issue 91). A mag's record names the person who sent it, then the computer (D83; issue 89). A player that ends by itself is started again once, on the same frame (D84; issue 85, point 1). The update of an older server moves its settings, keeps going past an old warning and ends with an administrator (issues 86, 87, 88, 90; D81): built, not yet tried on a computer with ZFS |
| 9 | Test everything as one on the test server | not started |
| 10 | **Alpha**: the alpha server, real cards, beside the old system | |
| 11 | **Beta**: live on the production server | |
| 12 | After alpha: soft lock, encoder split, polish | the soft lock is begun, on its own branch |

Steps 4 to 7 each end with a short test on the test server. Phases 0 to 5, 7 and 8a are built and tested there.

## What runs where

| | |
|---|---|
| `dev2` | everything; schema 20 |
| `dev` | `6a313ca`, 28 December: `dev2` at `240cd52`, the version 0.1.0~alpha1 for the package site |
| `main` | the old public tree; the owner's |
| `soft-lock-after-alpha` | the soft lock, begun; its schema 18 is taken by `dev2` since, so it needs a new number; no suite has run on it |
| The test server and its test client | `d391da0`, schema 19; the server is offline since 2 January 2027, and tests are based on the alpha server (D87) |
| The alpha server | cleared on 1 January 2027; to be set up with the owner by Magvault's installer, with nothing run there before that; after it, planned tests until the staff sessions end; nothing of Magvault is on it yet (D87) |

The last hardware test there, 27 December: photos from the card to Logging, 14 of 15 checks passed (`odofad/test-evidence`). None is open. At the next install there, the four photos of `P-Photo … Mag01` should get their time and settings by themselves: the live check of that fix.

Built on 30 December, on `dev2`: setup looks at everything that can stop it before it asks to erase (issues 95 and 96, D85), and a field set is read and sent from every login (issue 98, D86). Issue 98 is tried with real USB drives at the alpha deploy. A field drive whose list is closed to this login counts as a closed set, and holding sleep back never asks for a password (issue 99, built and closed). The manual says how a field set is used from more than one login.

Fieldcans, field drives as an encrypted pair (issue 97), are a plan: nothing is built into Magvault. The plan's safety checks are tried on virtual machines only, and no real drive has been used. The staff version and the alpha keep the field sets as they are.

## Waiting for the owner

1. The real MagPlay's first try: the stick's public key, to be added on the test server with `magvault keys add`.
2. The AviList file, for the full bird list.
3. Logging's letters for a note and a description.
4. Magvault's files for sshd go on the alpha server with the installer's runs there (D87); no other change to its sshd without asking.
5. The nightly build of `dev` for their package site (yes, 28 December): their server's keeper switches it on once Magvault's packages fit that site's build.
6. The public tree, when they want it: `scripts/publish-main.sh`, and the push to `main` is theirs.

For the day a server with an older Magvault is upgraded: `docs/sop/set-up-a-server.md`, "An older server". Magvault does by itself what stood here as a list. Its owner decides the day. The computer that was the alpha server has no older Magvault any more.

MagPlay's licence question (its Q22) waits for a legal adviser.
