# Phase 5 hardware test on serval

**Status: FAIL (blocking FAIL at P17).** 19 PASS, 1 FAIL, 12 NOT RUN. Every verdict below comes from runner checks, not from the model.

- **Server:** serval (192.168.103.251). **Client:** the magvault-client VM on dora (in place of serihopper), driven by the runner.
- **Commit under test:** caa16e6 (the head of main at the start). **Plan:** docs/tests/plan-phase5-serval.md.
- **Times:** log lines and event files carry UTC (Z).
- **Run:** finished 2026-12-18T23:42:18+00:00, 13 min 40 s of work, 60 min waiting for people
- **Plan:** magvault_phase5_serval (mode read_only)
- **Model:** qwen4-35b-a3b-ud-q4_k_xl, commentary only (0 turns). Transcript: magvault_phase5_serval_20261218_202120.jsonl
- **Segment 1:** 2026-12-18T20:21:25+00:00 to 2026-12-18T20:53:20+00:00, new run; ended: stopped at the first blocking FAIL (P03)
- **Segment 2:** 2026-12-18T20:58:18+00:00 to 2026-12-18T21:15:19+00:00, resumed at P03 (kept: P00, P01, P02); ended: stopped at the first blocking FAIL (P07a)
- **Segment 3:** 2026-12-18T21:29:39+00:00 to 2026-12-18T21:33:36+00:00, resumed at P07a (kept: P00, P01, P02, P03, P04, P05, P06); ended: stopped at the first blocking FAIL (P08)
- **Segment 4:** 2026-12-18T22:03:13+00:00 to 2026-12-18T22:05:31+00:00, resumed at P07a (kept: P00, P01, P02, P03, P04, P05, P06); the plan file changed since the last segment (6ace8863deed -> 8218c7ff1df5); ended: stopped at the first blocking FAIL (P07b)
- **Segment 5:** 2026-12-18T22:06:02+00:00 to 2026-12-18T22:06:57+00:00, resumed at P07b (kept: P00, P01, P02, P03, P04, P05, P06, P07a); ended: stopped at the first blocking FAIL (P07b)
- **Segment 6:** 2026-12-18T22:07:25+00:00 to 2026-12-18T22:23:35+00:00, resumed at P07b (kept: P00, P01, P02, P03, P04, P05, P06, P07a); ended: stopped at the first blocking FAIL (P17)
- **Segment 7:** 2026-12-18T22:39:21+00:00 to 2026-12-18T22:39:42+00:00, resumed at P17 (kept: P00, P01, P02, P03, P04, P05, P06, P07a, P07b, P08, P09, P09b, P10, P11, P12, P13, P14, P15, P16); ended: stopped at the first blocking FAIL (P17)
- **Segment 8:** 2026-12-18T23:41:14+00:00 to 2026-12-18T23:42:18+00:00, resumed at P17 (kept: P00, P01, P02, P03, P04, P05, P06, P07a, P07b, P08, P09, P09b, P10, P11, P12, P13, P14, P15, P16); ended: stopped at the first blocking FAIL (P17)
- **Client VM (dora):** vm start rc 0: started ssh up; vm hostname rc 0: magvault-client; vm stop rc 0: shut off; vm revert rc -: skipped: the run stopped; it reverts at the start of the next new run
- **latest_log:** the newest /srv/magvault/logs/YYYY-MM-DD.log on the target, chosen again right before each check that reads it

## Rules kept

