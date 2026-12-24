# Captures: phase5-fixes-serval-b965c55-20261222

Text captures (`tmux capture-pane -p`); `.ans` files are ANSI captures (`-e`) for states where colour matters ([c]). No PNGs. Command output is in `ev/`.

| Screen | State | 150x42 | 120x36 |
|---|---|---|---|
| Library (client) | the CX350 mag with its 4 clips (F01.4) | [txt](cap-f01-clibrary-cx350-150x42.txt) | [txt](cap-f01-clibrary-cx350-120x36.txt) |
| Project manager | ServalTest; CX350 row reads 25i/50 fps (F01.4) | [txt](cap-f01-projects-servaltest-150x42.txt) | [txt](cap-f01-projects-servaltest-120x36.txt) |
| Zmag manager | all projects: names 22 wide, day dropped (F04.1) | [txt](cap-f04-zmag-all-150x42.txt) | [txt](cap-f04-zmag-all-120x36.txt) |
| Zmag manager | f to ServalTest: `2026_11_27 A7III Mag13` whole (F04.1, F04.2) | [txt](cap-f04-zmag-servaltest-150x42.txt) | [txt](cap-f04-zmag-servaltest-120x36.txt) |
| Zmag manager | footer: copy of Mag04 queued (F04.3) [c] | [txt](cap-f04-copy-queued-150x42.txt) [ans](cap-f04-copy-queued-150x42.ans) | — |
| Zmag manager | footer changed by itself to done (F04.3) [c]; the 120x36 session shows no footer (copy made from 150x42) | [txt](cap-f04-copy-done-150x42.txt) [ans](cap-f04-copy-done-150x42.ans) | [txt](cap-f04-copy-done-120x36.txt) |
| Zmag manager · pool health | serial column (F04.4) [c] | [txt](cap-f04-health-150x42.txt) [ans](cap-f04-health-150x42.ans) | [txt](cap-f04-health-120x36.txt) [ans](cap-f04-health-120x36.ans) |
| Library (server) | `d` on, long location, list cut at its end; Player "mag folder" whole (F05) | [txt](cap-f05-library-d-150x42.txt) | [txt](cap-f05-library-d-120x36.txt) |
| Library (server) | `d` on an Olduvai-Gorge mag (F05) | [txt](cap-f05-library-d-olduvai-150x42.txt) | [txt](cap-f05-library-d-olduvai-120x36.txt) |
| Logging | mag list in display-name order (F06) | [txt](cap-f06-logging-150x42.txt) | [txt](cap-f06-logging-120x36.txt) |
| Project manager | `c` on P-Close (T): notice, no confirm (F07) | [txt](cap-f07-close-refused-150x42.txt) | [txt](cap-f07-close-refused-120x36.txt) |
| Dashboard (server) | after Ctrl+L: dashboard stays (F08) | [txt](cap-f08-ctrl-l-150x42.txt) | [txt](cap-f08-ctrl-l-120x36.txt) |
| Library (server) | opened with `l` (F08) | [txt](cap-f08-l-library-150x42.txt) | [txt](cap-f08-l-library-120x36.txt) |
| Encoder · new job | mag list (finding 3) | [txt](cap-f09-newjob-mags-150x42.txt) | — |
| Encoder · new job | confirm of the custom job (F09) | [txt](cap-f09-confirm-150x42.txt) | [txt](cap-f09-confirm-120x36.txt) |
| Encoder | status line after queueing (F09) [c] | [txt](cap-f09-status-150x42.txt) [ans](cap-f09-status-150x42.ans) | [txt](cap-f09-status-120x36.txt) [ans](cap-f09-status-120x36.ans) |
| Dashboard (client) | menu `g h: later phases`, server ready (F10.1) | [txt](cap-f10-cdash-ready-150x42.txt) | [txt](cap-f10-cdash-ready-120x36.txt) |
| Dashboard (client) | serve stopped: "server up, committer down" (F10.2) | [txt](cap-f10-cdash-down-150x42.txt) [ans](cap-f10-cdash-down-150x42.ans) | [txt](cap-f10-cdash-down-120x36.txt) |
| Dashboard (client) | serve started again: "server ready" (F10.2) | [txt](cap-f10-cdash-up-150x42.txt) | [txt](cap-f10-cdash-up-120x36.txt) |
| Ingest (client) | new temp project P-Fix (F11) | [txt](cap-f11-new-temp-150x42.txt) | — |
| Ingest (client) | Server target off (F11) | [txt](cap-f11-server-off-150x42.txt) | — |
| Ingest (client) | "Already dumped" question (F11) | [txt](cap-f11-pull-question-150x42.txt) | — |
| Ingest (client) | pulled, server pending (F11) | [txt](cap-f11-pulled-150x42.txt) | — |
| Dashboard (server, producer) | `s`: Settings are the admin's notice (F12.1) | [txt](cap-f12-producer-settings-150x42.txt) | [txt](cap-f12-producer-settings-120x36.txt) |

## Evidence (`ev/`)

- `f00.txt` backup and start state; `f01-build.txt`, `f01.txt` build, install, frame-rate lines; `f02.txt` keys generate | true; `f03.txt` settings set; `f03-1.sh.txt` the script run on serval for F03.1; `f04.txt` zmags; `f06.txt` logging; `f10.txt` serve stop/start, status --check; `f11.txt` and `f11-watch/` sync and projects.cache; `f13.txt` end state; `mount.txt` card images (read-only).
