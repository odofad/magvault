# Serval close-out at 9b5eca9: the 5a74744 fixes, the producer refusal, a mirror zmag

**Status: FAIL (blocking FAIL at C07), partial run (only C06, C07, C08, C09, C10, C11, C12, C13, C14, C15, C16).** 1 PASS, 1 FAIL, 9 NOT RUN, 6 NOT SELECTED. Every verdict below comes from runner checks, not from the model.

- **Server:** serval (192.168.103.251), pool wildraid (mirror of YGJ84SWA and YGK4DNBA). **Client:** serihopper (192.168.103.248), driven by a person, not by the runner.
- **Commit under test:** 9b5eca9 (main). **Baseline:** docs/tests/serval-gpu-events-5a74744-20261213.md.
- **Times:** log lines and event files carry UTC (Z).
- **Run:** finished 2026-12-16T00:19:23+00:00, 1 min 24 s of work, 0 min waiting for people
- **Plan:** magvault_closeout_9b5eca9 (mode read_only)
- **Model:** qwen4-35b-a3b-ud-q4_k_xl, commentary only (0 turns). Transcript: magvault_closeout_9b5eca9_20261216_001729.jsonl
- **Captures:** magvault_closeout_9b5eca9_20261216_001729/captures/ (12 files, index.md beside them)

## Rules kept

- Out of bounds, not touched: wildraid's drives, the OS SSD (apart from /home/serval/ test files), sshd, WireGuard, elever, production hosts.
- No zpool import by hand in any form; the only import is the Zmag manager's i in C14. Auto-backup stayed off.
- The spares ZC20L911 and 314AKTRKFWCC were written only in C14, after Wium's yes in this session.
- Privileged and client steps were done by a person at a human stop; the runner checked their results read-only.
- Every command and key went through the allowlist on goofy and again on serval: 0 commands, 8 check commands, 20 scripted TUI actions, 0 model TUI calls; 0 refused.
- No `zpool import`, `zfs destroy`, sshd, authorized_keys or /dev/sdX in any command or typed text (refused in every mode, on both ends).
- No stored secret was used in this run.
- tmux: only this run's own llm_ sessions on the llm_runner socket; all closed at the end.
- Human stop at C06 (manual step): **done** after 30 s.

## Slips

None recorded by the runner.

## Results

| Step | Result | Verdict from | Model said | Checks | Human stop |
|---|---|---|---|---|---|
| C00 Backup and snapshot | NOT SELECTED | runner | - | - | - |
| C01 Build, install, restart serve; serihopper binary; start state | NOT SELECTED | runner | - | - | - |
| C02 Start state (read-only) | NOT SELECTED | runner | - | - | - |
| C03 F1 requeue the FX6 job, first time | NOT SELECTED | runner | - | - | - |
| C04 F1 requeue the FX6 job again | NOT SELECTED | runner | - | - | - |
| C05 F2 requeue the FS5 job; the proxy | NOT SELECTED | runner | - | - | - |
| C06 F2 ingest FS5 again from serihopper | PASS | runner checks | - | 7/7 | done |
| C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36 | FAIL | runner checks | - | 5/6 | - |
| C08 F4 Logging reopen asks; F7 status message (admin TUI) | NOT RUN | runner | - | - | - |
| C09 F5 Encoder during a job (admin TUI) | NOT RUN | runner | - | - | - |
| C10 F8 one log line per new event file | NOT RUN | runner | - | - | - |
| C11 F9 ffprobe line on serihopper | NOT RUN | runner | - | - | - |
| C12 Set up magvault-producer | NOT RUN | runner | - | - | - |
| C13 Producer refusals | NOT RUN | runner | - | - | - |
| C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes) | NOT RUN | runner | - | - | - |
| C15 Scrub, CRC, dmesg | NOT RUN | runner | - | - | - |
| C16 End state | NOT RUN | runner | - | - | - |

### C00 Backup and snapshot: NOT SELECTED

**Notes:** not in --only


### C01 Build, install, restart serve; serihopper binary; start state: NOT SELECTED

**Notes:** not in --only


### C02 Start state (read-only): NOT SELECTED

**Notes:** not in --only


### C03 F1 requeue the FX6 job, first time: NOT SELECTED

**Notes:** not in --only


### C04 F1 requeue the FX6 job again: NOT SELECTED

**Notes:** not in --only


### C05 F2 requeue the FS5 job; the proxy: NOT SELECTED

**Notes:** not in --only


### C06 F2 ingest FS5 again from serihopper: PASS

- PASS **mags** `[mags] db_query: SELECT COUNT(*) AS n FROM mags m JOIN projects p ON p.id=m.project_id WHERE p.name='ServalTest' AND m.status='online' -> expect_rows=[["5"]]`
  - value: `[{"n": 5}]`
- PASS **clips** `[clips] db_query: SELECT COUNT(*) AS n FROM clips c JOIN mags m ON m.id=c.mag_id JOIN projects p ON p.id=m.project_id WHERE p.name='ServalTest' AND c.proxy_status='ready' -> expect_rows=[["15"]]`
  - value: `[{"n": 15}]`
- PASS **mts_fps** `[mts_fps] db_query: SELECT c.fps FROM clips c JOIN mags m ON m.id=c.mag_id WHERE c.original_filename='00000.MTS' ORDER BY m.ingested_at DESC LIMIT 1 -> expect_rows=[["25/1i"]]`: F2: the new mag's 00000.MTS is 25/1i (probe.rs)
  - value: `[{"fps": "25/1i"}]`
