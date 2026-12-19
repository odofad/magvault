# Phase 5 on serval, 18 Dec 2026: what was seen at the manual steps

Companion to `phase5_serval_20261218_run_report.md`, the runner's own report for run
`magvault_phase5_serval_20261218_202120`. That report leaves the person steps P04, P05, P06, P07b and P08 with
only their runner checks, and says "No screens were captured". This file holds the observations made at those
steps by Courage, who drove them for Wium. Times are UTC, as serval writes them; SAST is UTC+2.

The TUI was the server TUI run as `magvault` (admin) in a tmux session on serval. The lines below are copied
from `tmux capture-pane` output and from command output. Blank screen rows are left out.

## P04 Close-out finding 6: Encoder side panel (verdict PASS)

Job dcc437a0 was requeued so a job was running, then `t` in the TUI. At both sizes the device line
`GPU · default-320p-gpu · /dev/dri/ren…` is cut with … on one line and does not wrap. Status `running`.

150x42, 21:02:18 UTC (empty rows removed):

~~~
 MAGVAULT  ·  server  ·  Encoder  ·  magvault · admin                                                                                  server running
╔ Queue · running · depth 0 ═══════════════════════════════════════════════════════════════════════════════╗┌ Selected job ──────────────────────────┐
║ Active                                                                                                   ║│                                        │
║ ▶ 320p   20150101_3687d233-62b8-49d2-8180-e01d11ba6647  ServalTest  default-320p-gpu                     ║│  320p job dcc437a0                     │
║     ██████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  25%  1/4 clip(s)                                           ║│  Mag      20150101_3687d233-62b8-49d2-…│
║                                                                                                          ║│  Project  ServalTest                   │
║ Finished (latest)                                                                                        ║│  Profile  default-320p-gpu             │
║   320p   20261127_f695903c-12dc-4b78-bdad-6d8043aa8891  ServalTest  default-320p-gpu  · done 16/12 00:24 ║│  Clips    1 of 4                       │
║   320p   20261127_ace0c607-94df-4398-af41-b57cb3505087  ServalTest  default-320p-gpu  · done 16/12 00:23 ║│  Status   running                      │
║   320p   20150101_80148198-e85e-4c12-aff6-963fe351f86e  ServalTest  default-320p-gpu  · done 16/12 00:15 ║│  Priority +0                           │
║   320p   20150101_3e6c5b1f-7e90-4c44-8084-08675c3c827a  ServalTest  default-320p-gpu  · done 13/12 16:36 ║│  Output   …62b8-49d2-8180-e01d11ba6647/│
║                                                                                                          ║│  Runs     7                            │
║                                                                                                          ║│  Encoder                               │
║                                                                                                          ║│  GPU · default-320p-gpu · /dev/dri/ren…│
║                                                                                                          ║│  320p CPU  default-320p                │
║                                                                                                          ║│  320p GPU  default-320p-gpu            │
║                                                                                                          ║│  Rules: aspect kept, exact fps,        │
║                                                                                                          ║│  no audio downmix.                     │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────┘
 ↑↓ job · n new job · p pause/resume · r retry · c cancel · u re-queue · +/- priority · e profiles · Esc
~~~

120x36, 21:02:21 UTC, job still running (empty rows removed):

~~~
 MAGVAULT  ·  server  ·  Encoder  ·  magvault · admin                                                    server running
