# Captures: zmag recheck on elever, `6562fcb`, 2026-12-11

Every capture is a `tmux capture-pane -p` text file (`.txt`), with a `-e` capture beside it (`.ansi`, the same screen with its colour codes). Only `cap-2.8-copy-queue-after-first-150x42.txt` and `cap-zmag-copy-running-150x42.txt` have no `.ansi` (they were taken by a quick polling loop). A `.png` is a render of the `.ansi` file (`ansi2png.py`), made where colour carries the meaning. The run's captures are listed first. The screen tour (`docs/screen-tour.md`, the zmag screens) comes after.

## Step captures (150x42 unless named)

| File | Screen | State | Size |
|---|---|---|---|
| cap-1.1-zmag-create-raw-list-150x42.txt | zmag-create | raw list before step 1: Z1Z91EMK `raw` (not known yet) | 150x42 |
| cap-1.2-marked-with-failing-150x42.txt | zmag-create | P9HLH5VW, ZC20L2LA, Z1X6PD0V and Z1Z91EMK marked, confirm pane | 150x42 |
| cap-sudo-popup-empty-150x42.txt | sudo | create password popup (with dm-2), empty | 150x42 |
| cap-1.3-create-refused-150x42.txt / .png | zmag-create | "Create zmag-11 … did not run" notice, helper refusal | 150x42 |
| cap-1.4-after-notice-closed-150x42.txt | zmag-create | notice closed: dm-2 now "SMART failing" but still marked | 150x42 |
| cap-1.5-zmag-create-failing-red-150x42.txt / .png | zmag-create | `n` again: dm-2 red, "SMART failing" | 150x42 |
| cap-1.6-space-on-failing-refused-150x42.txt / .png | zmag-create | Space on dm-2: refused, unmarked | 150x42 |
| cap-2.1-four-marked-confirm-150x42.txt | zmag-create | four test drives marked, mixed sizes note, `[!]` erase line | 150x42 |
| cap-2.2-password-popup-150x42.txt | sudo | create zmag-11 password popup | 150x42 |
| cap-2.3-created-150x42.txt | zmag | zmag-11 created (selection still on zmag-01) | 150x42 |
| cap-zmag-11-selected-empty-150x42.txt | zmag | zmag-11 selected, no mags yet | 150x42 |
| cap-2.4-zmag-health-online-150x42.txt | zmag-health | zmag-11 ONLINE | 150x42 |
| cap-2.5-replace-popup-failing-red-150x42.txt / .png | zmag-health | `r` on sdi: dm-2 red "SMART failing", dm-3 chosen (▶) | 150x42 |
| cap-2.6-replace-popup-after-arrows-150x42.txt / .png | zmag-health | after 9 presses of ↑/↓: cursor still on dm-3 | 150x42 |
| cap-zmag-11-before-burst-150x42.txt | zmag | before the burst | 150x42 |
| cap-2.7-burst-kept-150x42.txt / .png | zmag | 0.3 s after six `Down c`: "kept … (5 kept)" | 150x42 |
| cap-2.8-copy-queue-after-first-150x42.txt | zmag | first copy done, five queued in key order | 150x42 |
| cap-2.9-copies-done-150x42.txt | zmag | six copies done, `●` in column 11 | 150x42 |
| cap-4.1-zmag-11-not-plugged-in-150x42.txt | zmag | after destroy: zmag-11 "not plugged in" | 150x42 |
| cap-4.2-zmag-11-forgotten-150x42.txt | zmag | zmag-11 forgotten | 150x42 |
| cap-4.3-new-list-after-cleanup-150x42.txt / .png | zmag-create | after clean-up: four test drives raw, Z1Z91EMK still red | 150x42 |

## Screen tour: zmag screens

