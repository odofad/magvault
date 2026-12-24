# Captures and evidence: phase8a-eventfolder-serval-1c9fc63-20261223

Report: [../../phase8a-eventfolder-serval-1c9fc63-20261223.md](../../phase8a-eventfolder-serval-1c9fc63-20261223.md). Text captures from tmux `capture-pane -p`, at the size in the name. Server TUIs ran in pairs (150x42 for keys, 120x36 beside it); where only 150x42 is listed, keys went to that one only. `<scratch>` stands for the bot's scratch folder on claude_vm.

## Screen captures

- [cap-e01-settings-120x36.txt](cap-e01-settings-120x36.txt) — E01.3 Settings: nine roots, event_folder `· not set` (120x36)
- [cap-e01-settings-150x42.txt](cap-e01-settings-150x42.txt) — E01.3 Settings: nine roots, event_folder `· not set` (150x42)
- [cap-e01-settings-help-120x36.txt](cap-e01-settings-help-120x36.txt) — E01.3 Settings F1 help (120x36)
- [cap-e01-settings-help-150x42.txt](cap-e01-settings-help-150x42.txt) — E01.3 Settings F1 help (150x42)
- [cap-e01-settings-save-nochange-150x42.txt](cap-e01-settings-save-nochange-150x42.txt) — E01.3 Ctrl+S with nothing changed: "nothing to save" (not blocked) (150x42)
- [cap-e02-after-save-reload-120x36.txt](cap-e02-after-save-reload-120x36.txt) — E02.1 second Settings TUI after `r`: event_folder ✓ exists (120x36)
- [cap-e02-entered-150x42.txt](cap-e02-entered-150x42.txt) — E02.1 after Enter: `+ will be created` (150x42)
- [cap-e02-save-150x42.txt](cap-e02-save-150x42.txt) — E02.1 Ctrl+S: serve's answer names the change, asks for a restart (150x42)
- [cap-e02-typed-150x42.txt](cap-e02-typed-150x42.txt) — E02.1 event_folder path typed: row still `· not set` (150x42)
- [cap-e02-typed-wait-150x42.txt](cap-e02-typed-wait-150x42.txt) — E02.1 3 s later, still typing: still `· not set` (150x42)
- [cap-e04-client-dash-120x36.txt](cap-e04-client-dash-120x36.txt) — E04.4 client dashboard: header `● server ready` (120x36)
- [cap-e04-client-dash-150x42.txt](cap-e04-client-dash-150x42.txt) — E04.4 client dashboard: header `● server ready` (150x42)
- [cap-e04-client-jobcard-120x36.txt](cap-e04-client-jobcard-120x36.txt) — E04.4 client Job card: read-only (operator key) (120x36)
- [cap-e04-client-jobcard-150x42.txt](cap-e04-client-jobcard-150x42.txt) — E04.4 client Job card: read-only (operator key) (150x42)
- [cap-e04-client-sync-120x36.txt](cap-e04-client-sync-120x36.txt) — E04.4 client `y` sync: nothing to sync (120x36)
- [cap-e04-client-sync-150x42.txt](cap-e04-client-sync-150x42.txt) — E04.4 client `y` sync: nothing to sync (150x42)
- [cap-e05-close-question-150x42.txt](cap-e05-close-question-150x42.txt) — E05 `c` close question (150x42)
- [cap-e05-closed-120x36.txt](cap-e05-closed-120x36.txt) — E05 P8a-Inbox closed, under Closed (120x36)
- [cap-e05-closed-150x42.txt](cap-e05-closed-150x42.txt) — E05 P8a-Inbox closed, under Closed (150x42)
- [cap-e05-created-150x42.txt](cap-e05-created-150x42.txt) — E05 created: real project P8a-Inbox (requires 25 fps) (150x42)
- [cap-e05-new-filled-150x42.txt](cap-e05-new-filled-150x42.txt) — E05 P8a-Inbox, frame rate being picked (150x42)
- [cap-e05-new-popup-150x42.txt](cap-e05-new-popup-150x42.txt) — E05 New real project popup (150x42)
- [cap-e05-pm-120x36.txt](cap-e05-pm-120x36.txt) — E05 producer Project manager (120x36)
- [cap-e05-pm-150x42.txt](cap-e05-pm-150x42.txt) — E05 producer Project manager (150x42)
- [cap-e05-producer-dash-120x36.txt](cap-e05-producer-dash-120x36.txt) — E05 producer dashboard: header `server running` (120x36)
- [cap-e05-producer-dash-150x42.txt](cap-e05-producer-dash-150x42.txt) — E05 producer dashboard: header `server running` (150x42)
- [cap-e10-before-120x36.txt](cap-e10-before-120x36.txt) — E10 Library, VG20 Mag11: exports none (120x36)
- [cap-e10-before-150x42.txt](cap-e10-before-150x42.txt) — E10 Library, VG20 Mag11: exports none (150x42)
- [cap-e10-done-120x36.txt](cap-e10-done-120x36.txt) — E10 P8a-Ace done (120x36)
- [cap-e10-done-150x42.txt](cap-e10-done-150x42.txt) — E10 P8a-Ace done (150x42)
- [cap-e10-name-150x42.txt](cap-e10-name-150x42.txt) — E10 `e`, name P8a-Ace (150x42)
- [cap-e11-snapshots-120x36.txt](cap-e11-snapshots-120x36.txt) — E11 Zmag manager snapshots: zmag-02 no snapshots (120x36)
- [cap-e11-snapshots-150x42.txt](cap-e11-snapshots-150x42.txt) — E11 Zmag manager snapshots: zmag-02 no snapshots (150x42)