╔ Queue · running · depth 0 ═════════════════════════════════════════════════╗┌ Selected job ──────────────────────────┐
║ Active                                                                     ║│                                        │
║ ▶ 320p   20150101_3687d233-62b8-49d2-8180-e01d11ba6647  ServalTest  default║│  320p job dcc437a0                     │
║     ██████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  25%  1/4 clip(s)             ║│  Mag      20150101_3687d233-62b8-49d2-…│
║                                                                            ║│  Project  ServalTest                   │
║ Finished (latest)                                                          ║│  Profile  default-320p-gpu             │
║   320p   20261127_f695903c-12dc-4b78-bdad-6d8043aa8891  ServalTest  default║│  Clips    1 of 4                       │
║   320p   20261127_ace0c607-94df-4398-af41-b57cb3505087  ServalTest  default║│  Status   running                      │
║   320p   20150101_80148198-e85e-4c12-aff6-963fe351f86e  ServalTest  default║│  Priority +0                           │
║   320p   20150101_3e6c5b1f-7e90-4c44-8084-08675c3c827a  ServalTest  default║│  Output   …62b8-49d2-8180-e01d11ba6647/│
║                                                                            ║│  Runs     7                            │
║                                                                            ║│  Encoder                               │
║                                                                            ║│  GPU · default-320p-gpu · /dev/dri/ren…│
║                                                                            ║│  320p CPU  default-320p                │
║                                                                            ║│  320p GPU  default-320p-gpu            │
║                                                                            ║│  Rules: aspect kept, exact fps,        │
║                                                                            ║│  no audio downmix.                     │
╚════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────┘
 ↑↓ job · n new job · p pause/resume · r retry · c cancel · u re-queue · +/- priority · e profiles · Esc
~~~

## P05 Close-out findings 7, 8, 11: Zmag manager (verdict PASS)

- Drives checked first: `sdb ZC20L911 0x5000c500a280b904`, `sdd 314AKTRKFWCC 0x5000039aabb80159`; zmag-02 ONLINE on both.
- 1. `z`, `n`, nothing marked:
  ~~~
   MAGVAULT  ·  server  ·  Zmag manager  ·  new zmag  ·  magvault · admin
  ║ drive      model      serial       size     state
  ║   no raw drives
  ║ 0 marked (2 to 12)
  ║ Pools already on the system (not listed, never touched):
  ║   wildraid  not a zmag, ignored
  │ Mark 2 to 12 drives (0 marked).
  ~~~
  Cancelled with Esc. No raw drives are offered.
- 2. `cargo test --lib zmag::create` in `/home/magvault/magvault` at caa16e6:
  ~~~
  test tui::server::zmag::create::tests::a_dual_ported_disk_is_one_row_and_mixed_sizes_are_used_at_the_smallest ... ok
  test tui::server::zmag::create::tests::a_new_zmag_from_four_raw_drives_in_raidz1 ... ok
  test tui::server::zmag::create::tests::the_layouts_offered_follow_the_marked_count ... ok

  test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 462 filtered out; finished in 0.25s
  ~~~
  The erase-warning wording, from `src/tui/server/zmag/create.rs`:
  ~~~
  [!] Drives {serial (device), ...} will be erased.
   This cannot be undone.
  ~~~
  and the F1 help: `creates it (asks for the sudo password): the marked drives are erased, the pool is`.
- 3. With zmag-02 selected, `x` opened the popup `Eject zmag-02 needs your sudo password.` The password was
  typed into that popup. Result: `zmag-02 ejected; its drives can be removed`, and the contents pane showed
  `zmag-02  primary · not plugged in · last seen 2026-12-18`. Log: `21:10:43Z Eject zmag-02 by magvault: zmag-02 ejected`.
  Then `i` opened `Import the zmags on the attached drives needs your sudo password.` Result: `zmag-02: imported`,
  contents pane `zmag-02  primary · local · ONLINE`. The safe-import steps were logged at 21:11:29Z, e.g.
  `Import the zmags on the attached drives: zmag-02: imported unmounted and off the boot list (-N, cachefile=none, -d /dev/disk/by-id)`.
- 4. `c` on `20150101_801481` (copies 0) with zmag-02 selected:
  ~~~
  21:12:17  │ queued 20150101_801481 → zmag-02 │
            copy of 20150101_80148198-e85e-4c12-aff6-963fe351f86e to zmag-02 (primary) queued: rsync of the whole mag, then a hash check
  later     │ No copy running. │
            │ last: 20150101_801481 → zmag-02 done │
            │ queued  nothing │
  ~~~
  Log: `21:12:26Z 20150101_80148198-e85e-4c12-aff6-963fe351f86e copied to zmag-02 and verified (copy 1)`.
  The status line changed from queued to done, but its wording is `last: <mag> → zmag-02 done`, not `copy of … to zmag-02 done`.

