# Test plan: reader keys through the test server's own sshd, and the cold-mag fixes

Reader keys were tested twice with an sshd of the test's own. The owner decided on
24 December 2026 that the block of `docs/sop/reader-keys.md`, step 2, goes into the test server's real
sshd, and that this is tested here. The alpha server stays as it is until a program on another machine
needs a key there. The fixes of the cold-mags test (`34bbdc7`, `f9c2ca5`) are checked in the
same run.

- **Server:** The test server (`ssh <test-server>`). **Client and "other machine":** The test client. Read `the test server's brief` on the test client first; where it and this plan differ, this plan wins. That holds for `magvault zmags import` of the loop zmag too.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `f9c2ca5`). **Before:** `b1b6f1a`.
- **Report:** `docs/tests/phase8a-sshd-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-sshd-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## What the second server makes ready

- **The block** in `/etc/ssh/sshd_config.d/61-magvault-reader-keys.conf`, word for word as in `docs/sop/reader-keys.md`, checked and loaded. `/root/mvtest-sshd-before/` has `/etc/ssh` and the output of `sshd -T` for four accounts as they were. Nobody but the second server changes anything in `/etc/ssh` or runs `systemctl` on `ssh`.
- One account, `mvtestask`: a system account, no home, `/usr/sbin/nologin`, in no group but its own.
- The password buffer on the test client.

If one of these is missing at S00, stop and say so.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", with no wrong password on purpose. It is `magvault`'s, in the tmux server `pw` on the test client (`tmux -L pw`), buffer `mvpw`. List buffers only with `-F '#{buffer_name} #{buffer_size}'`. If there is none, stop and ask.

## Allowed, and not

**Allowed on the test server:**
- Magvault's own actions; stopping, starting and restarting serve.
- What the steps name below `/srv/magvault`, on the test mags only (Mag18 to Mag28, and new ones).
- zmag-02 through Magvault: copy, eject, import.
- One loop zmag: two sparse files of 3 GB in `/home/<user>/mvloops/` (first check that `/home` has 8 GB free), `losetup` on each, and `/etc/magvault/allow-loop-devices`. All three go in S06.
- As `mvtestask`: `chmod` of its own folder `event_folder/inbox/mvtestask` (S04.5).

**No `zpool` command at all, not even one that only reads.** The last run broke this rule with `zpool list`. The names and the state of the pools come from `magvault zmags`. No `zfs` command that writes. No change to the database by hand.

**Not touched:**
- `/etc/ssh/`, `ssh.service` and `~magvaultclient/.ssh/authorized_keys`: read, never changed, by the tester.
- The rest of the host OS: packages, network, WireGuard, firewall, `/etc/sudoers.d/`, `/etc/multipath.conf`, other services and accounts. Nothing is installed.
- The pool `wildraid`, its drives and its datasets outside `wildraid/magvault`. Every real drive but zmag-02's, and those only through Magvault.
- The snapshots `golden`, `before-destructive` and `db@pre-…`; `/home/magvault/backup-*`; the alpha server, test machine A and the production hosts.

**Keys:** test keys are made in a scratch folder of the test client (0700, not in `/tmp`) and deleted at the end. No private key goes into a report, a capture or a chat.

**An open way back:** before S00 open one SSH session to the test server and leave it open to the end. A session that is open is not ended by anything sshd reads anew.

## Stop at once if

- a new login as the test server, or a client upload, does not work any more. Leave the open session open, and say that the second server must take the block out;
- a reader key gets a shell, writes, changes or deletes anything on the test server, or reads something it was not given;
- a key of one kind logs in as the other account;
- a mag is lost, or comes back with a file that differs;
- anything under "Not touched" changed.

Record the state and report. Do not repair by hand. Any other FAIL is recorded and the run goes on.

## Steps

### S00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record: the build, `magvault mags`, `exports`, `zmags`, `keys`, `readers`, `status --check`; every file below `mags/`, `proxies/`, `bins/` with inode, size, mtime, owner and mode.
3. sha256 of `/etc/ssh/sshd_config`, `sshd_config.d/*`, `/etc/sudoers.d/*`, `/etc/multipath.conf` and `~magvaultclient/.ssh/authorized_keys`.
4. **The block changes one account only:** `sudo sshd -T -C user=<u>,host=localhost,addr=127.0.0.1` for the test server, `root` and `magvaultclient` is the same as in `/root/mvtest-sshd-before/`. For `magvaultreader` only the three `authorizedkeys…` lines differ. `systemctl is-active ssh`; nothing listens on 7022.

### S01 Build and install
Build; install `magvault` and `magvault-helper` on the test server, `magvault` on the test client, the same build, owned by root and 0755. Restart serve. Record the sha256s. No new WARN or ERROR; the health file is `ok` after two minutes.

### S02 Everybody else, with the block in place
1. A new login as the test server with the key it always had. The rate and time of it are as before (three logins, each timed).
2. The client on the test client uploads a small card (**N1**): committed. `magvault` on the client reads the Library.
3. No reader key can log in yet: the account is shut. Add a key **early** (`--folders mags`) and try it: `Permission denied`. Revoke it.

### S03 A reader key through port 22
No tunnel and no `-p`: `ssh -i <scratch>/cuda -o IdentitiesOnly=yes -o ControlPath=none magvaultreader@<<test-server>'s address>`, the address that `ssh -G <test-server>` gives.
1. Settings, `a`, `m`, `n`, the password. The popup says that the account exists already. Then a key **cuda** (`catalogue,mags`, may ask for cold mags) in the Key module.
2. `docs/sop/reader-keys.md`, "On the program's machine", word for word: `folders`, `catalogue/`, one mag. Every SHA-256 is the one in the catalogue.
3. **Refused:** no command (no shell), `id`, `sftp`, `scp`, an upload with rsync, `--remove-source-files`, `mags/../db/`, a folder that was not ticked; `-L`, `-R` and `-D`, each really used; a password login (`-o PubkeyAuthentication=no`).
4. **The two kinds do not mix:** `cuda` as `magvaultclient`, as the test server and as `magvault`; the client's key as `magvaultreader`; a key nobody knows as `magvaultreader`. All `Permission denied`.
5. Two copies at once with two keys, while the client uploads a card. All three end well.
6. **serve stopped:** `cuda` still logs in and copies, and a login as the test server works. Start serve.
7. Revoke `cuda`: the next login fails, without anything done to sshd. Add it again.
8. `magvault readers remove magvaultreader`: no reader key logs in. Give it back: `cuda` works again.
9. What a login leaves: `loginctl list-sessions` and `journalctl -u ssh` for `magvaultreader` during a copy and a minute after it. No session stays. Uploads by `magvaultclient` look as they did.

### S04 The cold-mag fixes
1. **Prepare:** the two loop files, `losetup`, the switch (`sudo install -o root -m 0644 /dev/null /etc/magvault/allow-loop-devices`). `magvault zmags drives` offers those loops and no drive of the OS or of wildraid. A new backup zmag from them (**L**). Copy two small mags to zmag-02 and **L**, evict and clear both: **W1**, one with no `.magvault/` folder, and **W2**, one whose card you change first in the Library (a clip's note, or the location), so that it has one.
2. **Names every zmag:** eject both zmags. Give `mvtestask` read access and the right to ask (`c`). It asks for W1. The answer, `u`, the Dashboard and `magvault zmags pulls` say `dock zmag-02 or <L>`. An export of W1 is started too.
3. `u` says `1 mag(s) asked back …, by 2 requests`, "since" has the time, and the program's line begins with when it ends. `magvault exports show` names the mag and says that its zmag must be docked. Read `magvault zmags` with both zmags away: the columns stay in line.
4. **The card is not written again:** import. W1 comes back with **no** `.magvault/`, and its `magcard.txt` is byte for byte the one on its zmag copy. W2 (asked for by `cuda`: `pull <W2>`) comes back with the `.magvault/` it had, the same backup in it. `reconcile --verify-hashes` is clean for both. The event `mag-pulled` for W1 names `program mvtestask` and `export <name>`.
5. **A closed inbox:** `mvtestask` runs `chmod 0750` on its folder. Within two minutes the health file has `inbox of mvtestask closed to serve`; `magvault readers` and Settings, `a`, say so, with what mends it. `s` there, the password: the folder is 2770 again, a new request is answered, and the health file is `ok`.
6. **Refusals:** `pull <W1> "a⏎b"` (a line break in it): refused, status 3, logged, nothing asked. `rsync -s`: the refusal names `-s`. `--remove-source-files`: the log line says that rrsync refused an option.
7. **The log:** `mvtestask` sends 200 requests at once for a mag that is not there: 200 answers; 20 WARN lines and one that says that more are not logged.
8. **A cancelled pull:** W1 evicted and cleared again, zmags ejected, an export of it. `x` on the request in `u`: the export's mag is `failed`, "cancelled", and the log has a WARN, no ERROR.
9. **Evict again:** `e` on a hot & cold mag in a second TUI that still shows it online: the refusal says `hot & cold`.

### S05 Screens and documents
At 120x36 and 150x42:
1. Key module: the list ("clients", the programs below, `may ask`), the form (↓ goes on to "may ask for cold mags", Space ticks it, F1 works), a refusal in place of "sent to serve".
2. Settings, `a`: the list with a long warning clear of the border, F1, the question of `x` for a program that may ask. Settings' own F1.
3. The Dashboard with three long requests: a wrapped row goes on under its text. Its F1 has the Cold pulls row.
4. `u`: the list, the question, the empty list (no `x` on the key line), F1. The Zmag manager's key line.
5. The Library with a mag whose folder is renamed to `mags/.mvtest-<folder>`: "missing" is clear of the border. Rename it back.
6. `docs/sop/reader-keys.md` and `docs/sop/read-access.md` against what happened.

### S06 End state
1. Every mag back online. Eject and forget **L**, `losetup -d` its loops after checking each one's file, delete `/home/<user>/mvloops/` and `/etc/magvault/allow-loop-devices`. zmag-02 is ONLINE, the health file is `ok`.
2. Revoke every test key. `magvault readers remove` for `mvtestask` and `magvaultreader`: the account is shut again, so the block lets nobody in. `inbox/` and `answers/` have nothing of theirs left.
3. **The block stays in the test server's sshd** if no "Stop at once" came up. A last new login as the test server and a last upload.
4. As in S00.2 and S00.3: every mag of S00 is there, `reconcile --all --verify-hashes` is clean, the files of S00.3 are the same.
5. Delete the scratch folder with the keys and the password buffer.
6. The report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password, for secrets and for `PRIVATE KEY`, and say so. No names of people, and no public address of the test server. Say at the end that the second server may remove `mvtestask`.