- PASS **no_50** `[no_50] run: grep -c 'frame rate mixed: 25 fps, 50 fps (project requires' /srv/magvault/logs/2026-12-16.log -> number={"op": "==", "value": 0}`: F2: the old wording (MTS counted as 50 fps, no 25i) is gone; operator fix 16 Dec: Clip0002/0003 are really 50p, so '50 fps' stays
  - value: `0`
- PASS **mts_25i** `[mts_25i] run: grep -c 'frame rate mixed: 25 fps, 50 fps, 25i (project requires 25 fps)' /srv/magvault/logs/2026-12-16.log -> number={"op": ">=", "value": 1}`: F2: the MTS is counted as 25i in the warning
  - value: `2`
- PASS **warning_line** `[warning_line] run: grep -n 'project requirements' /srv/magvault/logs/2026-12-16.log -> not_regex="50 fps \\(project requires 25"`: the requirement lines of the day, verbatim in the evidence
  - value: `24:2026-12-16T00:13:50Z  WARN   client    serihopper  [2026-12-16T00:13:48Z] project ServalTest: Camera footage does not meet project requirements. Mag 20150101_80148198-e85e-4c12-aff6-963fe351f86e: f ...`
- PASS **committed** `[committed] run: ls /srv/magvault/events -> count={"regex": "mag-committed", "op": ">=", "value": 2}`
  - value: `2`

### C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36: FAIL

- PASS **dash** `[dash] capture: dash@120x36 -> contains="server  ·  Dashboard"`
- PASS **serve** `[serve] run: systemctl is-active magvault-serve -> regex="^active$"`: serve state from systemd
  - value: `active`
- PASS **f2_25i** `[f2_25i] capture: logging_mts@150x42 -> contains="1920x1080 · 25i"`: F2: Logging shows 25i
- PASS **f2_25i_small** `[f2_25i_small] capture: logging_mts@120x36 -> contains="25i"`
- FAIL **f6_path** `[f6_path] capture: library_deep_clip -> contains="…STREAM/00000.MTS", not_contains="STREA…"`: F6: a deep clip shows as …STREAM/00000.MTS at 120x36
  - missing '…STREAM/00000.MTS'
- PASS **f6_note** `[f6_note] capture: library_deep_clip -> not_regex="later pas([^s]|$)"`: F6: the export note wraps, not cut (CONFIRM the note is on this screen)

Captures: cap-c07-dash-120x36.txt, cap-c07-dash-150x42.txt, cap-c07-library_deep_clip-120x36.txt, cap-c07-logging_mts-120x36.txt, cap-c07-logging_mts-150x42.txt, cap-c07-wait-120x36_3.txt

### C08 F4 Logging reopen asks; F7 status message (admin TUI): NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C09 F5 Encoder during a job (admin TUI): NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C10 F8 one log line per new event file: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C11 F9 ffprobe line on serihopper: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C12 Set up magvault-producer: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C13 Producer refusals: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes): NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C15 Scrub, CRC, dmesg: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


### C16 End state: NOT RUN

**Notes:** stopped at the first blocking FAIL (C07)


## Screen review

Every capture is listed. The runner checked the screen checks named in the plan; reading each screen for cut-off text, colours, wording and keys (testing guidelines s.11) is for a person: mark each line below.

- [ ] cap-c07-wait-150x42.txt (wait, 150x42): waited for 'server  ·  Dashboard': found
- [ ] cap-c07-dash-150x42.txt (dash, 150x42)
- [ ] cap-c07-dash-120x36.txt (dash, 120x36)
- [ ] cap-c07-wait-150x42_2.txt (wait, 150x42): waited for 'server  ·  Logging': found
- [ ] cap-c07-wait-150x42_3.txt (wait, 150x42): waited for '00000.MTS': found
- [ ] cap-c07-logging_mts-150x42.txt (logging_mts, 150x42)
- [ ] cap-c07-logging_mts-120x36.txt (logging_mts, 120x36)
- [ ] cap-c07-wait-150x42_4.txt (wait, 150x42): waited for 'server  ·  Dashboard': found
- [ ] cap-c07-wait-120x36.txt (wait, 120x36): waited for 'server  ·  Library': found
- [ ] cap-c07-wait-120x36_2.txt (wait, 120x36): waited for '00000.MTS': found
- [ ] cap-c07-library_deep_clip-120x36.txt (library_deep_clip, 120x36)
- [ ] cap-c07-wait-120x36_3.txt (wait, 120x36): waited for 'server  ·  Dashboard': found

## Findings

1. C07 check f6_path failed: missing '…STREAM/00000.MTS'. *Fix:* (for a person to write)

## sha256s

| Step | Check | sha256 |
|---|---|---|
| - | none recorded | - |

## Backup location

/home/magvault/backup-20261216-pre9b5eca9/ and the ZFS snapshot wildraid/magvault/db@pre-9b5eca9.

## Secret check

no secrets were loaded in this run; 17 output files

## Summary (written by the model, commentary only)

The retest is nowhere near closed out: of the steps listed, only C06 and C07 were selected, and C08 through C16 were not run at all. C06 passed, covering the F2 re-ingest of the FS5 job from serihopper. C07 failed on the screens as llmtest, which covers F2 25i in Logging and F6 Library at 120x36, so that failure needs a human's attention before any conclusion is drawn. F1 (C03–C05), F4 and F7 (C08), F5 (C09), F8 (C10), F9 (C11), the producer refusal (C12–C13), the scrub/CRC/dmesg pass (C15) and the end state (C16) are all still unverified. The mirror zmag on ZC20L911 and 314AKTRKFWCC (C14) remains gated on Wium's yes, a human decision that has not been given.