## P06 Close-out findings 10, 12, 13: Logging and setup (verdict PASS)

- 1. Header before: `server running`. After `systemctl stop magvault-serve`:
  ~~~
   MAGVAULT  ·  server  ·  Dashboard  ·  magvault · admin                    server not running: stopped at 2026-12-18T21:13:31Z
  ║  Server       not running: stopped at 2026-12-18T21:13:31Z
  ~~~
  After `systemctl start magvault-serve`: header `server running`, `Server  running`; `systemctl is-active` = `active`.
- 2. Logging, `c` on `20261127_f695903c-…` (0/2 logged):
  ~~~
  │  Mark the logging of 20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 complete with 0 of 2 clips    │
  │logged?                                                                                           │
  │  The unlogged clips stay as they are; c opens it again.                                          │
  ~~~
  `n` closed the question; the mag stayed `▶ 20261127_f695903c-12dc-4b… 0/2`, not marked done.
- 3. `/etc/magvault/config-dir` exists (`-rw-r--r-- root magvault-producer`, 22 bytes) and contains `/home/magvault/config`.
  `docs/phase2.md` Setup step 3, the observer note:
  ~~~
  #    This closes the database to every other account. Another read-only observer (a test
  #    runner, a monitoring account) needs its own read-only ACL, never the producer group:
  #    sudo setfacl -m u:<observer>:rx <db> && sudo setfacl -m u:<observer>:r <db>/magvault.sqlite
  ~~~

## P07b keys: list and add (verdict PASS)

- 1. `magvault keys` before:
  ~~~
  label                             type                  fingerprint
  serihopper                        ssh-ed25519           SHA256:H5NnrS4CzforCWboG6dAzubdKgjwPZ+5YPX7lvP250g
  magvault-client                   ssh-ed25519           SHA256:Oab+Hj2um8k2JZTL+ZRWMSKVqwd8sNhK0JIyf9ux0qc
  rafiki                            ssh-ed25519           SHA256:qFKQTzn6kKkKEkMup3u4F9H+5PxXxowtocFgY1mYpcw
  ~~~
  None of these was changed.
- 2. P07a's public line was read from the VM (`cat ~/p5-add.pub`), because the runner's evidence shows it
  redacted (`ssh-ed25519 [REDACTED KEY] p5-add`). A first attempt at copying the public line to serval wrote an
  empty file, because `sudo -S` shared stdin with `tee`; nothing was added, and the file was rewritten with `sudo -A`.
  `magvault keys add p5-add - < p5-add.pub`:
  ~~~
  adding p5-add (SHA256:Ejwn1N07Mlv0wmKlf69Waq4NnKRbqERe1L7flaXYI0s)
  client key p5-add added (SHA256:Ejwn1N07Mlv0wmKlf69Waq4NnKRbqERe1L7flaXYI0s)
  ~~~
  Same fingerprint as P07a. `keys` then listed `p5-add  ssh-ed25519  SHA256:Ejwn1N07Mlv0wmKlf69Waq4NnKRbqERe1L7flaXYI0s`.
- 3. `keys add p5-again` with the same file: `error: this key is p5-add's already` (rc 1).
- 4. `keys add "P5 Bad"`: `error: a label is lower-case letters, digits and -, at most 32` (rc 1).

## P08 keys: generate, used through the real sshd (first attempt: person verdict PASS, runner check gate_line FAIL; segment 6: PASS after the plan check was corrected)

- 1. `magvault keys generate p5-gen --out /etc/hostname`: `error: /etc/hostname exists already: choose another name` (rc 1).
  `keys` had no p5-gen.
