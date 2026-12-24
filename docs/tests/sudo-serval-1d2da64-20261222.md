# Hardware test: the sudo test on serval, 1d2da64, 22 December 2026

**Status: PASS.** Every step S00–S08 passes; there is no FAIL, blocking or not. Three findings, none of them a failure of a step (below). Tester: the Grok bot, from claude_vm and serval only. Plan: `docs/tests/plans/sudo-serval-20261223.md`.

- **Commit under test:** `1d2da643fd4d1d8d198428028db9f2fb4ef16e18` (head of `main`, includes `1d2da64`). Installed build on serval: `magvault 0.1.0 (1d2da64)`; client on claude_vm: `magvault 0.1.0 (1d2da64)`. Not rebuilt (S02).
- **Earlier stop:** the first attempt (14:33 SAST) stopped at S00 because `/etc/sudoers.d/magvault-test` (`magvault ALL=(root) NOPASSWD: ALL`) was still on serval. On the owner's instruction it was removed at 14:47 SAST (`sudo rm /etc/sudoers.d/magvault-test`), and the test was run again from S00.
- **Times:** serval's clock and logs are UTC; SAST = UTC + 2.

## Rules kept

- Worked from claude_vm and serval (`ssh serval`) only. elever, dora, serilla and production hosts not touched.
- No `zpool` command typed by hand, read-only ones included. The only typed `zfs` command was S06.1's `sudo zfs snapshot zmag-02@sudo-test`; the snapshot was destroyed through `magvault zmags destroy`.
- `zmags new`, `zmags replace`, `zmags clear` not run. wildraid and its drives, the old pool `zmag`, OS disks, sshd, `authorized_keys`, WireGuard, `/etc/multipath.conf`, mpatha/mpathb, Z1Z91EMK not touched. SMART and self-test only on zmag-02's first drive (sdb, ZC20L911). Nothing deleted on serval; `/home/magvault/config/""` stays.
- zmag-02's drives checked by `lsblk` (serial and WWN) before each drive or pool action: sdb ZC20L911 · 0x5000c500a280b904, sdd 314AKTRKFWCC · 0x5000039aabb80159.
- The password came from the environment (`SERVAL_MAGVAULT_PASS` on the bot's own computer, the plan's `MV_SUDO_PW`) and went only through stdin into a tmux buffer (`tmux load-buffer -`, `paste-buffer -d`, buffer deleted at once; `list-buffers` empty afterwards) or into `magvault`'s stdin (S05). Never an argument, file, log, capture or report.
- Exactly two wrong passwords on purpose (S03.4, S07.1). No other refusal of the right password. No code changes. No commits to `main`.

## Steps

| Step | Result | Evidence |
|---|---|---|
| S00.1 no password-free sudo for magvault | PASS | After the removal, `/etc/sudoers.d/`: README, llm_runner, llm_runner_reset, llm_runner_setup, magvault-zmag, serval-test-nopasswd, zfs. `sudo -l -U magvault`: only `(root) /usr/lib/magvault/magvault-helper`. `magvault-zmag`: `Defaults:magvault timestamp_timeout=0` and `magvault ALL=(root) /usr/lib/magvault/magvault-helper` (no NOPASSWD). |
| S00.2 password check | PASS (see finding 1) | `sudo -k -S true` as magvault was refused by sudo-rs with "I'm sorry magvault. I'm afraid I can't do that": `true` is not a command magvault may run, so sudo never checked the password (no PAM line in auth.log). `sudo -k -S -v` as magvault with the password on stdin: exit 0. |
| S01 backup and start state | PASS | Backup `/home/magvault/backup-20261222-pre1d2da64-sudotest/` (see finding 3): binaries, config, /etc/magvault, unit, `sqlite3 .backup` of the database (integrity_check ok). No ZFS snapshot of the database. zmag-02 primary, here, mounted, ONLINE, mirror, 3 copies (P-Close_VG20_Mag01, ServalTest_A7III_Mag04, ServalTest_A7III_Mag13); auto-backup off; no snapshots; faillock empty; no SATA/amdgpu errors in dmesg. |
| S02 build and install | PASS (not needed) | Installed build already 1d2da64 on serval and claude_vm. sha256 below. |
| S03.1 SMART, hidden prompt | PASS | `zmags smart sdb`: prompt, password, "SMART of sdb read" (ST2000NM0055-1V4104, PASSED, 33 C, 54960 h, reallocated 0, pending 0). Log 12:59:45Z `Read SMART of sdb by magvault: SMART of sdb read`. |
| S03.2 self-test | PASS | 13:00:08Z `short self-test started on sdb`. `smart` again at 13:03:40Z: `self-test  Short offline Completed without error`. |
| S03.3 scrub | PASS | 13:04:17Z `scrub of zmag-02 started`; status during: "scrub in progress … 50.76% done"; after: "scrub repaired 0B in 00:00:09 with 0 errors on Tue Dec 22 13:04:25 2026". |
| S03.4 wrong password once | PASS | "error: sudo did not accept the password; nothing was run"; 13:05:03Z WARN `Read SMART of sdb by magvault failed: sudo did not accept the password; nothing was run`; no SMART read logged. |
| S03.5 empty answer | PASS | Enter with nothing typed: "error: sudo did not accept the password; nothing was run"; 13:05:34Z WARN, no SMART read. |
| S04.1 Esc cancels scrub popup | PASS | Popup "Scrub zmag-02 needs your sudo password."; Esc: status line "Scrub zmag-02: cancelled; nothing was run"; no scrub in the log; status unchanged. |
| S04.2 nothing runs before sudo accepts | PASS | `m` on sdb: popup; before Enter the last log line was still 13:05:34Z; after the password and Enter: 13:08:19Z `Read SMART of sdb by magvault`; SMART panel filled. |
| S04.3 self-test from popup | PASS | `t`, popup, password: "short self-test started on sdb; m reads the result in a few minutes"; 13:09:12Z logged. |
| S04.4 popup states captured | PASS (running state not captured) | empty, typed (dots only), refused captured; the "running" state was too brief to capture. Popups again at 120x36. |
| S05.1 eject, password on stdin | PASS | "zmag-02 ejected; its drives can be removed"; `zmags`: "not plugged in"; 13:11:04Z logged. |
| S05.2 import, password on stdin | PASS | "zmag-02: imported"; here, mounted, ONLINE; safe-import steps logged 13:11:18Z (found … ONLINE; imported unmounted and off the boot list (-N, cachefile=none, -d /dev/disk/by-id); checked; setuid/devices/exec off, mounted nosuid,nodev,noexec; on the boot list); 3 copies still counted. |
| S05.3 eject with empty stdin | PASS | exit 1, "error: Eject zmag-02 needs the sudo password: on the terminal, or one line on stdin; nothing was run"; zmag-02 still here, mounted. |
| S06.1 snapshot by hand | PASS | `sudo zfs snapshot zmag-02@sudo-test`, exit 0. |
| S06.2 listed | PASS | `zmags snapshots zmag-02`: `zmag-02@sudo-test  2026-12-22T13:11:33Z  0 B`. |
| S06.3 hold, destroy refused | PASS | "zmag-02@sudo-test held" (13:11:50Z), held = yes. destroy --yes: "error: magvault-helper: zmag-02@sudo-test is held; release it before destroying" (13:12:11Z WARN). |
| S06.4 release, destroy | PASS | "released" (13:13:40Z); "zmag-02@sudo-test destroyed" (13:28:50Z); `snapshots`: "no snapshots on zmag-02". Nothing else destroyed. |
| S07.1 wrong password in the eject popup, then right | PASS | Wrong: notice "Eject zmag-02 did not run — sudo did not accept the password; nothing was run", status line "Eject zmag-02 did not run: the reason is in the notice and the log"; 13:29:27Z WARN; zmag-02 still here. Right: "zmag-02 ejected; its drives can be removed"; 13:30:06Z logged. |
| S07.2 import in the TUI | PASS | `i`, popup, password: "zmag-02: imported"; right pane "primary · local · ONLINE", 3 mags; status ONLINE, mounted; 13:30:46Z safe-import steps. |
| S07.3 status line | PASS | Each status line whole at 150x42. |
| S08.1 end state | PASS | As S01: zmag-02 here, mounted, ONLINE, auto-backup off, same 3 copies, no snapshots. |
| S08.2 failed sudo logins | PASS (see finding 2) | auth.log: failed checks at 13:05:02Z (S03.4), 13:05:31Z (S03.5, empty answer), 13:29:24Z (S07.1); no others. faillock empty; account not locked. |
| S08.3 dmesg | PASS | 0 SATA/amdgpu error lines, as at S01. |
| S08.4 report | PASS | This report; password search below. |

