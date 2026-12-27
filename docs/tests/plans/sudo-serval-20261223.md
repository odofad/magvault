# Test plan: the sudo test on the test server (Wednesday 23 December 2026)

The steps that need the `magvault` account's sudo password, deferred from the Claude bot's
runs as **sudo: Wednesday** (testing guidelines §9), and the password popup itself. Run by
the Grok bot.

- **From the Phase 5 closing run** (`docs/tests/phase5-close-serval-827ecb7-20261221.md`, C08.2, C09.2, C11): the Phase 5 plan's P21.3–P21.6 (SMART, self-test, scrub, a wrong password), P22.1–P22.2 (eject and import with the password on stdin) and P24 (snapshots).
- **The popup** (§9): a wrong password refused, Esc cancels, nothing runs before sudo accepts; the same actions from the Zmag manager's popups.

- **Server:** The test server (`ssh <test-server>`; passwordless sudo for the user the test server, not for `magvault`). Work from the test client and the test server only. Read `the test server's brief` on the test client first.
- **Tester:** the Grok bot.
- **Commit under test:** the head of `main` (record it; it must include `5f715e4`). If the build installed on the test server is already that commit, it is not rebuilt.
- **Report:** `docs/tests/sudo-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `grok/sudo-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **The Phase 5 plan** is `docs/tests/plans/phase5-serval-20261216.md`. Where this plan differs, this plan wins.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## The password

- It reaches the bot only as the environment variable `MV_SUDO_PW`, set by the owner. If it is not set, stop and ask. Nothing else in a script uses that name.
- It goes only into magvault's popup, magvault's own hidden prompt (`… needs your sudo password:`), or magvault's stdin (S05 only). Into the TUI and the hidden prompt through a tmux buffer: `printf '%s' "$MV_SUDO_PW" | tmux load-buffer -`, `tmux paste-buffer`, `tmux delete-buffer` at once. Never as an argument, in a file, in a log, in a capture or in the report.
- One wrong password on purpose (S03) and one in the TUI (S07). Stop after any other refusal: two more failed logins would lock the account.
- Before committing, search the report and every capture for it: `grep -rF -f <(printf '%s\n' "$MV_SUDO_PW") docs/tests/<report> docs/tests/assets/<name>/` finds nothing. Say so in the report.

## Out of bounds

- wildraid and its drives (YGJ84SWA, YGK4DNBA), the old pool `zmag`, the OS disks, orphan mag folders, the mag folders on zmag-02 from before the wipe of 21 December. No scrub of wildraid.
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard.
- `/etc/multipath.conf`; do not flush mpatha; sdm, sdo, the failing Seagate Z1Z91EMK (mpathb). No SMART read or self-test of any drive but zmag-02's two.
- The alpha server, test machine A and the production hosts.
- No `zpool` command typed by hand, read-only ones included: magvault runs them. One `zfs` command is typed, S06.1's `zfs snapshot`, and no other. Nothing is destroyed but S06's own snapshot, through magvault.
- `zmags new`, `zmags replace` and `zmags clear` are not run.
- Nothing is deleted on the test server otherwise. The empty folder `/home/magvault/config/""` from an earlier run stays.

## Steps

### S00 No password-free sudo for magvault (stop if there is one)
1. `sudo -l -U magvault` (as the test server) and `ls -l /etc/sudoers.d/`: record both. If any rule lets `magvault` run anything with `NOPASSWD` (for example `/etc/sudoers.d/magvault-test`), **stop**: the test cannot show what it is for. Tell the owner; do not remove the file yourself.
2. `sudo -k -S true` as `magvault` with `MV_SUDO_PW` on stdin, once: accepted. This is the check of §10; it counts as no failure.

### S01 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. No ZFS snapshot of the database dataset (no typed `zfs` but S06.1). Record: the build, `magvault zmags`, `magvault zmags status zmag-02` (its drives with their serials and WWNs, finding 15 of the closing run), `lsblk -o NAME,SERIAL,WWN,SIZE,MODEL` for zmag-02's two drives, the mags and their copies, `magvault zmags snapshots zmag-02`, the log's last line, `faillock --user magvault` (or `pam_tally2`, if either is there), dmesg's SATA and amdgpu lines.