- Out of bounds, not touched: wildraid and its drives (YGJ84SWA, YGK4DNBA), sshd configuration, ~magvaultclient/.ssh/authorized_keys, WireGuard, elever, production hosts, the OS disk except the files the steps name.
- No zpool import, zpool export or zfs destroy by hand; imports and ejects went through the TUI or magvault zmags. P24's snapshot was the one typed zfs command.
- No path.conf root was changed. The sudo password went only into magvault's popup, its hidden prompt, or MV_SUDO_PW in P22.
- No private key in a capture, the report or the runner's logs: the runner only ever reads a test key's public half and its fingerprint.
- Every command and key went through the allowlist on goofy and again on serval: 18 commands, 211 check commands, 0 scripted TUI actions, 0 model TUI calls; 0 refused.
- No `zpool import`, `zfs destroy`, sshd, authorized_keys or /dev/sdX in any command or typed text (refused in every mode, on both ends).
- No stored secret was used in this run.
- Human stop at P00 (manual step): **done** after 885 s.
- Human stop at P01 (manual step): **done** after 600 s.
- Human stop at P03 (manual step): **done** after 60 s.
- Human stop at P03 (manual step): **done** after 50 s.
- Human stop at P04 (manual step): **done**, verdict PASS after 110 s.
- Human stop at P05 (manual step): **done**, verdict PASS after 615 s.
- Human stop at P06 (manual step): **done**, verdict PASS after 115 s.
- Human stop at P07b (manual step): **done**, verdict PASS after 60 s.
- Human stop at P08 (manual step): **done**, verdict PASS after 120 s.
- Human stop at P07b (manual step): **done**, verdict PASS after 110 s.
- Human stop at P07b (manual step): **done**, verdict PASS after 15 s.
- Human stop at P07b (manual step): **done**, verdict PASS after 15 s.
- Human stop at P08 (manual step): **done**, verdict PASS after 105 s.
- Human stop at P09 (manual step): **done**, verdict PASS after 75 s.
- Human stop at P10 (manual step): **done**, verdict PASS after 225 s.
- Human stop at P11 (manual step): **done**, verdict PASS after 95 s.
- Human stop at P12 (manual step): **done**, verdict PASS after 85 s.
- Human stop at P13 (manual step): **done**, verdict PASS after 110 s.
- Human stop at P14 (manual step): **done**, verdict PASS after 35 s.
- Human stop at P15 (manual step): **done**, verdict PASS after 70 s.
- Human stop at P16 (manual step): **done**, verdict PASS after 45 s.

## Slips

None recorded (by the runner, by op_run.py, or with run.sh slip).

## Results

| Step | Result | Verdict from | Model said | Checks | Human stop |
|---|---|---|---|---|---|
| P00 Backup and snapshot | PASS | runner checks | - | 2/2 | done |
| P01 Build and install; the client VM's magvault | PASS | runner checks | - | 6/6 | done |
| P02 Start state (read-only) | PASS | runner checks | - | 8/8 | - |
| P03 Close-out finding 1: bob deinterlacing | PASS | runner checks | - | 3/3 | done |
| P04 Close-out finding 6: Encoder side panel | PASS | a person | - | - | done, PASS |
| P05 Close-out findings 7, 8, 11: Zmag manager | PASS | a person + runner checks | - | 2/2 | done, PASS |
| P06 Close-out findings 10, 12, 13: Logging and setup | PASS | a person + runner checks | - | 1/1 | done, PASS |
| P07a keys: a test key pair in the client VM | PASS | runner checks | - | 2/2 | - |
| P07b keys: list and add | PASS | a person + runner checks | - | 1/1 | done, PASS |
| P08 keys: generate, used through the real sshd | PASS | a person + runner checks | - | 3/3 | done, PASS |
| P09 keys: revoke | PASS | a person + runner checks | - | 2/2 | done, PASS |
| P09b keys: the VM's test keys shredded | PASS | runner checks | - | 1/1 | - |
| P10 Key module screen | PASS | a person | - | - | done, PASS |
| P11 Profile Editor: camera | PASS | a person | - | - | done, PASS |
| P12 Profile Editor: encoder, new and duplicate | PASS | a person + runner checks | - | 1/1 | done, PASS |
| P13 A saved profile encodes | PASS | a person + runner checks | - | 2/2 | done, PASS |
| P14 magvault profiles | PASS | a person + runner checks | - | 1/1 | done, PASS |
| P15 magvault logging (server) | PASS | a person + runner checks | - | 2/2 | done, PASS |
| P16 mags and exports (server) | PASS | a person + runner checks | - | 3/3 | done, PASS |
| P17 mags and exports from the client VM, through the real SSH gate | FAIL | runner checks | - | 4/5 | - |
| P18 Logging and Library screens with the new data | NOT RUN | runner | - | - | - |
| P19 bins, logs, settings (read) | NOT RUN | runner | - | - | - |
| P19b logs --follow and the settings refusals | NOT RUN | runner | - | - | - |
| P20 magvault zmags: views and requests | NOT RUN | runner | - | - | - |
| P21 zmags: root actions with the hidden prompt | NOT RUN | runner | - | - | - |
| P22 zmags: eject and import from the command line, the password on stdin | NOT RUN | runner | - | - | - |
| P23 zmags new: refusals only | NOT RUN | runner | - | - | - |
| P24 zmags snapshots | NOT RUN | runner | - | - | - |
| P25 Producer | NOT RUN | runner | - | - | - |
| P26 Screen tour | NOT RUN | runner | - | - | - |
| P27 End state (runner) | NOT RUN | runner | - | - | - |
| P27b End state (person) | NOT RUN | runner | - | - | - |