Not captured: the server TUI's sync screen (the client has no separate one: `y` gives a popup, captured); E02 edits at 120x36 (keys went to the 150x42 TUI only).

## Evidence and scripts

- [e00.txt](e00.txt), [e00-keys.txt](e00-keys.txt) — E00 backup, start state, folders, sshd drop-in and Key module lines (scripts [e00.sh.txt](e00.sh.txt), [state.sh.txt](state.sh.txt))
- [e01-build.txt](e01-build.txt), [e01.txt](e01.txt) — E01.1 build, install, sha256s (script [build.sh.txt](build.sh.txt))
- [e01-2.txt](e01-2.txt) — E01.2 no move, folders unchanged, serve.alive
- [e01-3.txt](e01-3.txt) — E01.3 `magvault settings`
- [e01-4.txt](e01-4.txt) — E01.4 client (script [client.sh.txt](client.sh.txt))
- [e02-2.txt](e02-2.txt), [e02-2-cache.txt](e02-2-cache.txt) — E02.2 client after the save, before the restart; its caches
- [e02-3.txt](e02-3.txt) — E02.3 path.conf, the new folder, the Key module line, the log
- [e02-4.txt](e02-4.txt) — E02.4 every Magvault screen on serval closed
- [e03-1.txt](e03-1.txt) — E03.1 serve stopped, the waiting request (script [e03a.sh.txt](e03a.sh.txt))
- [e03-2.txt](e03-2.txt) — E03.2 serve started: the move log
- [e03-3.txt](e03-3.txt) — E03.3 the answer, locations, retire
- [e03-4.txt](e03-4.txt) — E03.4/.5 modes, groups, counts, links
- [e03-5.txt](e03-5.txt) — E03.5 newest answers, client spool, old names, event files' group
- [e04-1.txt](e04-1.txt) — E04.1 client after the move
- [e04-1-oldline.txt](e04-1-oldline.txt) — E04.1 the old key line's gate command run by hand (read-only commands)
- [e04-2-mount.txt](e04-2-mount.txt), [e04-2-ingest.txt](e04-2-ingest.txt), [e04-2-sync.txt](e04-2-sync.txt), [e04-2-server.txt](e04-2-server.txt) — E04.2 card, ingest, sync, commit
- [e04-3.txt](e04-3.txt) — E04.3 Job card with the operator key
- [e05.txt](e05.txt) — E05 producer requests and answers
- [e06-1.txt](e06-1.txt) — E06.1 encoder pause/resume
- [e06-2.txt](e06-2.txt) — E06.2 permission probes (script [e06b.sh.txt](e06b.sh.txt))
- [e07.txt](e07.txt) — E07 events, both paths
- [e08.txt](e08.txt) — E08 Key module lines (keys cut), sshd sha256s
- [e09.txt](e09.txt) — E09 second restart, client again
- [e10.txt](e10.txt) — E10 P8a-Ace file ACL and mode
- [e11.txt](e11.txt) — E11 end state (script [e11.sh.txt](e11.sh.txt))