- 2. `magvault keys generate p5-gen` on serval was piped through goofy straight into the VM
  (`umask 077; cat > ~/p5-gen.key`), with no file on serval or goofy. serval's stderr:
  `client key p5-gen added (SHA256:GaRsuNajwHv8zPOx/cl4HALh2Q/W03qT6uXbZj98LsA)`.
  The VM: `-rw------- mvtest mvtest 411 p5-gen.key`, `256 SHA256:GaRsuNajwHv8zPOx/cl4HALh2Q/W03qT6uXbZj98LsA magvault:p5-gen (ED25519)`.
  `grep -rl 'PRIVATE KEY' /home/magvault /etc/magvault /dev/shm` matched only source, test, docs and build
  files under `/home/magvault/magvault` that contain that text (`src/keys/handover.rs`, `src/tui/server/clientkeys/view.rs`,
  `tests/e2e-phase1.sh`, `tests/fake-bin/ssh-keygen`, docs, `target/debug/...`). No key file.
- 3. The runner's gate login from the VM: `magvault-gate ok p5-gen` / `serve alive`.
- 4. `keys generate p5-tty` in a tmux pane, answered `n`:
  ~~~
  client key p5-tty added (SHA256:9W4LC7he4fH3N/lIoGpGkgf3+fY5gK5kVGdoKXA5gpw)
  The private key above is shown once and not kept on the server. Copy it to the client now.
  Is it saved on the client? [y/N] n
  ~~~
  The pane and its scrollback were cleared and the session closed. The log:
  ~~~
  2026-12-18T21:32:37Z  INFO   keys      key-add by magvault: client key p5-tty added (SHA256:9W4LC7he4fH3N/lIoGpGkgf3+fY5gK5kVGdoKXA5gpw)
  2026-12-18T21:32:55Z  INFO   keys      key-revoke by magvault: client key p5-tty revoked (SHA256:9W4LC7he4fH3N/lIoGpGkgf3+fY5gK5kVGdoKXA5gpw); it can no longer log in
  ~~~
  `keys` afterwards has no p5-tty.
- The runner then failed `gate_line`: `grep -c 'p5-gen'` = 1, expected >= 2. The only p5-gen line is
  `2026-12-18T21:31:49Z  INFO   keys      key-add by magvault: client key p5-gen added (...)` (23:31:49 SAST).
  See `phase5_runner_bugs_20261218.md`.

## Left on serval

- `/home/magvault/p5-add.pub` (public half only, 88 bytes).
- p5-add and p5-gen are still registered in `magvault keys` (P09 revokes them).


---

# Continuation, 18–19 Dec 2026: segments 4–8 (P07a–P17)

Written by Courage. The runner report is `phase5_serval_20261218_run_report.md` (copied from goofy after segment 8).
Times are UTC; SAST is UTC+2. The observations below were made by Courage, driving the steps for Wium. No screen
captures were saved as files; the lines are from `tmux capture-pane` and command output. Private key bodies shown
by the Key module were redacted before being recorded. No password appears here.

## Runner and plan used from segment 4

- goofy's `runner.py` and `secrets_guard.py` from odofad/database `phase5_runner_fixes` 03bc5b7
  (sha256 `636bdc21…fafb` and `75965226…24a0`), replacing the 2-line P07a patch. Backups in
  `~/llm_runner_backup_20261218_pre_03bc5b7/`.
- Plan from main 4322df3 (sha256 `8218c7ff…`): P03 pause/requeue/resume, P07b reads the pub value, P08
  `gate_line` expects >= 1. `debug: on` was not enabled.
- Offline tests on the box against 03bc5b7 + 4322df3: 345 passed; `test_phase5_plan.py` 7 passed.
- Manual stops were answered headless with `./run.sh done latest <step> pass --typed DONE`.

## P05.4 footer: INCONCLUSIVE

Reason: "footer not captured after the copy; copy verified". No live re-check was made. The earlier notes above
recorded the Copies pane (`last: 20150101_801481 → zmag-02 done`) and serve's queued answer, but not the
bottom status line after the copy finished.

## P07a keys: a test key pair in the client VM (segment 4, PASS)

New key pair in the VM, fingerprint `SHA256:ARIIG2NAI2c3dU8FgnqCe3OxXkPBViwXmJ8XwFOEyE4`. `fingerprint` and `pub` passed.
The report still shows the `pub` value redacted (`ssh-ed25519 [REDACTED KEY] p5-add`); the public line was read
from the VM with `cat ~/p5-add.pub`.

