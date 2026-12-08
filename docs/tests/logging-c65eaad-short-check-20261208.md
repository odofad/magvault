# Logging first pass — deploy and short check (c65eaad)

Date: 2026-12-08 (times SAST, UTC+2)
Host: elever (server). Client binary on rafiki not changed.
Scope: deploy plus the short Logging check only. No full suites, no other modules.

## Build and deploy

- Commit: `c65eaad` on `main` (6 commits over `3d41034`: 5728629, 4f81202, b4b66fd, 49c9889, 79eae60, c65eaad).
- Built release on elever.
- `magvault` sha256: `da276699a26b2dc4b8b48e2d2e9717610e7db97beeea6f83949bd9c89d8b62f2`
- `magvault-helper`: unchanged (`9c48865b…`), not reinstalled.
- Installed to `/usr/local/bin/magvault`; `magvault-serve` restarted 21:54:23, PID 5390. `/proc/5390/exe` sha256 matches the new binary.
- Rollback: `/home/magvault/backup-20261208-prec65eaad/` (previous `magvault.3d41034` 85bdd815…, helper, config, /etc/magvault, encoders, `magvault.sqlite` integrity ok) and ZFS snapshot `wildraid/magvault/db@pre-c65eaad`.
- Note: elever ran without its GPU (pulled for crash diagnosis), so encoding falls back to CPU (`/dev/dri/renderD128` absent). Not relevant to Logging.

## Test target

- Mag: W3Test `20150101_575f77cb-d44e-4cb7-ba25-48d2c389f1d9` (mvt-w8-fs5), 4 clips, no logging before the test.
- Clip: `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`.
- Account: `magvault-producer`, TUI driven through tmux.

## Results

| # | Check | Result |
|---|---|---|
| 1 | `g` opens Logging | PASS. Header shows `magvault-producer · producer (read-only)` although edits are allowed. |
| 2 | Edit description, tag, rating, slow-motion | PASS. Description "W8 logging test", new tag `logtest`, rating 4, slow-motion on. Each change in the DB within a second; `clip_field_times` records `edited_by magvault-producer`. |
| 3 | Leaving the mag rewrites `magcard.txt` | PASS. `# logging` gains `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS \| 4 \| 1 \|  \| logtest \|  \|  \| W8 logging test \|` |
| 4 | Previous card kept as the single backup | PASS. `.magvault/magcard.20261208-195747.backup` matched the pre-test card; diff to the new card is only `updated_at` and the logging line. Later writes replace it; only one `.backup` exists. |
| 5 | `v` revert | PASS. Confirmation shown; log `reverted to its mag card of 20261208-195747: 1 clip(s) changed`; clip fields cleared. |
| 6 | `v` again (undo) | PASS. Log `reverted … of 20261208-195825`; all four fields and the tag restored. |
| 7 | `c` mark complete | PASS in DB (`logging_complete=1`) and log (`log-complete … marked complete`). The `✓ done` mark could NOT be seen — see issue 1. |
| 8 | Log | PASS. No errors or refusals; only INFO `log-card`, `log-revert` ×2, `log-complete`. |
| 9 | Second account tag in type-ahead | Partly possible. Only other account is `magvault`, which the TUI shows as admin, not producer. As `magvault`, tag `logtest2` on `Clip0001.MXF`; typing `logtest` in `magvault-producer`'s type-ahead listed both `logtest` and `logtest2`. PASS for the tag sharing. |

## Issues found

1. **Mags list does not scroll.** The Mags pane never scrolls past its 11th row. Mags lower in the list can still be selected, but the selected row and its done mark stay off-screen. A taller terminal did not help.
2. **Header says `producer (read-only)`** while producer edits are accepted.
3. Observation: Backspace with nothing typed in the tag field removes the last tag. During the test this removed `logtest` by accident; it was put back through the TUI.

## Test data left on W3Test

- `00000.MTS`: description "W8 logging test", tag `logtest`, rating 4, slow-motion on.
- `Clip0001.MXF`: tag `logtest2`.
- `tags` table: `logtest`, `logtest2`.
- Mag marked complete (`logging_complete=1`).
- `magcard.txt` has 2 logging lines; `.magvault/magcard.20261208-200208.backup` and `magcard.lock`.
