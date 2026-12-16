# Serval close-out at 9b5eca9: the 5a74744 fixes, the producer refusal, a mirror zmag

**Status: PASS, partial run (only C14, C15, C16).** 3 PASS, 14 NOT SELECTED. Every verdict below comes from runner checks, not from the model.

- **Server:** serval (192.168.103.251), pool wildraid (mirror of YGJ84SWA and YGK4DNBA). **Client:** serihopper (192.168.103.248), driven by a person, not by the runner.
- **Commit under test:** 9b5eca9 (main). **Baseline:** docs/tests/serval-gpu-events-5a74744-20261213.md.
- **Times:** log lines and event files carry UTC (Z).
- **Run:** finished 2026-12-16T00:39:08+00:00, 0 min 39 s of work, 1 min waiting for people
- **Plan:** magvault_closeout_9b5eca9 (mode read_only)
- **Model:** qwen4-35b-a3b-ud-q4_k_xl, commentary only (0 turns). Transcript: magvault_closeout_9b5eca9_20261216_003653.jsonl
- **Captures:** magvault_closeout_9b5eca9_20261216_003653/captures/ (0 files, index.md beside them)

## Rules kept

- Out of bounds, not touched: wildraid's drives, the OS SSD (apart from /home/serval/ test files), sshd, WireGuard, elever, production hosts.
- No zpool import by hand in any form; the only import is the Zmag manager's i in C14. Auto-backup stayed off.
- The spares ZC20L911 and 314AKTRKFWCC were written only in C14, after Wium's yes in this session.
- Privileged and client steps were done by a person at a human stop; the runner checked their results read-only.
- Every command and key went through the allowlist on goofy and again on serval: 0 commands, 13 check commands, 0 scripted TUI actions, 0 model TUI calls; 0 refused.
- No `zpool import`, `zfs destroy`, sshd, authorized_keys or /dev/sdX in any command or typed text (refused in every mode, on both ends).
- No stored secret was used in this run.
- tmux: only this run's own llm_ sessions on the llm_runner socket; all closed at the end.
- Human stop at C14 (manual step): **done**, verdict PASS after 35 s.
- Human stop at C15 (manual step): **done** after 60 s.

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
| C06 F2 ingest FS5 again from serihopper | NOT SELECTED | runner | - | - | - |
| C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36 | NOT SELECTED | runner | - | - | - |
| C08 F4 Logging reopen asks; F7 status message (admin TUI) | NOT SELECTED | runner | - | - | - |
| C09 F5 Encoder during a job (admin TUI) | NOT SELECTED | runner | - | - | - |
| C10 F8 one log line per new event file | NOT SELECTED | runner | - | - | - |
| C11 F9 ffprobe line on serihopper | NOT SELECTED | runner | - | - | - |
| C12 Set up magvault-producer | NOT SELECTED | runner | - | - | - |
| C13 Producer refusals | NOT SELECTED | runner | - | - | - |
| C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes) | PASS | a person + runner checks | - | 7/7 | done, PASS |
| C15 Scrub, CRC, dmesg | PASS | runner checks | - | 1/1 | done |
| C16 End state | PASS | runner checks | - | 5/5 | - |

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


### C06 F2 ingest FS5 again from serihopper: NOT SELECTED

**Notes:** not in --only


### C07 Screens as llmtest; F2 25i in Logging, F6 Library at 120x36: NOT SELECTED

**Notes:** not in --only


### C08 F4 Logging reopen asks; F7 status message (admin TUI): NOT SELECTED

**Notes:** not in --only


### C09 F5 Encoder during a job (admin TUI): NOT SELECTED

**Notes:** not in --only


### C10 F8 one log line per new event file: NOT SELECTED

**Notes:** not in --only


### C11 F9 ffprobe line on serihopper: NOT SELECTED

**Notes:** not in --only


### C12 Set up magvault-producer: NOT SELECTED

**Notes:** not in --only


### C13 Producer refusals: NOT SELECTED

**Notes:** not in --only


### C14 Mirror zmag on ZC20L911 and 314AKTRKFWCC (only after Wium's yes): PASS

- PASS **copied** `[copied] run: grep -c -E 'zmag +[^ ]+ copied to zmag-[0-9]+ and verified [(]copy 1[)]' /srv/magvault/logs/2026-12-16.log -> number={"op": ">=", "value": 1}`: the copy line (zmag copy job)
  - value: `1`
- PASS **copy_event** `[copy_event] run: ls /srv/magvault/events -> count={"regex": "zmag-copy-done", "op": ">=", "value": 1}`
  - value: `1`
- PASS **copy_event_line** `[copy_event_line] run: grep -c -E 'events +event [0-9]+ zmag-copy-done written: ' /srv/magvault/logs/2026-12-16.log -> number={"op": ">=", "value": 1}`
  - value: `1`