## P07b keys: list and add (segment 6, PASS; person verdict PASS)

- Segment 4 attempt: the public line was not written to `/home/magvault/p5-add.pub` (`Permission denied`, the
  redirection ran outside the magvault shell), so nothing was added. The step was still answered pass, and the
  runner check failed (`added`: value 0). Slip, see below.
- Segment 5 attempt: p5-add was added correctly (`adding p5-add (SHA256:ARIIG2NAI2c3dU8FgnqCe3OxXkPBViwXmJ8XwFOEyE4)`,
  `client key p5-add added (…)`), but before the resumed runner had taken its baseline, so the check saw no new
  line and failed again. Slip, see below. p5-add was then revoked to start clean.
- Segment 6, after the runner was waiting at P07b:
  - `magvault keys` before: serihopper, magvault-client, rafiki.
  - add: `adding p5-add (SHA256:ARIIG2NAI2c3dU8FgnqCe3OxXkPBViwXmJ8XwFOEyE4)` / `client key p5-add added (…)`;
    `keys` listed p5-add with the same fingerprint.
  - `keys add p5-again`: `error: this key is p5-add's already` (rc 1).
  - `keys add "P5 Bad"`: `error: a label is lower-case letters, digits and -, at most 32` (rc 1).
  - Runner `added`: 1. PASS.

## P08 keys: generate, used through the real sshd (segment 6, PASS)

- 1. `keys generate p5-gen --out /etc/hostname`: `error: /etc/hostname exists already: choose another name` (rc 1); no p5-gen in `keys`.
- 2. `keys generate p5-gen` piped from serval through goofy into the VM (`umask 077; cat > ~/p5-gen.key`), no file on serval or goofy.
  Log: `2026-12-18T22:09:11Z … key-add by magvault: client key p5-gen added (SHA256:ewajSMiFt4mP9n/UAAxFVj/b8kEmkWTlwVimihe1oVA)`.
  `grep -rl 'PRIVATE KEY'` matched only source, test, docs and build files that contain that text; no key file.
- 3. Runner: `key_file` `SHA256:ewajSMiF…`, `gate_login` `magvault-gate ok p5-gen | serve alive`, `gate_line` 1 (plan check corrected in 4322df3, not a defect).
- 4. `keys generate p5-tty` in a tmux pane on serval, answered `n`. Log:
  `22:09:25Z key-add … p5-tty added (SHA256:CXl9BepA…)`, `22:09:41Z key-revoke … p5-tty revoked (…)`. The pane and scrollback were cleared.

## P09 keys: revoke (segment 6, PASS)

- Interactive `keys revoke p5-gen` asked `revoke p5-gen: that client can no longer log in. Go ahead? [y/N]`; `n` gave `error: not confirmed; nothing was done`, and p5-gen stayed.
- `keys revoke p5-gen </dev/null`: `error: revoke p5-gen: that client can no longer log in: add --yes to go ahead; nothing was done` (rc 1).
- `--yes`: `client key p5-gen revoked (SHA256:ewajSMiF…); it can no longer log in`, then the same for p5-add (`SHA256:ARIIG2NA…`).
- Runner: `refused_now` `Permission denied (publickey,password).`, `revoked` 2.

## P09b (segment 6, PASS)

The runner shredded `p5-gen.key`, `p5-add` and `p5-add.pub` in the VM; `ls -1 /home/mvtest` showed only `mvclient-serval` and `mvclient-serval-bin`.

## P10 Key module screen (segment 6, PASS)

- `k`: the key list showed serihopper, magvault-client, rafiki (3 keys).
- `g` `p5-tui-gen`: `Step 2 of 2 · write the private key out now`, fingerprint `SHA256:VYEr9/tKS9NhybkysQ4peoR85gIMDDAwg230ef2swJ8`,
  the private key shown (body lines replaced with `[redacted]` in the notes), footer `Esc instead: the private key is discarded and its public key revoked`.