## Screen review

All 15 captures were read. The sudo popups (scrub, SMART, self-test, eject, import) show the whole prompt, "Enter run · Esc or Ctrl-C cancel (nothing is run)" and "The password goes to sudo only; it is never logged." at 150x42 and 120x36. The typed password shows as dots only (`cap-s04-typed-dots-150x42.txt`). The refusal notice in S07 is whole, with "any key closes". Status lines after cancel, refusal, eject and import are whole. No overlap, cut-off text or wrong selection found. No colour captures were needed for these checks.

Not captured: S03.1 result (the capture file came out empty; the session history in `ev/s03-s06-hidden-prompt-session.txt` has it), S05 and S06 command-line output (recorded in this report), and the popup "running" state.

## Findings

1. **S00.2's check cannot work as written.** `sudo -k -S true` as magvault is refused by sudo-rs ("I'm sorry magvault. I'm afraid I can't do that") because `magvault-zmag` allows only `/usr/lib/magvault/magvault-helper`; the password is never checked. *Suggested fix:* write S00.2 as `sudo -k -S -v` (validate only), which checks the password without running a command.
2. **The empty answer (S03.5) counts as a failed sudo login.** auth.log has `password check failed for user (magvault)` at 13:05:31Z for the empty answer, besides the two wrong passwords on purpose, so three failures in all. The account was not locked. *Suggested fix:* have magvault refuse an empty answer before calling sudo, or say in S08.2 that S03.5's empty answer is expected too.
3. **Backup folder name already taken.** `/home/magvault/backup-20261222-pre1d2da64/` already existed from the earlier run of 1d2da64 today, so this run's backup went to `/home/magvault/backup-20261222-pre1d2da64-sudotest/` to avoid overwriting it.

## Slips

- None that broke a rule. Some key presses sent in the same remote command as a capture to a file did not reach tmux (for example `m`, `t`, `i` and window resizes); the screen was checked and the key sent again on its own. No extra password was typed by this.
- The password prompt of S00.2 was attempted once with `sudo true` before the cause was understood; it did not reach a password check (finding 1).

## sha256

```
899c45daa5715b426513c51fe86790a745762a177fbaa5c90c16c119d749fdf7  /usr/local/bin/magvault
156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792  /usr/lib/magvault/magvault-helper
899c45daa5715b426513c51fe86790a745762a177fbaa5c90c16c119d749fdf7  /proc/<serve pid 1456088>/exe
```

## Backup

`/home/magvault/backup-20261222-pre1d2da64-sudotest/` on serval.

## Password search

Before committing, every file of this report and `docs/tests/assets/sudo-serval-1d2da64-20261222/` was searched for the password with a Python script that read the password from its environment (never as an argument). Result: 0 matches.