| Screen | State | 150x42 | 120x36 |
|---|---|---|---|
| zmag | no zmag | **not captured**: elever keeps ten forgotten zmags (zmag-01…10), so the "no zmag" view cannot show without removing records | – |
| zmag | one zmag selected with mags and copies | cap-zmag-one-selected-mags-copies-150x42.txt (.png) | cap-zmag-one-selected-mags-copies-120x36.txt |
| zmag | nine zmags (tab strip scrolled, ‹ ›) | cap-zmag-tabs-scrolled-both-arrows-150x42.txt (11 zmags, zmag-04 selected) | cap-zmag-tabs-scrolled-both-arrows-120x36.txt |
| zmag | a forgotten zmag selected | cap-zmag-forgotten-selected-150x42.txt | cap-zmag-forgotten-selected-120x36.txt |
| zmag | a remote station's zmag | **not captured**: no remote station in this run | – |
| zmag | copy running with progress | cap-zmag-copy-running-150x42.txt | cap-zmag-copy-running-120x36.txt |
| zmag | a burst of `c` kept while waiting [c] | cap-2.7-burst-kept-150x42.txt (.png) | cap-zmag-burst-kept-120x36.txt (.png) |
| zmag | eject confirm | cap-zmag-eject-confirm-150x42.txt | cap-zmag-eject-confirm-120x36.txt |
| zmag | forget popup (name typed) | cap-zmag-forget-popup-name-typed-150x42.txt (and -empty-) | cap-zmag-forget-popup-name-typed-120x36.txt (and -empty-) |
| zmag | import (`i`) password popup | cap-zmag-import-password-popup-150x42.txt | cap-zmag-import-password-popup-120x36.txt |
| zmag-snaps | list | cap-zmag-snaps-list-150x42.txt ("no snapshots"); mag scope: cap-zmag-snaps-mag-scope-list-150x42.txt | cap-zmag-snaps-list-120x36.txt; cap-zmag-snaps-mag-scope-list-120x36.txt |
| zmag-snaps | hold / release | **not captured**: zmag-11 has no snapshots (`zfs list -t snapshot -r zmag-11`: none) | – |
| zmag-snaps | confirm destroy popup | **not captured**: no snapshots | – |
| zmag-snaps | a held snapshot refused for destroy [c] | **not captured**: no snapshots | – |
| zmag-health | ONLINE pool [c] | cap-zmag-health-online-multipath-up-150x42.txt (.png), cap-2.4 | cap-zmag-health-online-multipath-up-120x36.txt (.png) |
| zmag-health | DEGRADED pool, drive FAULTED, `[!] replace` line [c] | **not captured**: needs a DEGRADED pool | – |
| zmag-health | multipath drive with both paths up | cap-zmag-health-online-multipath-up-150x42.txt (dm-1 row) | cap-zmag-health-online-multipath-up-120x36.txt |
| zmag-health | a path down (amber row, `[!]` line) [c] | **not captured**: needs a path down | – |
| zmag-health | SMART panel after `m` (ATA, SAS) | cap-zmag-health-smart-ata-150x42.txt (sdi), cap-zmag-health-smart-sas-150x42.txt (dm-1) | cap-zmag-health-smart-ata-120x36.txt, cap-zmag-health-smart-sas-120x36.txt |
| zmag-health | replace popup with nothing chosen | **not captured**: with Z1Z91EMK skipped, Z1Z9V8K5 is the only usable drive and is preselected; "nothing chosen" needs two or more usable drives | – |
| zmag-health | replace popup with a drive chosen | cap-zmag-health-replace-failing-red-150x42.txt (dm-3 ▶) | cap-zmag-health-replace-failing-red-120x36.txt |
| zmag-health | a drive SMART failing in the replace popup (red, skipped) [c] | cap-zmag-health-replace-failing-red-150x42.txt (.png), cap-2.5, cap-2.6 | cap-zmag-health-replace-failing-red-120x36.txt (.png) |
| zmag-health | "not listed" line in the replace popup, whole [c] | **not captured**: no drive with an empty partition table in this run | – |
| zmag-health | helper refusal of a failing drive (notice popup) | **not captured**: the failing drive can no longer be chosen in `r`, and a second SMART query on Z1Z91EMK is not allowed | – |
| zmag-create | raw drive list with serials | cap-1.1-zmag-create-raw-list-150x42.txt | cap-zmag-create-raw-list-120x36.txt |
| zmag-create | a dual-ported drive (one row, paths note) | cap-1.1 (dm-1, dm-2, dm-3 rows) | cap-zmag-create-raw-list-120x36.txt |
| zmag-create | mixed sizes note | cap-2.1-four-marked-confirm-150x42.txt | cap-zmag-create-four-marked-120x36.txt |
| zmag-create | four marked with the confirm pane | cap-2.1-four-marked-confirm-150x42.txt | cap-zmag-create-four-marked-120x36.txt |
| zmag-create | a drive SMART failing (red, Space refused) [c] | cap-1.6-space-on-failing-refused-150x42.txt (.png), cap-1.5 (.png) | cap-zmag-create-failing-space-refused-120x36.txt (.png) |
| zmag-create | "not listed" line, whole [c] | **not captured**: no drive with an empty partition table in this run | – |
| zmag-create | password popup | cap-2.2-password-popup-150x42.txt, cap-sudo-popup-empty-150x42.txt | cap-sudo-popup-empty-120x36.txt |
| zmag-bin | empty | cap-zmag-bin-empty-150x42.txt | cap-zmag-bin-empty-120x36.txt |
| zmag-bin | mags hot & cold with one marked | **not captured**: no evicted mag on the server | – |
| zmag-bin | clear popup (`yes` typed) | **not captured**: needs mags in the bin | – |
| zmag-bin | cleared mags waiting to be deleted [c] | **not captured**: needs mags in the bin | – |
| zmag-bin | after the delete | **not captured**: needs mags in the bin | – |
| sudo | password being typed (dots only) | cap-sudo-typing-dots-150x42.txt (`m` popup, the wrong password, 9 dots) | cap-sudo-typing-dots-120x36.txt |
| sudo | wrong password refusal [c] | cap-sudo-wrong-password-refused-150x42.txt (.png) | cap-sudo-wrong-password-refused-120x36.txt (.png) |

**Coverage:** 38 tour states. **23 were captured at both sizes, and 15 were not captured** (reasons above). Also not captured at 120x36: the step 1 refusal notice (cap-1.3), because making it again would need a second SMART query on Z1Z91EMK.

The wrong password for the sudo states was the literal `wrongpass`. The real password was only pasted into the popup and appears in no capture (dots only). See the report for the `grep -F -f` check.
