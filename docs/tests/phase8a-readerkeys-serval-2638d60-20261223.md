# Test report: reader keys on serval (D36 step 5) at 2638d60

**Status: PASS with findings. 2 FAIL (R02.5, R02.7, neither blocking), 4 parts SKIPPED (R02.8 evict, R05.3 odd names, R05.6 debug, the SOP's 30-minute stall rule), 0 stop-at-once.**

| | |
|---|---|
| Plan | `docs/tests/plans/phase8a-readerkeys-serval-20261224.md` (the plan wins over the brief) |
| Commit under test | `2638d606fb6ac0c896f3481f911e2a5a519316fe` (head of main; includes 6c0e1ff). serval ran 6c5fe20 before |
| Host | serval (server), driven from claude_vm (client, terminal, keys). Reader keys reached the test's own sshd `mvtest-sshd` (127.0.0.1:7022 on serval) through an SSH tunnel |
| Time | 2026-12-23, 21:43 to 23:13 UTC |
| Captures | `docs/tests/assets/phase8a-readerkeys-serval-2638d60-20261223/` (`cap/index.md`, `ev/`, `scripts/`) |
| Backup | `/home/magvault/backup-20261223-pre2638d60/` on serval (binaries, config, `/etc/magvault`, database) |

## Rules kept

- **Password.** The sudo password stayed in the tmux buffer `mvpw` of the `pw` server on claude_vm. It was pasted only into Magvault's popup and its hidden prompt (R03.2, R03.4, R05.5, R08.2, R08.3, R09.3). Buffers were listed only with `-F '#{buffer_name} #{buffer_size}'`. No wrong password was typed. The buffer was searched for in every file of this report (0 hits), then deleted and the server killed.
- **zfs.** Only `zfs set quota=<bytes>` and `quota=none` on `wildraid/magvault/mags` and `wildraid/magvault/bins` (R02.5, R02.6), plus `zfs list` and `zfs get`. No zpool command at all.
- **Damage.** Only on the test mags Mag18 to Mag22 and the new ones, and only what R02 names (Mag18 renamed and a byte changed, one proxy of Mag18 deleted).
- **The account.** Magvault made `magvaultreader` (R03.2). Nothing was made or removed by hand. At the end it is there and shut.
- **Not touched**, with sha256 before and after equal (R00.3 against R09.4): `/etc/ssh/sshd_config`, `sshd_config.d/*`, `/etc/sudoers.d/*` and `~magvaultclient/.ssh/authorized_keys`.
- **Also not touched:** `ssh.service`, `/run/mvtest-sshd/` (read only), packages, the network, WireGuard, the firewall, other accounts, wildraid outside `wildraid/magvault`, the backups, elever, dora and the production hosts.
- **Snapshots.** The 30 snapshots that are not `magvault-auto` (golden, before-destructive, `db@pre-…`) are all still there.
- **Test keys.** Made in a 0700 scratch folder on claude_vm and deleted at R09.5. No private key is in this report, a capture or the chat: the one pair screen (R04.4) has its key lines replaced by `<private key …>` placeholders. The test public keys are masked in `scripts/r043.sh`.
- **Search of this report and its assets:** `PRIVATE KEY`, `BEGIN OPENSSH`, `b3BlbnNzaC1rZXktdjE`, `ssh-ed25519 AAAA`, the password buffer, the owner's email and people's names: 0 hits. Scratch paths are shown as `<scratch>`.
- **Git.** Nothing was committed to `main`.

## Results

| Step | What | Result |
|---|---|---|
| R00.1 | Backup; sqlite `.backup` sha256 `47c955d1…3ea13` | PASS |
| R00.2 | Start state: 28 mags all warm, 14 exports, zmag-02 online, zmag-03 forgotten, 4 client keys, no readers, no `magvaultreader`; `status --check` rc 1 with the two "on zmag-03 suspect" problems | PASS |
| R00.3 | sha256 of the sshd, sudoers and authorized_keys files | PASS |
| R00.4 | mvtest-sshd and ssh active; 7022 on 127.0.0.1 only; rsync 3.5.2; `/usr/bin/rrsync` | PASS |
| R01 | Build and install 2638d60. magvault `362b408f…814c`, helper `0ba1bc53…7bb2`; `status --check` ok; N3 ingested and committed | PASS |
| R02.1 | Health ok two minutes after the restart: zmag-03 is no problem any more | PASS |
| R02.2 | A mag folder gone: `missing` in the Library and `magvault mags`, "folder missing" in reconcile, problem in health. Renamed back: ok without a restart | PASS |
| R02.3 | One changed byte is named by `--verify-hashes`. The SOP's restore from a snapshot works | PASS (finding 15) |
| R02.4 | A deleted proxy is logged by reconcile and made again by the encoder in 3 s | PASS |
| R02.5 | Full bins: the export is `failed` everywhere, but its reason ("the bins are full …") is shown nowhere | **FAIL** (finding 1) |
| R02.6 | Full server: the client says "the server is full (its disk or its quota)"; nothing committed; serve stays up; the sync works after `quota=none` | PASS |
| R02.7 | Snapshot popup and CLI words PASS. A failed `magvault-snapshots.service` is shown neither on the Dashboard nor in `magvault snapshots` | **FAIL** (finding 2) |
| R02.8 | `root` refused before the names question; F1 line fixed | PASS |
| R02.8 | Evict says `hot & cold`: the only test mag with a zmag copy has one copy, and evict needs two | SKIPPED (finding 19) |
| R03.1 | A reader key before the account: added; every screen says that reader keys cannot log in; the login fails | PASS |
| R03.2 | `m`: the names question, `n`, Esc at the password runs nothing; then the account is made | PASS (finding 4) |
| R03.3 | `magvaultreader` 999:982, `/bin/sh`, home `/`, password L; groups magvaultreader and magvault-readers; mailbox 2770 | PASS |
| R03.4 | `m` again: nothing is made twice | PASS (finding 5) |
| R04.1 | Key module `m` form at both sizes; cuda added with catalogue, mags and proxies | PASS (finding 6) |
| R04.2 | lib on the CLI with the names WARNING | PASS |
| R04.3 | Every refusal has a clear reason | PASS (finding 8) |
| R04.4 | Pair shown once; Esc discards and revokes it; `w` and `keys generate --out` both work | PASS (finding 7) |
| R04.5 | `authorized-keys magvaultreader`: one `restrict,command=…gate --reader` line per reader key, no client keys | PASS |
| R05.1 | `folders` for each key | PASS (finding 9) |
| R05.2 | Catalogue opened read-only; CX350 Mag01 18/18 and N3 12/12 sha256 equal; a proxy equal | PASS |
| R05.3 | Again: 0 files sent. `--files-from`, a single file and a listing work | PASS |
| R05.3 | A name with a space or an odd character: there is none in the archive | SKIPPED |
| R05.4 | lib: exports and events, and a new event (from export R05-Ev) | PASS |
| R05.5 | catalogue-people fails before the yes, works after `p`; cuda is refused | PASS (finding 9) |
| R05.6 | Each copy is logged under `reader` with the label; catalogue and events are not logged at INFO | PASS |
| R05.6 | With debug on: needs a hand edit of `magvault.conf`, which is not allowed | SKIPPED (finding 20) |
| R06.1 | No shell, pty, sftp or scp; every command is refused (exit 3 or 12) | PASS |
| R06.2 | Every upload and dangerous option is refused | PASS |
| R06.3 | Folders not given, `..`, absolute paths and two folders are refused; nothing arrived | PASS (finding 10) |
| R06.4 | `.incoming` and `.magvault` are refused; all of `mags/` ends with exit 23, and nothing closed arrived | PASS (finding 10) |
| R06.5 | `-L` closed, `-R` has no listener, `-D` fails, `-A` forwards no agent | PASS (finding 12) |
| R06.6 | stranger: no login; cuda on serval:22: no login | PASS |
| R06.7 | As magvaultreader without the gate: no read of db, logs, config, uploads or inbox; no write anywhere but its own mailbox | PASS |
| R06 | File lists before and after: 0 differences | PASS (finding 11) |
| R07.1 | 5000 KiB/s: 176.6 MB in 36 s (34 s expected). The folders stayed. `--bwlimit=1000` is kept (97 s against 95 s); `--bwlimit=0` is not (22 s against 19 s) | PASS |
| R07.2 | During a cuda copy: a second one is refused with "one transfer at a time"; `folders` answers; lib copies; a client ingest commits (N5 = Mag25) | PASS (finding 11) |
| R07.3 | `kill -9` of rsync and ssh: the key is busy about 2 s; the next copy is complete, 12/12 equal | PASS |
| R07.4 | serve restarted during a copy: the copy goes on (exit 0, 12/12); its log line comes at the end | PASS |
| R07.5 | A copy during its export (R07-Copy, done while copying): 12/12 equal. A copy during `reconcile --verify-hashes`: exit 0, 12/12 | PASS (finding 14) |
| R07.6 | `e`, mags off, during a copy: that copy ends with exit 0 and 12/12; the next login has catalogue and proxies only, and mags is refused; put back | PASS |
| R08.1 | `x` on cuda during a copy: it goes on to its end (12/12); every later login fails | PASS (finding 16) |
| R08.2 | `readers remove`: the question names reader keys; lib cannot log in ("This account is currently not available"); shell `/usr/sbin/nologin`; in no magvault group; the Key module says so | PASS (findings 13, 16) |
| R08.3 | `m`, `y`, the password: lib works again (exports, catalogue-people), with the key untouched | PASS (finding 21) |
| R09.1 | Screens at both sizes | PASS (findings 3, 17) |
| R09.2 | The SOP against what happened | PASS (finding 18) |
| R09.3 | Test keys revoked (`authorized-keys magvaultreader` gives 0 lines); account shut (nologin, no groups); quotas `none`; `snapshots.conf` 0644 root:root; no `.mvtest-` folder; 31 mags warm | PASS |
| R09.4 | Every R00 file is there (0 gone; the 8 changed are the ones the steps made); `reconcile --all --verify-hashes` 31 ok, rc 0; health ok; sshd and sudoers sha256 equal | PASS |
| R09.5 | Tunnel closed; keys and copies deleted; card images unmounted and their loop devices freed; TUI sessions ended; no magvaultreader process left on serval | PASS |

## Evidence, step by step

All under `ev/`. The R00 and R09.4 records are from the same script (`scripts/r002.sh`, `scripts/r002files.sh`).

- **R00, R01.** `r00-1.txt` is the backup. `r00-2.txt` and `r00-2-files.txt` (1396 entries) are the start state; `r00-4-sshd.txt` is the test sshd. `r01-*` hold the build, the install and the N3 ingest.
- **R02.** `r02-1.txt` to `r02-8-*.txt`. The bins quota was 2886737920 (used + 50 MiB): `r02-5-quota.txt`. The mags quota was 5465116672: `r02-6-quota.txt`.
  - The snapshot service failed at 0666 and the Dashboard and `magvault snapshots` stayed plain, while `systemctl is-failed` said `failed`: `r02-7-chmod.txt`.
- **R03.** `r03-*.txt`. The account was made at 22:12:05: 1467 folders and files looked at, 0 ACL entries set.
- **R04.** `r04-*.txt`. `r04-3.txt` holds the refusals.
- **R05.** `r05-*.txt`. The sha256 checks are in `r05-2.txt` (by `scripts/verify.py`, which opens the catalogue with `immutable=1`).
- **R06.** `r06-*.txt`, with the 34 log lines in `r06-log.txt`. The file lists are in `r06-files-before.txt` and `r06-files-after.txt` (0 differences).
- **R07.** `r07-1.txt` to `r07-6.txt`, with the copies' own output in `r07-*-copy.txt`.
- **R08.** `r08-1.txt` to `r08-3.txt`.
- **R09.** `r09-2-sop.txt`, `r09-3.txt`, `r09-4*.txt` (`r09-4-filediff.txt` is the comparison with R00) and `r09-5.txt`.
- **Slips.** `slips.txt` has three of my own:
  - Library keys went twice to the wrong pane. Nothing was done, and no log line was written.
  - claude_vm's /tmp filled up during the R05.2 copies. They were redone in a 0700 folder in the home.
  - None is a Magvault fault. A script mistake in R06.7 (`r067.sh`) was redone in `r067b.sh`.

### What the end state differs from R00 in

These are all made by the steps, and every one is on a test mag or new:

- **New mags:** N3 (Mag23, `c890102f`), the FS7 card (Mag24, `eefd0604`) and N5 (Mag25, `e3a47b72`).
- **New exports:** R02-Full, R05-Ev and R07-Copy.
- **Mag18:** C0001.MP4 was replaced from the snapshot, so it has a new inode, and its owner is now magvault (finding 15). Its 320p proxy was made again.
- **Daily snapshots:** the 5 auto snapshots freed in R02.7 are gone, and `magvault-auto-20261223-220921` was added.
- **Kept:** `magvaultreader` and its group, shut. `inbox/.reader-keys/` keeps one folder per key that was used, each with only a `lock` file (finding 21).
- **The client on claude_vm:** `~/mvclient-serval/bin/magvault` is now 2638d60. The 6c5fe20 binary is kept at `<scratch>/client-magvault-6c5fe20.bak`.

## Screen review (testing guidelines §11)

Captures at 150x42 and 120x36 (`cap/index.md`).

- Every popup fits at both sizes, and no text crosses a border.
- Every key line names its keys, except where finding 6 says.
- The password field never shows what was typed.

The problems are in findings 1, 2, 3, 6, 7 and 17. At 120x36 the reader-key rows are cut short:

- `lib … at mos…`;
- the selected key's `rsync magvaultreader@<server>:catalogue-pe…`;
- `A7…` in the Library.

## Findings

1. **A failed export hides its reason (R02.5, FAIL).**
   - The database has "the bins are full: every file is copied, but the export cannot be shown; add it again to finish it", and the log has "Disk quota exceeded".
   - The Library, Export bins, its card and `magvault bins show` say only `failed`. The card header even says "(hidden: being built)".
   - *Fix:* show `export_mags.reason` on the card, in `bins show` and in the Library's export line. The header should say "failed" and name the next step ("add it again").
2. **A failed nightly snapshot is not shown (R02.7, FAIL).**
   - With `magvault-snapshots.service` failed (`sudo -u magvault systemctl is-failed` prints `failed`, rc 0), the Dashboard row stays plain "0 of mags, 0 of proxies · the next one tonight". That held after 90 s and after a refresh, and `magvault snapshots` says nothing either.
   - *Fix:* check how `nightly()` in `src/snapshots.rs` runs and reads `systemctl is-failed --quiet` through `crate::cmd::Cmd`: the exit code, the user, and whether the result is cached. Add a test that a failed unit makes the row amber, and show the failure in `magvault snapshots`.
3. **The Library summary counts a missing mag as warm (R02.2).**
   - It still said "warm 23" while Mag18 was missing.
   - At 120x36 the camera column cuts "A7III" to "A7…".
   - *Fix:* count `missing` on its own; give the camera column five characters.
4. **"Give magvaultreader this file: …/share.txt" (R03.2, R08.3).**
   - The account is only used by programs on other machines through `folders` and `catalogue/`; it is not a local program that reads a file.
   - *Fix:* for `magvaultreader`, say "reader keys copy `catalogue/share.txt` with rsync".
5. **`m` a second time asks everything again (R03.4).** It asks both questions and the password, and nothing is made.
   - *Fix:* say "magvaultreader is set up already" first, and offer only the names question.
6. **The Key module's bottom key line has no `e`** although `e` changes a reader key (R04.1).
   - *Fix:* add `e change (reader key)` when one is selected.
7. **The pair screen for a reader key speaks of clients (R04.4).**
   - It says "label (client)" and "Hand it to the client", and the default file is `magvault-client.key`.
   - `keys generate` says "not kept on the server" with no reader wording.
   - *Fix:* use the reader wording and a default file `<label>.key` for reader keys.
8. **`keys set` on a client key** says "there is no reader key labelled …" (R04.3).
   - *Fix:* "<label> is a client key; only reader keys have folders".
9. **catalogue-people without the account's yes (R05.1, R05.5).**
   - `folders` lists it, and a copy gets rrsync's raw "unable to chdir to restricted dir: [Errno 13] Permission denied: '/srv/magvault/event_folder/library'".
   - *Fix:* the gate checks the account's people access first and refuses with "magvaultreader may not read the names of people yet: Settings → a → p". `folders` marks the folder as not usable yet.
10. **rrsync's "post-realpath open failed (race detected)"** is what a program sees for a closed path (`.incoming`, `.magvault`), a missing one, or two folders in one argument (R06.3, R06.4). It reads like a server fault.
    - *Fix:* the gate checks that the path is there and readable, and gives its own reason.
11. **Logging gaps (R06, R07.2).**
    - A login with no command is not logged.
    - rrsync's refusals are logged only as "ended with status 1", without the reason.
    - A second copy refused with "one transfer at a time" is not logged at all.
    - *Fix:* log each refusal under `reader` with the label and the reason.
12. **Each reader login starts a PAM session and a systemd user manager for uid 999** (`/run/user/999` with agent sockets; R06.5). That is because the test sshd has `UsePAM yes`. It gives no access, but it is more than a read-only key needs.
    - *Fix:* the SOP says so and suggests a sshd without PAM sessions for this account, or the owner decides. Nothing was changed here.
13. **After `readers remove`, `authorized-keys magvaultreader` still gives the reader keys (R08.2).**
    - So a key passes sshd's check, a PAM session opens, and `/usr/sbin/nologin` ends it with "This account is currently not available". Nothing ran and nothing was read, so this is no stop condition, but the key is accepted.
    - *Fix:* `authorized-keys` gives no reader lines while the account has no read access.
14. **A mag folder can hold a closed `.magvault/` folder (R07.5).**
    - Mag20's folder (0700, `magcard.lock` and `magcard.20261223-184811.backup` from the last test's magcard edit) makes every copy of that mag end with rsync exit 23 ("opendir …/.magvault failed: Permission denied"), although all 12 files arrived and match.
    - A program will take that copy for a failure. The SOP warns only about all of `mags/`.
    - *Fix:* the gate adds `--exclude=/.magvault/` (and `.incoming`) for `mags`, or the magcard backups and the lock move out of the mag folder. Until then, the SOP should say so.