### P00 Backup and snapshot: PASS

- PASS **snap** `[snap] run: zfs list -t snapshot -o name -r wildraid/magvault/db -> contains="wildraid/magvault/db@pre-caa16e6"`
  - value: `NAME | wildraid/magvault/db@pre-7e19732 | wildraid/magvault/db@pre-78837b2 | wildraid/magvault/db@pre-5a74744 | wildraid/magvault/db@pre-9b5eca9 | wildraid/magvault/db@golden | wildraid/magvault/db@pr ...`
- PASS **old_bin** `[old_bin] run: sha256sum /usr/local/bin/magvault -> sha256="4f2ff7b0"`: still the 9b5eca9 build before the install
  - value: `4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518`

### P01 Build and install; the client VM's magvault: PASS

- PASS **active** `[active] run: systemctl is-active magvault-serve -> regex="^active$"`
  - value: `active`
- PASS **new_bin** `[new_bin] run: sha256sum /usr/local/bin/magvault -> regex="^[0-9a-f]{64} ", not_regex="^4f2ff7b0"`: /usr/local/bin/magvault at caa16e6
  - value: `2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce`
- PASS **helper** `[helper] run: sha256sum /usr/lib/magvault/magvault-helper -> regex="^[0-9a-f]{64} "`
  - value: `0c7de05362e38ec7de4ecbf16881c2abc06a38360cf2111e8a7bf1278ebfa6f9`
- PASS **client_bin** `[client_bin] run: sha256sum /home/mvtest/mvclient-serval-bin/magvault -> same_as="new_bin"`: the VM's magvault is the same file as serval's
  - value: `2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce`
- PASS **help_short** `[help_short] run: magvault --help -> count={"regex": "^", "op": "<", "value": 45}`: the top help is under 45 lines
  - value: `43`
- PASS **help_lists** `[help_lists] run: magvault --help -> regex=["^  keys ", "^  logging ", "^  mags ", "^  exports ", "^  profiles ", "^  zmags ", "^  bins ", "^  logs ", "^  settings "]`
  - value: `magvault — archive and retrieval for camera media mags | USAGE | magvault [--config <dir>] <command> [options] | magvault <command> --help      purpose, flags and an example (or: magvault help <comman ...`

### P02 Start state (read-only): PASS

- PASS **pools** `[pools] run: zpool list -H -> regex=["^wildraid\\s", "^zmag-02\\s"]`: wildraid and zmag-02 (made in the close-out)
  - value: `wildraid	1.81T	950M	1.81T	-	-	0%	0%	1.00x	ONLINE	- | zmag-02	1.81T	24.1M	1.81T	-	-	0%	0%	1.00x	ONLINE	-`
- PASS **spares** `[spares] run: lsblk -d -o NAME,SERIAL,WWN,SIZE,TYPE -> regex=["ZC20L911\\s+0x5000c500a280b904\\s", "314AKTRKFWCC\\s+0x5000039aabb80159\\s"]`: zmag-02's drives by serial and WWN
  - value: `NAME  SERIAL               WWN                 SIZE TYPE | loop0                                         66.8M loop | loop1                                          1.5M loop | loop2                   ...`
- PASS **mirror** `[mirror] run: zpool status -P zmag-02 -> regex=["state: ONLINE", "wwn-0x5000c500a280b904", "wwn-0x5000039aabb80159"]`
  - value: `pool: zmag-02 | state: ONLINE | config: | NAME                                              STATE     READ WRITE CKSUM | zmag-02                                           ONLINE       0     0     0 |  ...`
- PASS **zmags** `[zmags] run: magvault zmags -> regex=["^zmag-02\\s", "^auto-backup  off$"]`
  - value: `zmag      role     where                             health    used / size           copies | zmag-01   backup   forgotten                                   2.8 GB                0 | zmag-02   primary ...`
- INFO **mags** `[mags] run: magvault mags --project ServalTest -> exit_code=0`: the mags with their state (recorded)
  - value: `mag                                           state       project | 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 warm        ServalTest | 20261127_ace0c607-94df-4398-af41-b57cb3505087 warm        Ser ...`
- INFO **queue** `[queue] run: magvault status -> exit_code=0`: the encoder queue (recorded)
  - value: `serve     serve down: not running | projects  1 open real · 0 temp (T) · 0 closed | encoder   0 job(s) queued`
