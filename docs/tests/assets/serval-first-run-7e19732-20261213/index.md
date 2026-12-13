# Index: serval first magvault run at 7e19732, 2026-12-13

TUI captures are text, taken with `tmux capture-pane -p` at 150x42 in a session of the tester's own as user magvault. Trailing spaces were removed. No PNG captures were made (no colour-dependent state was under review). 120x36 was not captured: the screen tour was not part of this run.

| File | Screen / content | State |
|---|---|---|
| cap-dashboard-150x42.txt | Server dashboard | 3 mags done; note the stale "come later in Phase 2" text (finding 3) |
| cap-project-manager-150x42.txt | Project manager | ServalTest with 3 mags and its project log |
| cap-library-150x42.txt | Library | 3 mags "warm"; bottom line "warm 0" (finding 2) |
| cap-encoder-150x42.txt | Encoder | 3 finished 320p GPU jobs |
| cap-logs-150x42.txt | Logs | newest first, includes the security run's zmag lines |
| cap-zmag-manager-150x42.txt | Zmag manager | 3 mags, auto-backup off, forgotten zmag-01 tab |
| cap-zmag-new-list-150x42.txt | Zmag manager, new zmag | the two float disks listed, 0 of 4 marked; closed with Esc |
| cap-zmag-after-esc-150x42.txt | Zmag manager | back after Esc (partial capture, top 6 lines) |
| samples_serval_20261213_utc.log | Resource samples every 2 s, 02:53–03:03 SAST (UTC timestamps) | load, memory, swap, ARC, CPU, GPU busy, ffmpeg CPU/RSS, mirror MB/s, ATA error count |
| fs5_rafiki_card.sha | sha256 list of the FS5 card copy on rafiki | 24 files |
| fs5_server_mag.sha | sha256 list of the committed FS5 mag on serval | 24 files, identical |

Not captured: 120x36 states, and the Key module and zmag create/password screens (not run).