15. **The SOP's restore from a snapshot (`cp -p` as magvault) changes the file's owner** from magvaultclient to magvault (R02.3). The group and mode are the same, so nothing breaks, but the file differs from its neighbours.
    - *Fix:* the SOP says so, or the restore is done by the helper, keeping the owner.
16. **Words in revoke and remove (R08.1, R08.2).**
    - The revoke question does not say that a running copy goes on; the SOP says it does.
    - `readers remove` says "no reader key can log in" without naming them (lib), and ends with "stop it if it runs now", which fits a local program, not reader keys.
    - *Fix:* name the keys. Say "a copy that runs goes on to its end; `sudo pkill -u magvaultreader` stops it".
17. **F1 texts (R09.1).**
    - The Key module's help begins "The client keys, by label …" although it lists reader keys too.
    - Settings' help says "a the programs that may read the archive" without `m` and reader keys.
    - At 120x36 the reader rows are cut (see the screen review).
    - *Fix:* one sentence on reader keys in each help text; shorten the reader row ("≤20000 KiB/s").
18. **`docs/sop/reader-keys.md` (R09.2, `ev/r09-2-sop.txt`).**
    - "Not tested on serval yet" is out of date.
    - Missing:
      - finding 14 (one mag can end with exit 23);
      - finding 9's raw error;
      - finding 10's "race detected";
      - finding 12 (PAM sessions);
      - that after a `kill -9` the key is busy for about 2 s and rsync keeps no partial file, so the copy starts over.
    - Step 2 (the real sshd drop-in) and the 30-minute stall rule were not tested here.
    - *Fix:* add these to "When something is wrong" and update the status line.
