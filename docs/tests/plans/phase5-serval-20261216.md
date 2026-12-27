# Test plan: Phase 5 hardware test on the test server (and the close-out fixes)

The hardware test that closes Phase 5 (PLAN.md "Phase gate"). It covers what Phase 5 added since the test server close-out at 9b5eca9 (`docs/tests/serval-closeout-9b5eca9-20261216.md`) and the fixes made for that close-out's findings. None of it has run on real hardware yet.

- **Server:** The test server (<address>). **Client:** The earlier test client (<address>).
- **Commit under test:** the head of `main` when the run starts. Record it.
- **Report:** `docs/tests/phase5-serval-<commit>-<YYYYMMDD>.md`, with captures in `docs/tests/assets/phase5-serval-<commit>-<YYYYMMDD>/` (testing guidelines §10, §11).
- **Rules:** every rule in `docs/testing-guidelines.md` §10 and §11 holds, whether or not a step repeats it.

## What is tested

| Area | Since 9b5eca9 | Steps |
|---|---|---|
| Close-out fixes | bob deinterlacing on the card (finding 1), Encoder device line cut (6), erase warning by serial (7), safe-import steps logged (8), copy status settles (11), "server running" (10), complete with unlogged clips asks (12), phase2.md setup notes (9, 13) | P03–P06 |
| `magvault keys` | list, add, generate (printed or `--out`), revoke; real sshd | P07–P09 |
| Key module screen | the tour states, through the new shared code | P10 |
| Profile Editor | screen and `magvault profiles`; a saved profile used by a real encode | P11–P14 |
| `magvault logging`, `mags`, `exports` | server, and the earlier test client through the real SSH gate (rsync of proxies) | P15–P18 |
| `magvault bins`, `logs`, `settings` | read, follow, refusals | P19 |
| `magvault zmags` | views, requests, and the root actions through sudo on zmag-02 | P20–P24 |
| Producer | refusals of the admin commands and screens | P25 |
| Screen tour | the whole tour (`docs/screen-tour.md`), at the phase gate | P26 |

## Out of bounds

Do not touch any of these:
- wildraid and its drives (YGJ84SWA, YGK4DNBA)
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard
- The alpha server and every production host
- the OS disk, except the files the steps name.

Other limits:
- Do not `zpool import`, `zpool export` or `zfs destroy` by hand. Imports and ejects go through the TUI or `magvault zmags`. Step P24 creates one snapshot by hand, and that is the only `zfs` command typed.
- Do not change a `path.conf` root. Settings steps only read, or are refused before anything is saved.
- Never put the sudo password in a file, a command line, the report or a capture. It goes into magvault's own popup or its own hidden prompt (P21), or comes from `MV_SUDO_PW` in P22 only (§10).
- No private key may end up in a capture or the report: redact the key body before saving (P10).

zmag-02 (a mirror of ZC20L911 and 314AKTRKFWCC, made in the close-out) is the zmag for these steps. Check both serials and WWNs before any step that reads or writes its drives:
- ZC20L911: `0x5000c500a280b904`
- 314AKTRKFWCC: `0x5000039aabb80159`

## Steps

### P00 Backup
Back up the binaries, the config, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Take the snapshot `wildraid/magvault/db@pre-<commit>`.

### P01 Build and install
1. Build the commit, then install `magvault` and `magvault-helper` on the test server and `magvault` on the earlier test client. Restart serve.
2. Record the sha256s: both binaries, `/proc/<serve pid>/exe`, and the earlier test client's binary.
3. Check the build: `magvault --help` is under 45 lines and lists `keys`, `logging`, `mags`, `exports`, `profiles`, `zmags`, `bins`, `logs` and `settings`.

### P02 Start state
Record:
- the pools (`zpool list`)
- zmag-02's drives by serial and WWN (`lsblk -o NAME,SERIAL,WWN,SIZE`)
- `magvault zmags` and `magvault keys`
- the mags with their status (`magvault mags`)
- the encoder queue
- the number of event files.

### P03 Close-out finding 1: bob deinterlacing
Requeue the FS5 mag's 320p job (the 00000.MTS card). Expected:
- The ffmpeg arguments for 00000.MTS contain `deinterlace_vaapi=mode=bob:rate=frame`.
- The proxy reads `field_order=progressive`, `avg_frame_rate=25/1` and `nb_read_frames` equal to the source's decoded frames (130). The close-out had 127.

If the card can't decode on the GPU, record the CPU route's `bwdif=mode=send_frame` instead.

### P04 Close-out finding 6: Encoder side panel
`t` in the TUI with a job running. The device line is cut with `…` on one line and does not wrap, at both sizes.

