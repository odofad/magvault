# Phase 5 on serval at caa16e6: keys, Profile Editor, logging, mags and exports through the gate

**Status: closed at P17 by Wium, 19 Dec 2026. P00–P17 PASS; P18–P27b NOT RUN.** P17 passed with its corrected check, run by hand after the run. P05.4 is INCONCLUSIVE (the footer was not captured). P18–P27b were not run because dora, the client VM's host, had bad RAM. They go into the retest, so Phase 5 does not close on this run.

- **Server:** serval (192.168.103.251), pool wildraid, zmag-02 (mirror of ZC20L911 and 314AKTRKFWCC). **Client:** the magvault-client VM on dora, in place of serihopper, driven by the runner.
- **Commit under test:** caa16e6, the head of main at the start; its code is dee2c7e. main moved on during the run (to cbaab57 and later), and Wium chose to stay on caa16e6. **Baseline:** docs/tests/serval-closeout-9b5eca9-20261216.md.
- **Plan:** docs/tests/plans/phase5-serval-20261216.md, as the runner's plan `llm_runner/goofy/plans/magvault_phase5_serval.yaml` (odofad/database; 2cfefb4 at the start, 4322df3 from segment 4, 2037cdb for P17's corrected check).
- **Run:** 18 Dec 2026 20:21 UTC to 23:42 UTC, eight segments, by Courage for Wium, with the LLM runner on goofy checking every step it can read. P17's corrected check: 19 Dec 08:22 UTC.
- **Times:** log lines and event files carry UTC (Z). SAST is UTC+2.
- **Sources:** the runner's report and the person notes, copied unchanged into assets/phase5-serval-caa16e6-20261219/ (index.md). No screen captures were saved as files; screens are in the person notes as `tmux capture-pane` text.

## Rules kept

- Out of bounds, not touched: wildraid and its drives, WireGuard, elever, production hosts, the OS disk except the files the steps name. Two test-setup changes outside the plan were approved by Wium and made by Courage:
  - serval's sshd: `AuthorizedKeysFile none` added under `Match User magvaultclient` in `/etc/ssh/sshd_config.d/60-magvault-keys.conf` (backup `.pre-20261219`). `~magvaultclient/.ssh/authorized_keys` was not touched (finding 2).
  - Read-only ACLs for `magvaultclient` (finding 1). Per-user only, no group, no chmod or chgrp. ACL snapshots before and after are in /home/serval/acl_{before,after}_20261219.txt.
- No `zpool import`, `zpool export` or `zfs destroy` by hand. The eject and import in P05 went through the Zmag manager.
- No path.conf root changed. The sudo password went only into magvault's popup.
- No private key in a capture, the report or the runner's logs. The runner read only public halves and fingerprints. The Key module's private key body was redacted in the notes (P10). Test keys were revoked on serval and shredded in the VM (P09, P09b, P10).
- Runner: 18 commands, 211 check commands, 0 refused.
- **Slips** (person notes, "Rules kept and slips"):
  - In segment 4, P07b was answered pass although the add had not happened (the public line was not written, `Permission denied`).
  - In segment 5, the add was made before the resumed runner had taken its baseline. The key was revoked to start clean, and segment 6 passed P07b cleanly.
  - Workarounds after the VM reset: the old test keys were revoked on serval, and the caa16e6 binary was put back into the VM (same sha256).

## Results