### S02 Build and install (if needed)
Build the commit; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client; restart serve. Record the sha256s (both binaries, `/proc/<serve pid>/exe`).

### S03 The hidden prompt: SMART, self-test, scrub, a wrong password (P21.3–P21.6)
As `magvault`, in a tmux pane. Check zmag-02's drive serial and WWN by `lsblk` just before each step that names a drive.
1. `magvault zmags smart <zmag-02's first drive>`: the hidden prompt; the password; the SMART values. The log has `Read SMART of … by magvault`.
2. `magvault zmags selftest <the same drive>`: started. After 3 minutes or more, `smart` again (password again) shows the self-test's result.
3. `magvault zmags scrub zmag-02`: started. `magvault zmags status zmag-02` shows the scrub in its scan row, then its result when done (it is small: wait for it).
4. **Wrong password once, on purpose:** `magvault zmags smart <the same drive>` with a wrong password (type a few letters, not the real one): `sudo did not accept the password; nothing was run`, a WARN line in the log, and no SMART read in the log.
5. **Empty answer:** the same command, Enter at the prompt with nothing typed: refused, nothing run.

### S04 The popups in the Zmag manager
The server TUI as `magvault`, 150x42; then the popup screens again at 120x36 (captures only).
1. **Esc cancels:** pool health (`p`), `b` scrub: the popup; Esc. Nothing runs: no scrub in the log, `zmags status` unchanged.
2. **Nothing runs before sudo accepts:** `m` (refresh SMART) on zmag-02's first drive: the popup; the password; the SMART panel fills. The log line comes after the password, not before.
3. `t` self-test from the popup: started; logged.
4. Capture every popup state: empty, typed (shown as dots only), refused, running.

### S05 Eject and import with the password on stdin (P22.1–P22.2)
No copy or pull running. zmag-02 holds its copies (S01).
1. `printf '%s\n' "$MV_SUDO_PW" | magvault zmags eject zmag-02`: exported; logged; `magvault zmags` shows it not here.
2. `printf '%s\n' "$MV_SUDO_PW" | magvault zmags import`: zmag-02 imported, ONLINE, mounted; the safe-import steps logged as in P05; its copies still count (`magvault zmags mags`).
3. `magvault zmags eject zmag-02 </dev/null`: refused before sudo, `needs the sudo password …; nothing was run`; zmag-02 still here.

### S06 Snapshots (P24)
1. `sudo zfs snapshot zmag-02@sudo-test` (as the test server): the one typed `zfs` command.
2. `magvault zmags snapshots zmag-02` lists it.
3. `magvault zmags hold zmag-02@sudo-test` (password at the prompt): held. `magvault zmags destroy zmag-02@sudo-test --yes`: refused by zfs because it is held, with the reason.
4. `magvault zmags release zmag-02@sudo-test`, then `magvault zmags destroy zmag-02@sudo-test --yes`: destroyed and logged. `snapshots` no longer lists it. Destroy nothing else.

### S07 Eject and import in the TUI, a wrong password in the popup
1. Zmag manager, zmag-02 selected, `x` eject: the popup. A wrong password once, on purpose: refused in the popup, nothing run, zmag-02 still here. Then the right one: ejected.
2. `i` import: the popup; the password; zmag-02 back, ONLINE, mounted, its copies counted.
3. The status line after each says what happened (`… done` or the refusal), whole at 150x42.

### S08 End state
1. Recorded as in S01. zmag-02 imported, ONLINE, mounted, auto-backup off, the same copies as in S01, no `sudo-test` snapshot.
2. The failed sudo logins for `magvault` are the two on purpose (S03.4, S07.1), no more (`faillock`, or `journalctl _COMM=sudo`); the account is not locked.
3. dmesg: no new SATA or amdgpu errors since S01.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location, the password search.
