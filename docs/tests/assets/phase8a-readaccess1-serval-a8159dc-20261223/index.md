# Captures and evidence: read-access test (catalogue and sealed mags), serval, a8159dc, 2026-12-23

## Screen captures (`cap/`, text, `tmux capture-pane -p`)

| Screen | State | Size | File |
|---|---|---|---|
| Server TUI (producer), Dashboard | after the sealing (R03.5) | 150x42, 120x36 | `cap-r03-5-producer-dash-*.txt` |
| Server TUI (producer), Library | opened, Unassigned | 150x42, 120x36 | `cap-r03-5-producer-library-*.txt` |
| Server TUI (producer), Library | ServalTest, Mags pane | 150x42, 120x36 | `cap-r03-5-producer-library-servaltest-*.txt` |
| Server TUI (admin), Library | export popup on Mag14 | 150x42 | `cap-r06-1-export-popup-150x42.txt` |
| Server TUI (admin), Library | export name `P8a-Sealed` typed | 150x42 | `cap-r06-1-export-name-150x42.txt` |
| Server TUI (admin), Library | export done | 150x42, 120x36 | `cap-r06-1-done-*.txt` |
| Server TUI (admin), Library | `z`: "Send to a zmag" (whole project), cancelled | 150x42 | `cap-r06-2-zmag-popup-150x42.txt` |
| Server TUI (admin), Settings | opened | 150x42, 120x36 | `cap-r08-3-settings-*.txt` |
| Server TUI (admin), Settings | Enter on event_folder | 150x42, 120x36 | `cap-r08-3-edit-*.txt` |
| Server TUI (admin), Settings | `x` typed at the end, not saved | 150x42, 120x36 | `cap-r08-3-typed-x-*.txt` |
| Server TUI (admin), Settings | after Esc | 150x42, 120x36 | `cap-r08-3-esc-*.txt` |
| Client TUI (claude_vm), Dashboard | after the uploads | 150x42, 120x36 | `cap-r08-4-client-dash-*.txt` |
| Client TUI (claude_vm), Job card | operator key | 150x42, 120x36 | `cap-r08-4-client-jobcard-*.txt` |
| Server TUI (admin), Zmag manager | snapshots of zmag-02 | 150x42, 120x36 | `cap-r09-snapshots-*.txt` |

Not captured at 120x36: the export popup, the typed name and the zmag popup. The keys went to the 150x42 screen only, so the export ran once (an earlier run's lesson).

## Evidence (`ev/`)

| Step | File |
|---|---|
| R00.1, .2, .5 backup, start state, event folder, sshd, sudoers.d, dmesg | `r00.txt`, `r00-dbfolders.txt` |
| R00.3 every folder and file in `mags/` | `r00-3-all.txt`, one file per mag in `r00-3/` |
| R00.4 `reconcile --all` | `r00-4.txt` |
| R01.1 build, install, sha256s | `r01-build.txt`, `r01-1.txt` |
| R01.2, R01.3 screens, stop, chgrp | `r01-23.txt` |
| R02.1 first start, sealing line | `r02-1.txt` |
| R02.2, R02.3 folders and files against R00.3 | `r02-3-all.txt`, `r02-3/`, `r02-23.txt` |
| R02.4 `reconcile --all --verify-hashes` | `r02-4.txt` |
| R02.5 restart, nothing changes | `r02-5.txt`, `r02-5-all.txt`, `r02-5-diff.txt` (empty) |
| R03.1, .2, .4 the upload account | `r03-1-4.txt`; extra: `r03-extra-snapshot.txt` |
| R03.3 the client | `r03-3.txt` |
| R03.5 the producer | `r03-5.txt` |
| R04 ingest, sync, watch of `mags/`, events, reconcile | `r04-1-mount.txt`, `r04-1-ingest.txt`, `r04-1-sync.txt`, `r04-watch.txt`, `r04-234.txt` |
| R05 hand upload: the first try (slip), the hard link, the sync | `r05-1-mount.txt`, `r05-1-ingest.txt` (PMHOME, refused: no profile), `r05-1-ingest2.txt`, `r05-12.txt` (slip), `r05-slip-state.txt`, `r05-12b.txt`, `r05-3.txt` |
| R06.1 export `P8a-Sealed` | `r06-1.txt` |
| R06.2 zmag copy | `r06-2.txt` |
| R07.1–.3, .7 catalogue, compare, people, access | `r07-1237.txt` |
| R07.4, .5 following changes, an open reader | `r07-45.txt` |
| R07.6 generation and inode, polled every second | `r07-poll.txt` |
| R08.1 `answers/admin/` | `r08-1.txt` |
| R08.2 clients while serve is stopped | `r08-2.txt` |
| R09 end state | `r09.txt` |

## Scripts (`scripts/`, as `.txt`)

Every script run on serval (`ssh serval bash -s < script`, or `sudo -n python3 -`), so no file was left there: `r00.sh`, `r003.sh`, `build.sh`, `r01-install.sh`, `r01-23.sh`, `r02-1.sh`, `r02-5.sh`, `r03.sh`, `r04-watch.sh`, `r04-234.sh`, `r05.sh` (the slip), `r05b.sh`, `poll.py`, `r07.py`, `r0745.py`, `r09.sh`.

Paths on claude_vm's scratch folder are written `<scratch>`.