- INFO **events** `[events] run: ls /srv/magvault/events -> count={"regex": "-\\d{8}-", "op": ">=", "value": 1}`: the number of event files (recorded)
  - value: `18`
- PASS **integrity** `[integrity] db_query: PRAGMA integrity_check -> expect_rows=[["ok"]]`
  - value: `[{"integrity_check": "ok"}]`

### P03 Close-out finding 1: bob deinterlacing: PASS

- PASS **args** `[args] run: ps -C ffmpeg -ww -o args -> regex="deinterlace_vaapi=mode=bob:rate=frame|bwdif=mode=send_frame"`: bob on the card (or the CPU route's bwdif)
  - value: `COMMAND | /usr/bin/ffmpeg -hide_banner -nostdin -y -loglevel error -hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi -i /srv/magvault/mags/20150101_3687d233-62b8-49d2-818 ...`
- PASS **done** `[done] run: grep -c 'dcc437a0.*done: ' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 1, "since_step_start": true}`
  - value: `1`
- PASS **proxy** `[proxy] run: ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=avg_frame_rate,nb_read_frames,field_order -of default=noprint_wrappers=1 /srv/magvault/proxies/db/20150101_3687d233-62b8-49d2-8180-e01d11ba6647/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS.mp4 -> regex=["^avg_frame_rate=25/1`: 25/1, 130 frames (the close-out had 127), progressive
  - value: `field_order=progressive | avg_frame_rate=25/1 | nb_read_frames=130`

### P04 Close-out finding 6: Encoder side panel: PASS


### P05 Close-out findings 7, 8, 11: Zmag manager: PASS

- PASS **import_steps** `[import_steps] run: grep -c 'Import the zmags on the attached drives: ' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 1, "since_step_start": true}`: finding 8: the safe-import steps are logged
  - value: `5`
- PASS **back** `[back] run: zpool status -P zmag-02 -> regex=["state: ONLINE", "wwn-0x5000c500a280b904", "wwn-0x5000039aabb80159"]`: zmag-02 is back, on the same two drives
  - value: `pool: zmag-02 | state: ONLINE | config: | NAME                                              STATE     READ WRITE CKSUM | zmag-02                                           ONLINE       0     0     0 |  ...`

### P06 Close-out findings 10, 12, 13: Logging and setup: PASS

- PASS **serve_back** `[serve_back] run: systemctl is-active magvault-serve -> regex="^active$"`: serve was started again
  - value: `active`

### P07a keys: a test key pair in the client VM: PASS

- PASS **fingerprint** `[fingerprint] from: commands[1] -> regex="^256 SHA256:\\S+ p5-add \\(ED25519\\)$"`: the fingerprint P07b compares with serval's
  - value: `256 SHA256:ARIIG2NAI2c3dU8FgnqCe3OxXkPBViwXmJ8XwFOEyE4 p5-add (ED25519)`
- PASS **pub** `[pub] from: commands[2] -> regex="^ssh-ed25519 \\S+ p5-add$"`: the public line to add on serval (the private half stays in the VM)
  - value: `ssh-ed25519 [REDACTED KEY] p5-add`

Commands:
- `[client] ssh-keygen -t ed25519 -N '' -f /home/mvtest/p5-add -C p5-add` rc=0
- `[client] ssh-keygen -lf /home/mvtest/p5-add.pub` rc=0
- `[client] cat /home/mvtest/p5-add.pub` rc=0

### P07b keys: list and add: PASS

- PASS **added** `[added] run: grep -c 'p5-add' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 1, "since_step_start": true}`: serve logged the key request
  - value: `1`

### P08 keys: generate, used through the real sshd: PASS

- PASS **key_file** `[key_file] run: ssh-keygen -lf /home/mvtest/p5-gen.key -> regex="SHA256:\\S+"`: the VM holds a key (its fingerprint only; the runner never reads the private key)
  - value: `256 SHA256:ewajSMiFt4mP9n/UAAxFVj/b8kEmkWTlwVimihe1oVA magvault:p5-gen (ED25519)`
- PASS **gate_login** `[gate_login] run: gate_ping /home/mvtest/p5-gen.key -> regex="magvault-gate ok"`: needs serval's sshd to use magvault authorized-keys: 60-magvault-keys.conf in live root and root_golden, confirmed 18 Dec 2026 by Courage
  - value: `magvault-gate ok p5-gen | serve alive`
- PASS **gate_line** `[gate_line] run: grep -c 'p5-gen' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 1, "since_step_start": true}`: serve logged the key-add for p5-gen. A gate login writes no INFO line: src/gate.rs queues `gate ping` at DEBUG only (written when serve's debug is on), so 2 was wrong (18 Dec 2026 run); gate_login proves the login
  - value: `1`

### P09 keys: revoke: PASS

- PASS **refused_now** `[refused_now] run: gate_ping /home/mvtest/p5-gen.key -> regex="Permission denied"`: sshd refuses the revoked key (sshd reads the Key module, confirmed 18 Dec 2026 by Courage)
  - value: `magvaultclient@192.168.103.251: Permission denied (publickey,password).`
- PASS **revoked** `[revoked] run: grep -c 'revoked' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 2, "since_step_start": true}`
  - value: `2`

### P09b keys: the VM's test keys shredded: PASS

- PASS **gone** `[gone] run: ls -1 /home/mvtest -> not_regex="^p5-"`
  - value: `mvclient-serval | mvclient-serval-bin`

Commands:
- `[client] shred -u /home/mvtest/p5-gen.key /home/mvtest/p5-add /home/mvtest/p5-add.pub` rc=0

### P10 Key module screen: PASS


### P11 Profile Editor: camera: PASS


### P12 Profile Editor: encoder, new and duplicate: PASS

- PASS **created** `[created] run: grep -c 'encoder profile p5-review created by' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 1, "since_step_start": true}`
  - value: `1`

### P13 A saved profile encodes: PASS

- PASS **qp** `[qp] run: ps -C ffmpeg -ww -o args -> contains="-qp 30"`: the job runs with the saved profile's qp
  - value: `COMMAND | /usr/bin/ffmpeg -hide_banner -nostdin -y -loglevel error -hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi -i /srv/magvault/mags/20150101_3687d233-62b8-49d2-818 ...`
- PASS **deleted** `[deleted] run: grep -c 'p5-review' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 2, "since_step_start": true}`: the job and the delete are logged
  - value: `4`

### P14 magvault profiles: PASS

- PASS **logged** `[logged] run: grep -c 'p5-cli' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 2, "since_step_start": true}`: the copy and the delete are logged
  - value: `2`

### P15 magvault logging (server): PASS

- INFO **list** `[list] run: magvault logging -> exit_code=0`: the logging list as llmtest (recorded)
  - value: `mag                                           project                   logged    complete | 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 ServalTest                0/2 | 20261127_ace0c607-94df-4398-a ...`
- PASS **mag_logged** `[mag_logged] run: ls /srv/magvault/events -> count={"regex": "mag-logged", "op": ">=", "value": 1}`: a mag-logged event file exists
  - value: `4`

### P16 mags and exports (server): PASS

- PASS **started** `[started] run: ls /srv/magvault/events -> count={"regex": "export-started", "op": ">=", "value": 1}`
  - value: `2`
- PASS **export** `[export] run: magvault exports show P5-cuts -> exit_code=0`
  - value: `export   P5-cuts | started  2026-12-18T22:22:54Z | clips (2) | 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 PDTV-FX6_3985.MXF             online | 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 PDTV-F ...`
- PASS **bin** `[bin] run: magvault bins show P5-cuts -> exit_code=0`
  - value: `export   P5-cuts | folder   /srv/magvault/bins/P5-cuts | in db    5f9fc53d-73c3-423a-989b-5be3e0beb5b5 | project  ServalTest (c3699b90-d699-46ea-80d3-a64f47f102be) | created  2026-12-18T22:22:48Z by m ...`

### P17 mags and exports from the client VM, through the real SSH gate: FAIL

- PASS **before** `[before] from: commands[1] -> contains="here: missing"`: the 320p proxies are not in the VM's cache yet
  - value: `mag      20150101_3687d233-62b8-49d2-8180-e01d11ba6647 | project  ServalTest | state    warm | PRIVATE/AVCHD/BDMV/STREAM/00000.MTS             320p ready  here: missing | PRIVATE/XDROOT/Clip/Clip0001. ...`
- PASS **after** `[after] from: commands[3] -> contains="here: local", not_contains="here: missing"`: pulled over rsync through the gate
  - value: `mag      20150101_3687d233-62b8-49d2-8180-e01d11ba6647 | project  ServalTest | state    warm | PRIVATE/AVCHD/BDMV/STREAM/00000.MTS             320p ready  here: local | PRIVATE/XDROOT/Clip/Clip0001.MX ...`
- PASS **pulled** `[pulled] run: magvault logs --module library --lines 20 -> regex="pulled \\d+ proxies of "`
  - value: `2026-12-18T23:41:51Z  INFO   library   export-add: PRIVATE/XDROOT/Clip/Clip0003.MXF added to P5-cuts (3 clip(s)) | 2026-12-18T23:41:43Z  INFO   library   pulled 4 proxies of 20150101_3687d233-62b8-49d ...`
- PASS **export_add** `[export_add] run: magvault logs --lines 50 -> contains="export-add"`
  - value: `2026-12-18T23:41:51Z  INFO   library   export-add: PRIVATE/XDROOT/Clip/Clip0003.MXF added to P5-cuts (3 clip(s)) | 2026-12-18T23:41:43Z  INFO   library   pulled 4 proxies of 20150101_3687d233-62b8-49d ...`
- FAIL **server_sees_it** `[server_sees_it] run: magvault exports show P5-cuts -> contains="PRIVATE/XDROOT/Clip/Clip0003.MXF"`: the clip the client added is on serval's export
  - value: `export   P5-cuts | started  2026-12-18T22:22:54Z | clips (3) | 20150101_3687d233-62b8-49d2-8180-e01d11ba6647 Clip0003.MXF                  online | 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 PDTV-F ...`
  - missing 'PRIVATE/XDROOT/Clip/Clip0003.MXF'

Commands:
- `[client] magvault mags --project ServalTest` rc=0
- `[client] magvault mags show 20150101_3687d233-62b8-49d2-8180-e01d11ba6647` rc=0
- `[client] magvault mags pull 20150101_3687d233-62b8-49d2-8180-e01d11ba6647` rc=0
- `[client] magvault mags show 20150101_3687d233-62b8-49d2-8180-e01d11ba6647` rc=0
- `[client] magvault exports show P5-cuts` rc=0
- `[client] magvault exports add P5-cuts 20150101_3687d233-62b8-49d2-8180-e01d11ba6647 PRIVATE/XDROOT/Clip/Clip0003.MXF` rc=0

### P18 Logging and Library screens with the new data: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P19 bins, logs, settings (read): NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P19b logs --follow and the settings refusals: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P20 magvault zmags: views and requests: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P21 zmags: root actions with the hidden prompt: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P22 zmags: eject and import from the command line, the password on stdin: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P23 zmags new: refusals only: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P24 zmags snapshots: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P25 Producer: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P26 Screen tour: NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P27 End state (runner): NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


### P27b End state (person): NOT RUN

**Notes:** stopped at the first blocking FAIL (P17)


## Screen review

No screens were captured.

## Findings

1. P17 check server_sees_it failed: missing 'PRIVATE/XDROOT/Clip/Clip0003.MXF'. *Fix:* (for a person to write)

## sha256s

| Step | Check | sha256 |
|---|---|---|
| P00 | old_bin still the 9b5eca9 build before the install | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518 |
| P01 | new_bin /usr/local/bin/magvault at caa16e6 | 2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce |
| P01 | helper  | 0c7de05362e38ec7de4ecbf16881c2abc06a38360cf2111e8a7bf1278ebfa6f9 |
| P01 | client_bin the VM's magvault is the same file as serval's | 2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce |

## Backup location

/home/magvault/backup-20261219-precaa16e6/ and the ZFS snapshot wildraid/magvault/db@pre-caa16e6.
- P00 snap: present ()

## Secret check

no secrets were loaded in this run; 40 output files

## Summary (written by the model, commentary only)

Phase 5 on serval is not closed. P00 through P16 all passed, covering the backup and snapshot, build and install, the read-only start state, close-out findings 1, 6, 7, 8, 10, 11, 12 and 13, the full key lifecycle (test pair, list and add, generate through the real sshd, revoke, shred, Key module screen), the Profile Editor for camera and encoder including duplicate, a saved profile encoding, and the server-side magvault profiles, logging, and mags and exports. P17, mags and exports from the client VM through the real SSH gate, failed, and that failure needs a human's attention before anything downstream can be trusted. P18 through P27b were not run: the Logging and Library screens, bins/logs/settings reads, logs --follow and the settings refusals, the zmags views, requests, root actions with the hidden prompt, eject and import with the password on stdin, zmags new refusals, zmags snapshots, Producer, and the screen tour, followed by the end state by runner and by person.