- `Esc`: `private key for p5-tui-gen discarded, not written; its public key is revoked`, then `client key p5-tui-gen revoked (…)`.
- `p`: pasted a fresh `p5-paste` public key made in the VM (its private half shredded at once): `adding p5-paste (SHA256:fvCyVsKuTBRgAlTjlfuxqhQ/1PaSQZZCyHDN2Y6SElc): sent to serve`.
- `x` on p5-paste asked `Revoke this key?  Enter  Revoke    Esc  Cancel`. The first `y` did nothing (the prompt wants Enter); `x` then `Enter`
  revoked it: `client key p5-paste revoked (…)`.
- USB export not captured: no USB stick mounted on serval.
- Afterwards `magvault keys` listed only serihopper, magvault-client, rafiki.

## P11 Profile Editor: camera (segment 6, PASS)

- `magvault profiles --type camera`: 10 camera profiles, all `ok`; the editor's camera list matched, no amber rows.
- `sony-a7siii.cam`, `default_gamma` set to `HLG`: header `unsaved changes`, `✖ default_gamma must be one of gamma: S-Log3, S-Log2, S-Cinetone, Rec.709`,
  `Save blocked until valid.`. `Ctrl+S`: `save blocked: default_gamma must be one of gamma: S-…`. Same at 150x42 and 120x36.
- `Esc` then `n`: stayed in the editor with `unsaved changes`. `Esc` then `y`: left to the Dashboard.
- sha256 of `/home/magvault/config/cameras/sony-a7siii.cam` unchanged (`65727610…`).

## P12 Profile Editor: encoder, new and duplicate (segment 6, PASS)

- `t`, `e`: `default-320p-gpu.enc` shows `frame rate`, `aspect`, `audio channels` as `source (locked)`; pane 4
  `⚠ the 320p profile (magvault.conf, or its default): every new mag's proxies use it`.
- `Enter` on frame rate: `frame rate is always the source's, enforced at encod…`.
- `c` `p5-review`, qp 30, `Ctrl+S`: `encoder profile p5-review created by magvault: /home…`; the file kept 8 comment lines;
  `magvault profiles show p5-review` showed `qp 30`.
- crf 23 on p5-review: `✖ h264_vaapi is a VAAPI encoder: crf and preset are not used; use rate_control: qp (or bitrate)`, `save blocked: …`. `Esc`, `y`.
- Runner `created` 1.

## P13 A saved profile encodes (segment 6, PASS)

- Paused the encoder, `encoder new 20150101_3687d233… --profile p5-review --file PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`: `custom job 81a37d42 … queued`.
- Profile Editor pane 4: `⚠ used by 1 queued or running job(s)`; `x` asked `Delete p5-review.enc?` with `⚠ used by 1 queued or running job(s): they use the file as …`; cancelled with Esc.
- Cancelled 81a37d42 and queued `c69fc746` the same way, answered done, then resumed the encoder.
- Runner `qp`: ffmpeg line with `-c:v h264_vaapi -rc_mode CQP -qp 30` (try 3); `deleted` 4. p5-review deleted in the TUI with `x` `y`; `profiles` afterwards had no p5-* profile.

## P14 magvault profiles (segment 6, PASS)

- `profiles`: every file `ok`.
- `profiles set sony-a7siii default_gamma=HLG`: `error: not saved:` / `✖ default_gamma must be one of gamma: S-Log3, S-Log2, S-Cinetone, Rec.709` (rc 1); file sha256 unchanged.
- `profiles copy default-320p p5-cli height=540`, `show` (`height 540`), `delete p5-cli --yes`. Runner `logged` 2.
- `profiles new p5-cam --type camera`: `error: not saved:` / `✖ missing: file_formats, default_format, gamma, default_gamma, gamut, default_gamut` (rc 1).

## P15 magvault logging (server) (segment 6, PASS)

