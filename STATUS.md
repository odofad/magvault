# Where Magvault stands

One page, kept up to date with each batch of work. Updated 26 December 2026.
Why things are as they are is in `PLAN.md` (D62 has the order of work). How to work here is in `CLAUDE.md`. Open problems are issues on Forgejo.

## The road to alpha

| Step | What | Stands |
|---|---|---|
| 1 | Hand over to one builder | done 26 December |
| 2 | Tidy the project | done 26 December |
| 3 | Close the five safety gaps (issues 16 to 20) | done 26 December, with issues 21 and 22; not yet tried on a server |
| 4 | Finish Logging (Phase 8) | **next**: built; the real player, a real SpeciesNet file and a serval test are left |
| | The design review's fixes (D63, issues 24 to 32) | decided 26 December; built after step 4's test |
| 5 | Photos (Phase 8b) | not started; its workflow and mockup come first |
| 6 | Installer, Ubuntu package, ZFS screens (Phase 9) | not started |
| 7 | One account per person (Phase 10) | not started; its security review comes first |
| 8 | Usability review of the whole app | not started |
| 9 | Test everything as one on serval | not started |
| 10 | **Alpha**: elever, real cards, beside the old system | |
| 11 | **Beta**: live on the production server | |
| 12 | After alpha: soft lock, encoder split, polish | the soft lock is begun, on its own branch |

Steps 4 to 7 each end with a short test on serval. Phases 0 to 5, 7 and 8a are built and tested there.

## What runs where

| | |
|---|---|
| `dev2` | everything; schema 17 |
| `dev` | `5f7db0d`, 25 December; nothing of Phase 8 |
| `main` | the old public tree; the owner's |
| `soft-lock-after-alpha` | the soft lock, begun; schema 18; no suite has run on it |
| serval and its test client | `4ad30cf`, schema 16. Back up the database before installing `dev2` |
| elever | an older version; its upgrade is the owner's to do (below) |

## Waiting for the owner

1. A yes for the serval test of Logging's last step. Its plan is `magvault/plans/logging-safety-serval-20261226.md` in `odofad/test-evidence`. It covers the safety gaps on real drives, SpeciesNet's suggestions, the shared keys, the animals last picked, and issues 11 and 12 again.
2. Permission on Forgejo for the `claude-vm` account to merge into `dev`. The safety gaps are closed, so the next merge waits only for this.
3. Whether a Logging setup screen (D10) is still wanted. Recommended: no.
4. The real MagPlay's first try: the stick's public key, to be added on serval with `magvault keys add`.
5. The rule for formatting a card (issue 23). Recommended: two copies, or the server.
6. The AviList file, for the full bird list.
7. The public tree, when they want it: `scripts/publish-main.sh`, and the push to `main` is theirs.

For the day elever is upgraded: back up first. Try the database upgrade on a copy (D3). Rename a client key labelled `admin` or `producer`. Set `audio_bitrate: 48k` in both 320p profiles. Add `RestartPreventExitStatus=78` to serve's unit (`docs/formats.md`). Then press `U` on the Encoder screen.

MagPlay's licence question (its Q22) waits for a legal adviser.