### P05 Close-out findings 7, 8, 11: Zmag manager
1. Open `z`, then `n`, and mark no drives. The screen offers no raw drives, because the spares belong to zmag-02. Record that.
2. Read the erase-warning wording from the unit test instead: run `cargo test --lib zmag::create` on the test server's build.
3. `x` ejects zmag-02 (password popup), then `i` imports it. The log shows one INFO line per safe-import step (`Import the zmags on the attached drives: <step>`) before the `imported` line.
4. `c` copies a second mag to zmag-02. When the copy ends, the **bottom status line** (the footer, serve's last answer) changes from "queued" to "copy of … to zmag-02 done". The Copies pane's own line, `last: <mag> → zmag-02 done`, is a different line, and is right too.

### P06 Close-out findings 10, 12, 13: Logging and setup
1. The header says "server running", and "server not running: …" with serve stopped for one capture (restart serve after).
2. In Logging, `c` on a mag with unlogged clips asks "Mark the logging of … complete with N of M clips logged?". `n` keeps it open.
3. Check that `/etc/magvault/config-dir` exists and names the config. Read phase2.md "Setup" step 3's observer note.

### P07 keys: list and add
1. `magvault keys` lists each key with its label, type and `SHA256:` fingerprint. Record the earlier test client's key (do not change it).
2. On the earlier test client, make a test pair: `ssh-keygen -t ed25519 -N '' -f ~/p5-add -C p5-add`.
3. Copy the `.pub` line to the test server, then run `magvault keys add p5-add - < p5-add.pub`. Expected:
   - stderr says `adding p5-add (SHA256:…)`, the same fingerprint as `ssh-keygen -lf` on the earlier test client
   - serve answers `client key p5-add added (…)`
   - `magvault keys` lists it.
4. `magvault keys add p5-again - < p5-add.pub` is refused: `this key is p5-add's already`.
5. `magvault keys add "P5 Bad" - < p5-add.pub` is refused: the label rule.

### P08 keys: generate, used through the real sshd
1. Run `magvault keys generate p5-gen --out /etc/hostname`. It is refused (`exists already`), and `magvault keys` does not list p5-gen: nothing was made.
2. On the test server, run `magvault keys generate p5-gen | ssh <<earlier-test-client>> 'umask 077; cat > ~/p5-gen.key'`. stdout is a pipe, so the key is handed over as printed and never touches the test server's disk. Expected:
   - serve's answer `client key p5-gen added` on stderr; the file on the earlier test client holds the key alone (`head -1` is `-----BEGIN OPENSSH PRIVATE KEY-----`)
   - no `PRIVATE KEY` in any file under `/home/magvault`, `/etc/magvault` or `/dev/shm` on the test server (`grep -rl`).
3. From the earlier test client: `ssh -i ~/p5-gen.key -o IdentitiesOnly=yes magvaultclient@<address> ping`. The gate answers `magvault-gate ok p5-gen`, as for the earlier test client's own key. That answer is the proof: the label comes from the key's forced command. (Corrected 18 December 2026 after the run: the gate logs a command only as a DEBUG line, `gate ping`, which serve writes only with `debug: on`, so the server log has no line for it by default. The key-add line is the only `p5-gen` line expected.)
4. Run `magvault keys generate p5-tty` on a tmux terminal (stdout is a terminal):
   - The key is printed, then "Is it saved on the client? [y/N]". Answer `n`.
   - It says `private key for p5-tty discarded, not written; its public key is revoked`, and `magvault keys` does not list p5-tty.
   - Clear the tmux scrollback afterwards, and do not capture this pane.

### P09 keys: revoke
1. `magvault keys revoke p5-gen` asks on the terminal. `n` keeps it.
2. `magvault keys revoke p5-gen </dev/null` is refused: "add --yes".
3. `magvault keys revoke p5-gen --yes`: `client key p5-gen revoked (…); it can no longer log in`.
4. The step P08 ssh from the earlier test client is now refused by sshd.
5. Revoke p5-add the same way. On the earlier test client, shred `~/p5-gen.key`, `~/p5-add` and `~/p5-add.pub`.

### P10 Key module screen
`k` in the TUI. Capture the tour states:
- the key list
- generate, key shown: before saving, replace every line of the key body with `[redacted]` in the capture
- Esc on the shown key: revoked, and the note says so
- accept a public key (paste a fresh `p5-paste.pub` from the earlier test client), then `x` to revoke it
- USB export: only if a stick is mounted on the test server. Otherwise list it as not captured in `index.md`, with why.

Afterwards the key list is the same as in P02.

### P11 Profile Editor: camera
`p` on the dashboard.
1. The Camera type is selected and lists the cameras folder. Each file loads, with no amber rows; compare with `magvault profiles --type camera`.
2. Open `sony-a7siii.cam`. Set `default_gamma` to `HLG` (Enter, type, Enter). Expected:
   - the header says "unsaved changes"
   - pane 4 shows `✖ default_gamma must be one of gamma: …` in full (wrapped), and "Save blocked until valid."
   - Ctrl+S gives `save blocked: …`, and the file on disk is unchanged (sha256 before and after).
3. Esc asks "Discard changes?". Any key but `y` keeps editing; `y` leaves to the dashboard.
4. Capture each state at 150x42 and 120x36.

### P12 Profile Editor: encoder, new and duplicate
1. From the Encoder (`t`), `e` opens the Profile Editor on the encoder profiles.
2. `default-320p-gpu.enc` shows "frame rate", "aspect" and "audio channels" as `source (locked)`. Enter on them is refused with a note. Pane 4 shows `⚠ the 320p profile …`.
3. `c` with the id `p5-review` duplicates it. Set `qp` to `30`, then Ctrl+S. Expected:
   - the file `encoders/p5-review.enc` keeps the source's comments
   - the log line `INFO profiles encoder profile p5-review created by magvault: …`
   - `magvault profiles show p5-review` shows `qp 30` and the same checks.
4. Set `crf` to `23` on p5-review. VAAPI does not take crf, so the save is blocked, with the reason the loader gives. Esc, `y`.

### P13 A saved profile encodes
1. `magvault encoder new <a small online mag> --profile p5-review --file <one clip>`. The job runs on the GPU with `-qp 30` in the ffmpeg arguments, and finishes `done`.
2. Pause the queue, then queue the same job again. Reopen p5-review in the Profile Editor: pane 4 shows `⚠ used by 1 queued or running job(s)…`.
3. `x` asks "Delete p5-review.enc?" with that warning. Any key but `y` keeps it. Cancel the queued job, resume the queue, then `x`, `y` deletes it. The log has the delete line.

### P14 magvault profiles
1. `magvault profiles`: both types, every file `ok`.
2. `magvault profiles set sony-a7siii default_gamma=HLG` is refused with `not saved:` and the `✖` line. The file is unchanged.
3. `magvault profiles copy default-320p p5-cli height=540`, then `show`, then `delete p5-cli` (asks; `--yes`). Each is logged.
4. `magvault profiles new p5-cam --type camera` is refused: the missing lists.

### P15 magvault logging (server)
On a TestProject mag that is not complete:
1. `magvault logging` lists it with logged/clips. `logging show <mag>` shows each clip's media line, its 320p, and the fields set.
2. `logging set <mag> <clip> rating=4 "tags=p5; dusk" slow_motion=yes`: two answers (the clip saved, the card written). `magcard.txt` has the clip's `# logging` line with those values.
3. `logging set … mood=calm` is refused (not a field). `rating=9` is refused.
4. `logging complete <mag> </dev/null` is refused (unlogged clips, add --yes). `--yes` marks it, and a `mag-logged` event file is written.
5. `logging open <mag> --yes`.
6. `logging revert <mag> --yes` puts back the logging the card had before step 2. Check the card and `logging show`.

### P16 magvault mags and exports (server)
1. `magvault mags --project TestProject`: each mag with warm / hot & cold.
2. `mags show <mag>`: clips with `320p ready`.
3. `mags pull <mag>` is refused (a server).
4. `magvault exports new P5-cuts --project TestProject`, then `exports add P5-cuts <mag> <clip> <clip>`, then `exports show P5-cuts`, then `exports start P5-cuts`:
   - an `export-started` event file
   - `magvault bins show P5-cuts` shows the card started
   - the media copy is not done yet (Phase 8).

### P17 mags and exports on the earlier test client, through the real SSH gate
1. `magvault mags --project TestProject` gives the same list as on the server.
2. `mags show <mag>` shows `here: missing` for the clips whose 320p is ready.
3. `mags pull <mag>` pulls the proxies over rsync through the gate. `mags show` now says `here: local`. The client log has `pulled N proxies of <mag>`, and the files are in the client's proxy cache.
4. `magvault exports show P5-cuts` matches the server's.
5. `exports add P5-cuts <mag> <another clip>` goes through the gate, and the client log has `export-add: …`.

### P18 Logging and Library screens with the new data
In the TUI, Logging and Library show P15 and P16's changes (the revert, the P5-cuts export started). Capture both.

### P19 bins, logs, settings
1. `magvault bins` and `bins show P5-cuts`.
2. `magvault logs --module zmag --lines 5`, `logs --level WARN`, and `timeout 30 magvault logs --follow --module encoder` while a job runs: new lines appear oldest first, as written.
3. `magvault settings` shows the eight roots, each `ok` (the old telemetry lines in path.conf are ignored without a warning). `settings set bins <its current value>` is refused (`nothing changed`). `settings set bins ""` is refused (`a path is required`). Do not try any other value: a value that passes the check would be sent to serve and change path.conf.
4. On the earlier test client: `magvault settings` (the proxy cache, server host and user), and `magvault logs --lines 5`.

### P20 magvault zmags: views and requests
1. `magvault zmags`: zmag-02 primary, here, mounted, ONLINE, with its copies; the auto-backup, copies, pulls and bin lines.
2. `zmags mags`, `zmags show zmag-02`, `zmags bin`.
3. `zmags copy <a third mag> zmag-02`: serve's answer, then the copy is listed and finishes. `zmags copy <same> zmag-02` is refused ("already on").
4. `zmags evict <a mag on zmag-02>` is refused: "1 zmag copy(ies); evicting needs two".
5. `zmags auto on`, then `zmags auto off`.

### P21 zmags: root actions with the hidden prompt
Check zmag-02's serials and WWNs first. For each action, type the password at magvault's own prompt (`… needs your sudo password:`, no echo):
1. `magvault zmags status zmag-02`: state, layout mirror, errors, scan, both drives (no password).
2. `zmags drives`: no raw drives; the left-out list (no password).
3. `zmags smart <ZC20L911's sdX>`: the SMART panel. The log has `Read SMART of … by magvault`.
4. `zmags selftest <ZC20L911's sdX>`: started. After a few minutes, `smart` again shows the self-test result.
5. `zmags scrub zmag-02`: started. `status` shows the scrub line.
6. A wrong password once on purpose: `sudo did not accept the password; nothing was run`, with a WARN line.

### P22 zmags: eject and import from the command line, the password on stdin
`printf '%s\n' "$MV_SUDO_PW" | magvault zmags eject zmag-02`, then the same for `zmags import`. Use only `MV_SUDO_PW`, as §10 says.
1. The safe-import steps are logged as in P05.
2. zmag-02 is back ONLINE and mounted, and its copies still count.
3. `magvault zmags eject zmag-02 </dev/null` with an empty stdin is refused before sudo: `needs the sudo password …; nothing was run`.

### P23 zmags new: refusals only
1. `zmags new sdzz --role backup` is refused before the helper (not a raw drive here, or not a disk name).
2. `zmags new sdzz` is refused ("needs --role").
3. Nothing is erased: there are no spare drives. Do not name a wildraid drive.

### P24 zmags snapshots
1. `sudo zfs snapshot zmag-02@p5-test`. This is the one typed zfs command.
2. `magvault zmags snapshots zmag-02` lists it.
3. `zmags hold zmag-02@p5-test`: held. `zmags destroy zmag-02@p5-test --yes` is refused by zfs (held), with the reason.
4. `zmags release`, then `zmags destroy … --yes`: destroyed, and logged.

### P25 Producer
As magvault-producer:
1. Each of these is refused with its admin wording:
   - `magvault keys`
   - `magvault profiles`
   - `magvault zmags import`
   - `magvault settings set bins x`
2. `magvault logging` and `magvault mags` work, read-only where the screens are.
3. In the TUI, `p` shows the "Profile Editor" notice. `k`, `s` and `z` are refused as before. Capture the dashboard.

### P26 Screen tour
The whole of `docs/screen-tour.md`, at 150x42 and 120x36, including its new Profile Editor row. Write `index.md` with one line per capture, and list every state not captured with why. Read every capture and write the screen review (§11).

### P27 End state
1. Recorded the same way as P02.
2. zmag-02 imported, ONLINE, auto-backup off.
3. The test keys revoked: `magvault keys` is as in P02.
4. No `p5-*` profile files.
5. The P5-cuts export and its event files stay (there is no delete for an export yet). The logging changes are reverted.
6. A scrub of wildraid: no errors. CRC counts unchanged. dmesg has no new SATA or amdgpu errors.
7. Search the report and every capture for the password (§10), and for `PRIVATE KEY`.

## Report

Follow the layout in §10:
- the status line
- the rules kept and any slips
- a PASS / FAIL / SKIPPED table P00–P27
- the evidence (log lines with timestamps)
- the screen review
- the numbered findings, each with a suggested fix
- the sha256s
- the backup location.

A FAIL in P07–P09, P12–P13 or P20–P24 blocks. Stop there and report.

The security review of Phase 5 (the new command paths, the key handover, the password on stdin, the profile files) is done on the code alongside this run. Its findings go into the same close-out.