| Step | What | Result | Verdict from |
|---|---|---|---|
| P00 | Backup and snapshot db@pre-caa16e6 | PASS | runner checks |
| P01 | Build and install; the VM's magvault | PASS | runner checks |
| P02 | Start state | PASS (finding 4) | runner checks |
| P03 | Close-out finding 1: bob deinterlacing | PASS (finding 6) | runner checks |
| P04 | Close-out finding 6: Encoder side panel | PASS | person |
| P05 | Close-out findings 7, 8, 11: Zmag manager | PASS; P05.4 INCONCLUSIVE (finding 5) | person + runner checks |
| P06 | Close-out findings 10, 12, 13: header, Logging asks, config-dir | PASS | person + runner checks |
| P07a | keys: a test key pair in the VM | PASS (after the runner fix, finding 10) | runner checks |
| P07b | keys: list and add | PASS (segment 6) | person + runner checks |
| P08 | keys: generate, used through the real sshd | PASS (finding 7) | person + runner checks |
| P09 | keys: revoke | PASS | person + runner checks |
| P09b | keys: the VM's test keys shredded | PASS | runner checks |
| P10 | Key module screen | PASS (finding 8) | person |
| P11 | Profile Editor: camera | PASS | person |
| P12 | Profile Editor: encoder, new and duplicate | PASS | person + runner checks |
| P13 | A saved profile encodes | PASS | person + runner checks |
| P14 | magvault profiles | PASS | person + runner checks |
| P15 | magvault logging (server) | PASS | person + runner checks |
| P16 | mags and exports (server) | PASS | person + runner checks |
| P17 | mags and exports from the VM, through the real SSH gate | PASS (corrected check; findings 1, 2, 9) | runner checks + person |
| P18–P27b | Logging and Library screens, bins/logs/settings, zmags CLI, Producer, screen tour, end state | NOT RUN (dora's RAM) | — |

The runner's own tally says FAIL for P17: its fifth check looked for the clip's path, and `magvault exports show` prints the file name (finding 9). With the corrected check, P17 passes.

## Evidence

### 0. Before

- Snapshot `wildraid/magvault/db@pre-caa16e6` listed (P00). The old binary was still 9b5eca9 (`4f2ff7b0…`) before the install.
- P01: serve active, `/usr/local/bin/magvault` `2755857d…`, the VM's binary the same file. `magvault --help` is 43 lines and lists keys, logging, mags, exports, profiles, zmags, bins, logs and settings.
- P02: wildraid and zmag-02 ONLINE; zmag-02 on `wwn-0x5000c500a280b904` and `wwn-0x5000039aabb80159`; `magvault zmags` lists zmag-02 and `auto-backup  off`; 18 event files; `PRAGMA integrity_check` ok. As llmtest, `magvault status` printed `serve     serve down: not running` while serve was active (finding 4).

### 1. The close-out fixes (P03–P06)

- **Finding 1 (bob), P03.** The ffmpeg line has `deinterlace_vaapi=mode=bob:rate=frame`. The FS5 MTS proxy: `field_order=progressive`, `avg_frame_rate=25/1`, `nb_read_frames=130` (the close-out had 127). The plan paused the encoder around the requeue so the 4 s job did not end before the runner saw its ffmpeg (finding 6).
- **Finding 6 (Encoder panel), P04.** At 150x42 and 120x36 the device line is `GPU · default-320p-gpu · /dev/dri/ren…`, cut on one line.
- **Findings 7, 8, 11 (Zmag manager), P05.**
  - `n` offers no raw drives, and wildraid is "not a zmag, ignored".
  - The erase warning names drives by serial first (`[!] Drives {serial (device), …} will be erased.`, from the code and its tests).
  - Eject with the password popup: `zmag-02 ejected; its drives can be removed` (21:10:43Z). Import: `zmag-02: imported`, with five safe-import step lines, for example `Import the zmags on the attached drives: zmag-02: imported unmounted and off the boot list (-N, cachefile=none, -d /dev/disk/by-id)` (21:11:29Z).
  - Copy with `c`: the footer said `copy of 20150101_80148198-… to zmag-02 (primary) queued: …` and the Copies pane later `last: 20150101_801481 → zmag-02 done`. Log: `21:12:26Z 20150101_80148198-e85e-4c12-aff6-963fe351f86e copied to zmag-02 and verified (copy 1)`. The footer after the copy was not captured: P05.4 INCONCLUSIVE (finding 5).
- **Findings 10, 12, 13, P06.**
  - The header reads `server running`, and after `systemctl stop` it reads `server not running: stopped at 2026-12-18T21:13:31Z`.
  - Logging's `c` with 0 of 2 logged asks "Mark the logging of … complete with 0 of 2 clips logged?". `n` leaves it open.
  - `/etc/magvault/config-dir` holds `/home/magvault/config`. phase2.md step 3 has the observer note.

### 2. Keys (P07a–P10)

- P07b: `keys add p5-add` gave `client key p5-add added (SHA256:ARIIG2NA…)`, the same fingerprint as the VM's. A second add of the same key: `error: this key is p5-add's already`. A bad label: `error: a label is lower-case letters, digits and -, at most 32`.
- P08:
  - `keys generate p5-gen --out /etc/hostname`: `error: /etc/hostname exists already: choose another name`.
  - `keys generate p5-gen` piped through goofy into the VM: the VM holds a 0600 key with fingerprint `SHA256:ewajSMiF…`. No key file was left on serval (`grep -rl 'PRIVATE KEY'` matched only source, tests, docs and build files).
  - Gate login from the VM: `magvault-gate ok p5-gen` / `serve alive`. Log: `22:09:11Z … key-add by magvault: client key p5-gen added`.
  - `keys generate p5-tty` on a terminal, answered `n`: added at 22:09:25Z and revoked at 22:09:41Z.
- P09:
  - `keys revoke p5-gen` asked first; `n` gave `error: not confirmed; nothing was done`. With stdin empty: `… add --yes to go ahead; nothing was done`.
  - `--yes` revoked p5-gen and p5-add. The VM's next login: `Permission denied (publickey,password).`
- P10:
  - `g` showed "Step 2 of 2 · write the private key out now", and Esc gave `private key for p5-tui-gen discarded, not written; its public key is revoked`.
  - `p` pasted a public key: `adding p5-paste (…): sent to serve`.
  - `x` asked "Revoke this key?  Enter  Revoke    Esc  Cancel". The first `y` did nothing; Enter revoked it (finding 8).
  - USB export not tried: no stick on serval. At the end `magvault keys` lists serihopper, magvault-client, rafiki, as before.

### 3. Profiles, logging, exports on the server (P11–P16)

- P11: an invalid `default_gamma` (HLG) shows `✖ default_gamma must be one of gamma: S-Log3, S-Log2, S-Cinetone, Rec.709` and blocks the save. Leaving asks first. The file's sha256 is unchanged.
- P12:
  - In `default-320p-gpu.enc`, frame rate, aspect and audio channels show `source (locked)`.
  - `c p5-review` with qp 30 saved: `encoder profile p5-review created by magvault`.
  - crf on a VAAPI profile is refused: `h264_vaapi is a VAAPI encoder: crf and preset are not used; use rate_control: qp (or bitrate)`.
- P13: a job with p5-review runs `-c:v h264_vaapi -rc_mode CQP -qp 30`. Deleting the profile while it is in use warns `⚠ used by 1 queued or running job(s)`.
- P14:
  - `profiles set sony-a7siii default_gamma=HLG` gave `error: not saved:` with the reason (rc 1).
  - `profiles copy default-320p p5-cli height=540`, then `show` and `delete --yes` are logged.
  - `profiles new p5-cam --type camera` lists the missing keys.
- P15:
  - `logging set … rating=4 "tags=p5; dusk" slow_motion=yes` saved.
  - `mood=calm` and `rating=9` are refused.
  - `complete </dev/null` asks for `--yes`, and `complete --yes` writes the event `…-00000024-mag-logged.txt`.
  - `open --yes` and `revert --yes` (`1 clip(s) changed`) put it back.
- P16:
  - `mags pull` on the server: `error: mags pull is for a client: the server has the proxies`.
  - `exports new P5-cuts`, two clips added, then `exports start P5-cuts`: `export P5-cuts started: 2 warm clip(s) (the media copy comes later)`, with the event `…-00000025-export-started.txt`.

### 4. Through the gate (P17)

- **Segment 6** (22:23): `magvault mags --project ServalTest` on the VM, rc 1, `server gate refused 'library-projects': error: this needs the server config: add --config <server config dir> to this key's gate command`. sshd had used an old hand-written line in `~magvaultclient/.ssh/authorized_keys` before the Key module (finding 2). Fixed by the approved sshd change.
- **Segment 7** (22:39): `… error: cannot read /home/magvault/config/path.conf: Permission denied (os error 13)`. The gate's account could not reach the config (finding 1). Fixed by the approved ACLs.
- **Segment 8** (23:41), all six client commands rc 0:
  - `mags show`: `320p ready  here: missing`.
  - `mags pull`: `pulled 4 proxies of 20150101_3687d233-62b8-49d2-8180-e01d11ba6647`.
  - `mags show` again: `here: local`.
  - `exports add P5-cuts 20150101_3687d233-… PRIVATE/XDROOT/Clip/Clip0003.MXF`: `PRIVATE/XDROOT/Clip/Clip0003.MXF added to P5-cuts (3 clip(s))`.
  - Server log: `23:41:43Z INFO library pulled 4 proxies of …` and `23:41:51Z INFO library export-add: PRIVATE/XDROOT/Clip/Clip0003.MXF added to P5-cuts (3 clip(s))`.
- **Corrected check** (19 Dec 08:22 UTC, on serval): `magvault exports show P5-cuts` lists `20150101_3687d233-62b8-49d2-8180-e01d11ba6647 Clip0003.MXF   online` with the two P16 clips. PASS.

### 5. After

At 23:58 UTC: zmag-02 ONLINE on both WWNs with no known data errors; serve active; root_golden 15.00g, Data% 6.19. The VM is shut off; its snapshot golden and serval's golden were not retaken. Nothing was checked for P27 (not run).

## Findings

1. **The gate's account could not read the server config, and no setup doc said it must** (P17, segment 7). The Library verbs load the config named on the key's command line and read the database. The gate's module doc listed those reads, but no setup doc did, and phase2.md step 3 closes the database to every other account. *Fixed in 3254788:* `docs/sop/client-gate.md` lists each path and why, gives the per-user ACLs (`x` on the config folder only, so `client-keys.txt` stays closed; a default entry on the database folder for a journal left by a crash; never the producer group) and how to check them. PLAN's threat model records the database read as accepted until Phase 8 (D41).
2. **sshd still read the old authorized_keys file** (P17, segment 6). With no `AuthorizedKeysFile none`, an old hand-written line without `--config` won. A key left only in that file **cannot be revoked from the Key module**. docs/phase1.md said hand-written lines "keep working". *Fixed in 8dabb3b:* the SOP has the move from hand-written lines, in order, ending with `sshd -T` and the old file moved aside. phase1.md and the `authorized-keys` help are corrected.
3. **The Library reads answered quietly when a read failed** (found reading the code for finding 1). A mag folder that could not be looked at counted as not on the server, an unreadable proxy folder as "no proxy", and an unreadable export card as "not started". *Fixed in 8e5ec11:* only a missing file or folder keeps those answers; any other error is a refusal naming what and why (`cannot read the proxies of <clip> in proxies/db: Permission denied`).
4. **`status` said "serve down: not running" while serve ran** (P02, as llmtest). llmtest cannot read `.producer-results/serve.alive`, and any read error counted as "not running". The server TUI's header had the same fault. *Fixed in 4f20588:* only a missing heartbeat is "not running"; otherwise `serve state unknown: cannot read .producer-results/serve.alive: <why>`, and the header says `server state unknown: …`.
5. **The copy-done footer waited for every copy and named the newest job** (P05.4 inconclusive). The footer changed from "queued" to "done" only when no copy at all was queued or running, and then named the newest job, which need not be the one asked for. *Fixed in 3066604:* it follows the newest copy of the mag and zmag it names, and says `copy of <mag> to <zmag> done` (or `… failed: <why>`) as soon as that copy ends.
6. **The ffmpeg arguments were not logged** (P03). The test watched `ps` and lost the race on a 4 s clip, so the plan paused the encoder around the requeue. *Fixed in def6ca7:* with `debug: yes` (read when serve starts), each ffmpeg run writes `job <id> <mag>/<clip> (GPU decode): ffmpeg <arguments>`, with no server path.
7. **A gate login writes no INFO line** (P08). This is intended: every gate verb is a DEBUG line, because clients call the gate often, and sshd's own log records each login with the key's fingerprint. The plan's check was corrected (4322df3). Whether a key's first login of the day should get an INFO line is an open point for Wium.
8. **The Key module's revoke question takes Enter, not `y`** (P10). The first `y` did nothing. The question says "Enter Revoke", so this is as designed, but other questions (profile delete, Logging) take `y`. *Fix later:* accept `y` as well as Enter, or make the questions agree. Not blocking.
9. **The runner's plan needed four corrections:** P03's race (pause and requeue, finding 6); P07b reads the public line itself; P08's `gate_line` expects one line (finding 7); P17's `server_sees_it` looks for `<mag> <file name>` (2037cdb), because `exports show` prints the file name. All are in the plan now.
10. **The runner redacted a public key before checking it** (P07a): its check judged `ssh-ed25519 [REDACTED KEY] p5-add` and could never pass. It was fixed on goofy (phase5_runner_bugs_20261218.md, bug 1). Since then the run's `state.json` keeps client output unredacted. *For the runner:* redact private key bodies (and only those) in `state.json` too. A public key is not secret, but a private one printed by mistake must not be kept.
11. **Not tested:** the Key module's USB export (no stick on serval); P18–P27b (dora). These go into the retest.

## Questions from the run, and Magvault's answers

The runner side asked six questions after segment 8. The answers given (19 Dec 2026), in short:

1. **Gate read access (P17):** a setup gap on serval caused by a gap in Magvault's docs, not a code bug. The ACLs applied are the right set. `config::load` reads only `path.conf` and `magvault.conf` (`src/config/server.rs`). The database is in rollback-journal mode (`src/db/schema.rs`), so there are no `-wal` or `-shm` files, and a read-only open is safe. Add a default ACL on the database folder for a journal left by a crash (done on serval). Never add `magvaultclient` to `magvault-producer`. The whole-database read fits the threat model as an accepted risk until D41 (findings 1, 3).
2. **sshd fallback:** a docs gap with a security side; serval's fix is right; a migration note is needed (finding 2). Magvault cannot warn about it: the account's `.ssh` is closed to it, and `sshd -T` needs root.
3. **P08, no INFO line:** intended (finding 7).
4. **P02, "serve down" as llmtest:** a Magvault bug (a read error reported as "not running"), plus a setup gap for llmtest (finding 4).
5. **P05 wording:** both lines are right; they are different lines. The Copies pane says `last: … done`. The footer changes from `copy of … queued: …` to `copy of … to zmag-02 done` (finding 5).
6. **P03:** log the ffmpeg arguments at DEBUG; the pause was fine for this run (finding 6).

## Since caa16e6

Built on main after caa16e6 and not yet on hardware: the server dashboard's arrows and Enter (1b54395); the health file, `status --check` and the gate's health (4cf4036, 4de6f94, cbaab57); the security review's fixes (4734745); `keys generate` revoking a key piped to a closed reader (66d3188); the commit in `--version` and the About page (60ff949, f68eb82); and this report's fixes (8e5ec11, 4f20588, 3066604, def6ca7). The retest covers them.

## sha256s

| File | sha256 |
|---|---|
| serval /usr/local/bin/magvault (caa16e6) | 2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce |
| serval /usr/lib/magvault/magvault-helper (caa16e6) | 0c7de05362e38ec7de4ecbf16881c2abc06a38360cf2111e8a7bf1278ebfa6f9 |
| VM /home/mvtest/mvclient-serval-bin/magvault | 2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce |
| before: magvault (9b5eca9) | 4f2ff7b0a99e9425d84846ef2a981c6a6e8a536f73c77bb1f0f0f5ac70e12518 |
| runner on goofy, segments 1–3 (after the P07a fix) | 4917514430e2665b071a0c3c626f14c456e83e1c58f7f8e83eae309276db23e6 |
| runner.py / secrets_guard.py, segments 4–8 (03bc5b7) | 636bdc21…fafb / 75965226…24a0 |
| plan, segments 4–8 (4322df3) | 8218c7ff… |

## Backup

The snapshot `wildraid/magvault/db@pre-caa16e6` (P00, listed by the runner). The backup folder P00 asks for (`/home/magvault/backup-<date>-precaa16e6/`) is not named in the run's records.

## Secret check

The report and every asset were searched for `PRIVATE KEY-----`, `BEGIN OPENSSH` and public key bodies (`AAAAC3Nza`): no match. Fingerprints are kept; they are not secret. The writer of this report does not hold magvault's or serval's passwords. The person notes state that no password was recorded; the runner side should repeat its own password search (§10) on these files before the retest.