- PASS **imported_again** `[imported_again] run: zpool list -H -> regex="^zmag-[0-9]+\\s"`: a zmag pool is imported at the end
  - value: `wildraid	1.81T	948M	1.81T	-	-	0%	0%	1.00x	ONLINE	- | zmag-02	1.81T	24.0M	1.81T	-	-	0%	0%	1.00x	ONLINE	-`
- PASS **mirror** `[mirror] run: zpool status -P -> regex=["mirror-0", "wwn-0x5000c500a280b904", "wwn-0x5000039aabb80159"], not_regex="/dev/sd[a-z]+\\s"`: mirror-0 with both by-id paths (magvault uses wwn- ids: ZC20L911 = 0x5000c500a280b904, 314AKTRKFWCC = 0x5000039aabb80159; operator fix 16 Dec)
  - value: `pool: wildraid | state: ONLINE | scan: scrub repaired 0B in 00:00:07 with 0 errors on Sun Dec 13 16:42:30 2026 | config: | NAME                                              STATE     READ WRITE CKSUM  ...`
- PASS **props** `[props] run: zfs get -H recordsize,compression,atime,magvault:type,setuid,devices,exec,sharenfs,sharesmb -> regex=["^zmag-\\d+\\s+recordsize\\s+1M\\s", "^zmag-\\d+\\s+compression\\s+lz4\\s", "^zmag-\\d+\\s+atime\\s+off\\s", "^zmag-\\d+\\s+magvault:type\\s+zmag\\s", "^zmag-\\d+\\s+setuid\\s+off\\s", `: the fixed and safe properties of the zmag's top dataset
  - value: `wildraid	recordsize	128K	default | wildraid	compression	lz4	local | wildraid	atime	off	local | wildraid	magvault:type	-	- | wildraid	setuid	on	default | wildraid	devices	on	default | wildraid	exec	on	 ...`
- PASS **mount** `[mount] run: ls -l /mnt/zmags -> regex="^d\\S+\\s+\\d+\\s+magvault\\s+\\S+\\s.*zmag-\\d+$"`: mounted at /mnt/zmags/<name>, owned by magvault
  - value: `total 0 | drwxr-xr-x 3 magvault magvault 4 Dec 16 00:33 zmag-02`

### C15 Scrub, CRC, dmesg: PASS

- PASS **scrub** `[scrub] run: zpool status wildraid -> regex=["scrub repaired 0B .* with 0 errors", "state: ONLINE", "errors: No known data errors"]`
  - value: `pool: wildraid | state: ONLINE | scan: scrub repaired 0B in 00:00:09 with 0 errors on Wed Dec 16 00:38:24 2026 | config: | NAME                        STATE     READ WRITE CKSUM | wildraid             ...`

### C16 End state: PASS

- PASS **active** `[active] run: systemctl is-active magvault-serve -> regex="^active$"`
  - value: `active`
- PASS **integrity** `[integrity] db_query: PRAGMA integrity_check -> expect_rows=[["ok"]]`
  - value: `[{"integrity_check": "ok"}]`
- PASS **outbox** `[outbox] db_query: SELECT COUNT(*) AS n FROM event_outbox -> expect_rows=[[0]]`
  - value: `[{"n": 0}]`
- PASS **snap** `[snap] run: zfs list -t snapshot -o name -r wildraid/magvault/db -> contains="wildraid/magvault/db@pre-9b5eca9"`
  - value: `NAME | wildraid/magvault/db@pre-7e19732 | wildraid/magvault/db@pre-78837b2 | wildraid/magvault/db@pre-5a74744 | wildraid/magvault/db@pre-9b5eca9`
- PASS **errors_journal** `[errors_journal] run: journalctl -u magvault-serve -p err --since today -> contains="-- No entries --"`: no error lines from serve today
  - value: `-- No entries --`

## Screen review

No screens were captured.

## Findings

None from the runner checks.

## sha256s

| Step | Check | sha256 |
|---|---|---|
| - | none recorded | - |

## Backup location

/home/magvault/backup-20261216-pre9b5eca9/ and the ZFS snapshot wildraid/magvault/db@pre-9b5eca9.
- C16 snap: present ()

## Secret check

no secrets were loaded in this run; 6 output files

## Summary (written by the model, commentary only)

The retest at magvault 9b5eca9 is not closed out: only the last three steps ran, and all three passed — C14 mirror zmag on ZC20L911 and 314AKTRKFWCC (run after Wium's yes), C15 scrub, CRC and dmesg, and C16 end state. Every other step was not selected, so no verdict exists for them. That leaves the build/install/restart and start-state checks (C00–C02), the F1–F9 verifications (C03–C11, including the FX6 and FS5 requeues, the proxy, the serihopper re-ingest, the screens, the Logging reopen asks, the encoder status, the log-line and ffprobe checks) and the producer setup and refusal checks (C12–C13) unverified. A human needs to decide whether to run the remaining steps or to accept the retest without them, since the fixes and the producer refusal are the substance of the closeout and no person verdicts are recorded either.