- Mag `20261127_f695903c-12dc-4b78-bdad-6d8043aa8891`, 0 of 2 clips logged.
- `logging set … XDROOT/Clip/PDTV-FX6_3985.MXF rating=4 "tags=p5; dusk" slow_motion=yes`: `saved rating, slow_motion, tags`; magcard.txt has the `# logging` line.
- `mood=calm`: `error: "mood" is not a logging field (…)`. `rating=9`: `error: …: rating 9 is not 1-5`.
- `complete </dev/null`: `error: mark the logging of … complete with 1 of 2 clips logged …: add --yes to go ahead; nothing was done`.
  `complete --yes`: `marked complete`; event `20261218T222159Z-00000024-mag-logged.txt`.
- `open --yes`: `marked open again`. `revert --yes`: `reverted to its mag card of 20261218-222157: 1 clip(s) changed`; `logging show` back to 0 of 2 clips.

## P16 mags and exports (server) (segment 6, PASS)

- `mags pull` on the server: `error: mags pull is for a client: the server has the proxies` (rc 1).
- `exports new P5-cuts --project ServalTest`; added `PDTV-FX6_3985.MXF` and `PDTV-FX6_3986.MXF` (not Clip0003.MXF); `exports start P5-cuts`:
  `export P5-cuts started: 2 warm clip(s) (the media copy comes later)`; event `20261218T222254Z-00000025-export-started.txt`; `bins show P5-cuts` showed `started  2026-12-18T22:22:54Z`.

## P17 mags and exports from the client VM, through the real SSH gate (runner FAIL, plan-check bug)

- Segment 6, 22:23:13: `magvault mags --project ServalTest` rc 1,
  `error: server gate refused \`library-projects\`: error: this needs the server config: add --config <server config dir> to this key's gate command`.
  Cause: sshd read the old hand-written `~magvaultclient/.ssh/authorized_keys` before the Key module's `AuthorizedKeysCommand`.
  Fixed by the approved sshd change below.
- Segment 7, 22:39:24: same command rc 1, `error: server gate refused \`library-projects\`: error: cannot read /home/magvault/config/path.conf: Permission denied (os error 13)`.
  Cause: `magvaultclient` could not traverse `/home/magvault`. Fixed by the approved ACL change below.
- Segment 8, 23:41:37–23:41:51, all six client commands rc 0:
  1. `magvault mags --project ServalTest`: the 5 ServalTest mags.
  2. `magvault mags show 20150101_3687d233…`: all 4 clips `320p ready  here: missing`.
  3. `magvault mags pull 20150101_3687d233…`: `pulled 4 proxies of 20150101_3687d233-62b8-49d2-8180-e01d11ba6647`.
  4. `magvault mags show 20150101_3687d233…`: all 4 clips `320p ready  here: local`.
  5. `magvault exports show P5-cuts`: 2 clips.
  6. `magvault exports add P5-cuts 20150101_3687d233… PRIVATE/XDROOT/Clip/Clip0003.MXF`: `PRIVATE/XDROOT/Clip/Clip0003.MXF added to P5-cuts (3 clip(s))`.
- Checks: `before`, `after`, `pulled`, `export_add` PASS. `server_sees_it` FAIL: `missing 'PRIVATE/XDROOT/Clip/Clip0003.MXF'`.
- The check is a plan-check bug, not a Magvault defect: `magvault exports show P5-cuts` prints the clip's basename,
  `20150101_3687d233-62b8-49d2-8180-e01d11ba6647 Clip0003.MXF   online`, so the clip the client added is on serval's export,
  but the check looks for the full path. The runner's verdict stays FAIL until the plan is corrected.

- Corrected check (plan 2037cdb), run by hand after the run closed: 2026-12-19 10:22:20 SAST (08:22:20 UTC), on serval directly (not via dora), as magvault: `magvault exports show P5-cuts` (rc 0):

  ```
  export   P5-cuts
  started  2026-12-18T22:22:54Z

  clips (3)
    20150101_3687d233-62b8-49d2-8180-e01d11ba6647 Clip0003.MXF                  online
    20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 PDTV-FX6_3985.MXF             online
    20261127_f695903c-12dc-4b78-bdad-6d8043aa8891 PDTV-FX6_3986.MXF             online
  ```

  **PASS**: the output lists `20150101_3687d233-62b8-49d2-8180-e01d11ba6647 Clip0003.MXF` (online). The runner's own tally for this run still says FAIL for P17 (plan-check bug); the next pass uses the fixed check from plan 2037cdb.