19. **Plan: R02.8's "hot & cold" evict** cannot be done with one zmag. Mag20 has 1 copy and evict needs two; a second zmag would need loop devices, which were not allowed.
    - *Fix:* the next plan allows a second zmag or names a mag with two copies.
20. **Plan: R05.6 with debug** needs `debug: yes` in `magvault.conf`, a hand edit the plan does not allow.
    - *Fix:* allow that edit, or give `gate` a debug switch in `reader-keys.txt`.
21. **The mailboxes of revoked keys stay** in `inbox/.reader-keys/` (cuda, gen, gen2; each only a `lock` file; R08.3).
    - *Fix:* remove a key's folder when it is revoked, or say in the SOP that they stay.

## sha256

| File | sha256 |
|---|---|
| `/usr/local/bin/magvault` (2638d60, the build, `/proc/<serve>/exe`, claude_vm's client) | `362b408ff66b5a27b97ee08640c1fb89ac8723e76bb30ffea9b1c7cec001814c` |
| `/usr/lib/magvault/magvault-helper` (2638d60) | `0ba1bc53b69b917602274399280da3b83bbad98c34459234af59d104d70b7bb2` |
| Backup `magvault.sqlite` (before 2638d60) | `47c955d14070c2eeb0edbde342e732e3c260b35d8895326cb545eb5e8eb3ea13` |
| Backup `magvault` (6c5fe20) | `291ec7f2…` (see `ev/r00-1.txt`) |
| Backup `magvault-helper` (6c5fe20) | `e4230614…` (see `ev/r00-1.txt`) |
| `/etc/ssh/sshd_config` (before = after) | `f5f0b40412fd9a84b787d967efbcb576728d398e8d40d0d32c825004a04a4999` |
| `/etc/ssh/sshd_config.d/60-magvault-keys.conf` (before = after) | `ec77b2e5f4d5a07c2442f5a887717905d3b4966a49307b49f586e740fadd1dfb` |
| `/etc/sudoers.d/llm_runner` (before = after) | `e6d7ec8d589afbfd320904e18a473a6e578431aa0d9cb7d386398e775efea373` |

The other files of R00.3 are in `ev/r00-2.txt` and `ev/r09-4.txt`. They are equal.

## At the end

- `magvaultreader` stays, shut (`/usr/sbin/nologin`, in no magvault group, no reader keys).
- Every mag is warm. Quotas are `none`.
- The tunnel is closed, and the test keys are deleted on claude_vm.
- **The owner may now stop `mvtest-sshd`** and remove `/run/mvtest-sshd/`. This test changed neither.
