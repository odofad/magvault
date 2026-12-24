# Captures: presudo-serval-1d2da64-20261222

Text captures (`tmux capture-pane -p`); `.ans` files are ANSI captures (`-e`) where colour matters ([c]). No PNGs. Command output is in `ev/`.

| Screen | State | 150x42 | 120x36 |
|---|---|---|---|
| Ingest (client) | new temp project P-Sync2, 25 fps (G02.2) | [txt](cap-g02-new-temp-150x42.txt) | — |
| Ingest (client) | Server target off: "server later (mag stays pending)" (G02.2) | [txt](cap-g02-server-off-150x42.txt) | — |
| Ingest (client) | pulled, server pending (G02.2) | [txt](cap-g02-pulled-150x42.txt) | — |
| Dashboard (client) | the two dashboard TUIs after the sync (G02.1, G02.3) | [txt](cap-g02-dashboard-after-sync-150x42.txt) | [txt](cap-g02-dashboard-after-sync-120x36.txt) |
| Zmag manager | Contents pane: P-Close before ServalTest (G03) | [txt](cap-g03-zmag-all-150x42.txt) | [txt](cap-g03-zmag-all-120x36.txt) |
| Zmag manager · snapshots | zmag-02: no snapshots (G08.1 baseline) | [txt](cap-g03-snapshots-before-150x42.txt) | — |
| Encoder · new job | mag list, oldest day first, with the line saying which mags are offered (G04) | [txt](cap-g04-newjob-top-150x42.txt) | [txt](cap-g04-newjob-top-120x36.txt) |
| Encoder · new job | after 16 × ↓: stops on the last, FX6 Mag03 (G04) | [txt](cap-g04-newjob-bottom-150x42.txt) | [txt](cap-g04-newjob-bottom-120x36.txt) |
| Library (server) | `d`, AX53 Mag02 (Ngorongoro-Crater): "mag folder" rows (G05) | [txt](cap-g05-library-d-ngorongoro-150x42.txt) | [txt](cap-g05-library-d-ngorongoro-120x36.txt) |
| Encoder · new job | confirm, default-320p: destination wrapped after a hyphen (G06) | — | [txt](cap-g06-confirm-120x36.txt) |
| Encoder | status line after `y` [c]; 150x42 is the same session resized (G06) | [txt](cap-g06-status-150x42.txt) [ans](cap-g06-status-150x42.ans) | [txt](cap-g06-status-120x36.txt) [ans](cap-g06-status-120x36.ans) |
| Encoder | queue after the job is done (G06) | — | [txt](cap-g06-done-120x36.txt) |
| Zmag manager · snapshots | zmag-02: still no snapshots (G08.1) | [txt](cap-g08-snapshots-after-150x42.txt) | — |

G02 was run with three client TUIs: two on the dashboard (150x42, 120x36) for the whole step and one at 150x42 for the pull; the pull screens exist at 150x42 only.

## Evidence (`ev/`)

- `g00.txt` backup and start state (`g00.sh.txt`, the script, sent over `ssh serval bash -s`); `g01-build.txt`, `g01.txt` build, install, restart, sha256s; `g02.txt` the client config folder before and after the TUIs started, sync, the seven readings of projects.cache, logs, lock files; `g02-watch/` a copy of projects.cache at every write (file name = its mtime, UTC); `g07.txt` `mags show`; `g08.txt` end state; `mount.txt` the card image (read-only).