## Rules kept and slips

- [workaround: the VM reset lost the VM's private keys] Before segment 4, as magvault on serval: `keys revoke p5-gen --yes` and
  `keys revoke p5-add --yes` both answered `error: there is no key labelled …` (already gone); `rm -f /home/magvault/p5-add.pub`.
  `magvault keys` listed only serihopper, magvault-client, rafiki.
- [workaround: the VM was reset at the P08 stop] Started the VM and put the caa16e6 binary into `~/mvclient-serval-bin/magvault`
  as P01 step 2 says (via `magvault.new`, `mv -f`); sha256 `2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce`,
  still the same after segment 4 started.
- [slip: operator script in seg4/seg5] Two P07b attempts failed because of how the step was driven (see P07b above), and in
  segment 4 P07b was answered pass although the add had not happened. The 03bc5b7 runner stopped the VM without reverting it.
  Segment 6 passed P07b cleanly.
- [approved test-setup change: serval sshd] `/etc/ssh/sshd_config.d/60-magvault-keys.conf` backed up with `cp -a` to
  `.pre-20261219`; `AuthorizedKeysFile none` added under `Match User magvaultclient`, nothing else changed.
  `sshd -t` silent, `systemctl reload ssh`. `sshd -T -C user=magvaultclient`: `authorizedkeysfile none` and
  `authorizedkeyscommand /usr/local/bin/magvault --config /home/magvault/config authorized-keys %u`. Gate ping from the VM with the
  magvault-client key: `magvault-gate ok magvault-client` / `serve alive`. `~magvaultclient/.ssh/authorized_keys` untouched; golden not retaken.
- [approved test-setup change: magvaultclient read-only ACLs] Per-user ACLs only; magvaultclient added to no group; no chmod/chgrp;
  `client-keys.txt` and other config files untouched; golden not retaken.
  - `u:magvaultclient:x` on `/home/magvault`, `/home/magvault/config`, `/srv/magvault/db`; `u:magvaultclient:r` on
    `path.conf`, `magvault.conf`, `/srv/magvault/db/magvault.sqlite`; default `u:magvaultclient:r` on `/srv/magvault/db`.
  - Before-check `sudo -u magvaultclient find <proxies>/db <bins> ! -readable -print -quit` printed only
    `find: Failed to restore initial working directory: /home/serval: Permission denied` and listed no unreadable path. Because
    that output was not empty, the conditional recursive step was run: `setfacl -R -m u:magvaultclient:rX` and `-R -d -m` on
    `/srv/magvault/proxies/db` and `/srv/magvault/bins`. Those trees were already readable through `other::r-x`, so the
    added entries give magvaultclient the same access it already had.
  - Snapshots: `/home/serval/acl_before_20261219.txt` and `/home/serval/acl_after_20261219.txt`. The diff adds only
    magvaultclient entries, new mask lines equal to the group bits, and default entries; no other entry's effective rights widened.
  - As magvaultclient: `test -r` true for path.conf and magvault.conf; `magvault.sqlite` was read through the gate in P17
    (the direct `test -r` printed no result line). The find, rerun from `/`, was empty.
- P05.4 recorded as INCONCLUSIVE (above).
- Reason for stopping after P17: dora's RAM was confirmed bad; Wium skipped P18–P27b to rerun on the next pass.

## Final state (checked 23:58 UTC, 01:58 SAST 19 Dec 2026)

- serval: root_golden 15.00g, Data% 6.19. zmag-02 ONLINE on `wwn-0x5000c500a280b904` and `wwn-0x5000039aabb80159`, no known data errors. magvault-serve active.
- goofy: `stage4.enabled: false`. serval's `/etc/llm_runner/setup.conf` not touched.
- Client VM magvault-client: shut off; snapshot golden not retaken.
- Runner tally: 19 PASS, 1 FAIL (P17, plan-check bug), 12 NOT RUN (P18–P27b).
