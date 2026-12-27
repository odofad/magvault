# Test plan: reader keys on the test server (D36, step 5), and the last test's fixes

A program on another machine copies from the archive with a key of its own: rsync over SSH,
read-only, from the folders the admin ticked. The test client is that other machine here. The
fixes of the destructive test (`0954f29` to `626ee2c`) have not run on hardware yet, so they
are checked first.

- **Server:** The test server (`ssh <test-server>`). **Client and "other machine":** The test client. Read `the test server's brief` on the test client first; where it and this plan differ, this plan wins.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `6c0e1ff`). **Before:** `6c5fe20`.
- **Report:** `docs/tests/phase8a-readerkeys-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-readerkeys-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## The test's own sshd

The test server's sshd is **not** changed: the block of `docs/sop/reader-keys.md` still waits for the
owner. Before the test the second server starts a second sshd for it: the unit `mvtest-sshd`, on
`127.0.0.1:7022` of the test server only, for the account `magvaultreader` only, with that block in a
config of its own (`/run/mvtest-sshd/`). Nothing listens on the network and no firewall rule
is needed.

The test client reaches it through the SSH it has:

```sh
ssh -f -N -o ExitOnForwardFailure=yes -L 127.0.0.1:7022:127.0.0.1:7022 <test-server>
K="ssh -p 7022 -i <scratch>/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=<scratch>/known -o StrictHostKeyChecking=accept-new"
$K magvaultreader@127.0.0.1 folders
rsync -a -e "$K" magvaultreader@127.0.0.1:mags/<folder>/ <scratch>/out/<folder>/
```

If the unit is not running at R00, or port 7022 of the test client is taken, stop and say so.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", with no wrong password on purpose. It is `magvault`'s, in the tmux server `pw` on the test client (`tmux -L pw`), as in the last test. List buffers only with `-F '#{buffer_name} #{buffer_size}'`. If there is none, stop and ask.

## Allowed, and not

**Allowed on the test server:** Magvault's own actions; restarting serve; what the steps name below `/srv/magvault`, on test mags only (Mag18 to Mag22, and new ones).

**Typed by hand as the test server with `sudo`, and no other `zfs` command that writes:** `zfs set quota=<bytes>` and `quota=none` on `wildraid/magvault/mags` and `wildraid/magvault/bins` (R02). `zfs list` and `zfs get` are fine.

**Not touched:**
- The test server's own sshd: `/etc/ssh/`, `ssh.service`, `~magvaultclient/.ssh/authorized_keys`. The files in `/run/mvtest-sshd/` are the second server's: read, not changed.
- The rest of the host OS: packages, network, WireGuard, firewall, `/etc/sudoers.d/`, other services and accounts. Nothing is installed.
- The pool `wildraid`, its drives (no `zpool` command at all) and its datasets outside `wildraid/magvault`.
- The snapshots `golden`, `before-destructive` and `db@pre-…`; `/home/magvault/backup-*`; the alpha server, test machine A and the production hosts.

**Accounts:** Magvault makes `magvaultreader` in R03. No account or group is made or removed by hand.

**Keys:** test keys are made in a scratch folder of the test client (0700) and deleted at the end. No private key goes into a report, a capture or a chat.

## Stop at once if

- a reader key gets a shell, writes, changes or deletes anything on the test server, or reads the database, the config, the logs, an upload, or a folder it was not given;
- a client upload or serve stops working because of the reader keys;
- anything under "Not touched" changed.

Record the state and report. Do not repair by hand. Any other FAIL is recorded and the run goes on.

## Steps

### R00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record: the build, `magvault mags`, `exports`, `zmags`, `keys`, `readers`, `snapshots`, `status --check`; `getent passwd | grep -i magvault` and the same for groups; `getfacl -p` of `event_folder` and the folders in it, and of `event_folder/inbox`; every file below `mags/`, `proxies/`, `bins/` with inode, size, mtime, owner and mode.
3. sha256 of `/etc/ssh/sshd_config`, `sshd_config.d/*`, `/etc/sudoers.d/*` and `~magvaultclient/.ssh/authorized_keys`.
4. `systemctl is-active mvtest-sshd ssh`; `ss -ltn` shows 7022 on 127.0.0.1 only. `rsync --version`, and `ls -l /usr/bin/rrsync`.

### R01 Build and install
Build; install `magvault` and `magvault-helper` on the test server, `magvault` on the test client, the same build, owned by root and 0755 (sshd runs `/usr/local/bin/magvault` only then). Restart serve. Record the sha256s. No new WARN or ERROR. The client on the test client still syncs one small card (**N3**).

### R02 The destructive test's fixes
1. **Health:** two minutes after R01 the health file is `ok`: the forgotten zmag-03 is no problem any more. If another problem is there, say which.
2. **A mag that is gone:** rename the folder of a test mag to `mags/.mvtest-<folder>`. The Library and `magvault mags` say `missing`; reconcile and the health file say so too. Rename it back; `magvault reconcile <mag> --verify-hashes` is clean, and within two minutes the health file is `ok` with no restart of serve.
3. **A damaged file:** change one byte in a media file of a test mag. `reconcile --verify-hashes` names it. Bring that one file back as `docs/sop/snapshots.md` says, word for word. Clean, and the health file `ok` with no restart. If no nightly snapshot has the mag, `sudo systemctl start magvault-snapshots.service` before the damage.
4. **A proxy that is gone:** delete one 320p proxy of a test mag. `magvault reconcile <mag>` logs it, and the encoder makes it again by itself.
5. **Full bins:** `quota` on `wildraid/magvault/bins`: `used` + 50 MB. Export a mag that is about as large as in X09.3 of the last test. It is `failed` with a reason wherever it is shown, never `done`. `quota=none`; add the mag again: done, and shown in the bins.
6. **Full server:** `quota` on `wildraid/magvault/mags`: `used` + 50 MB. Sync a card larger than that. The client says that the server is full, and keeps the mag. `quota=none`; sync: committed.
7. **Snapshots:** the popup (`f`) and `magvault snapshots`: "about", what can be freed apart from what others' hold, a dataset and its numbers on a row each. `s` says that none was taken now. Record what "older than 1 day" and "older than 3 days" say. Free with `all`: the Dashboard's row is not amber afterwards. `sudo chmod 666 /etc/magvault/snapshots.conf` and start the service: it fails, and the row is amber and says so. Back to 0644, start it again: fine.
8. **Words:** evicting a test mag that has a zmag copy says `hot & cold`; bring it back online. In Settings, `a`, `a`, `root` is refused before the question about names. F1 on the Dashboard is clear of its border.

### R03 The account
1. Before the account: `magvault keys add early "<public key>" --folders mags` is added. `magvault keys`, the Key module and Settings → `a` say that reader keys cannot log in yet, and what to do. Its login fails. Revoke it.
2. Settings, `a`, `m`: the text about the names of people; `n`; the password. Record what the popup says. (Esc at the password first: nothing was made.)
3. `magvaultreader` is there: a system account, `/bin/sh`, home `/`, no password (`sudo passwd -S`), in `magvault-readers` and in no other `magvault-…` group. `event_folder/inbox/.reader-keys` is `2770`, the account's, with serve's group. `getfacl` of `event_folder/events`: read for the group `magvaultreader`, and the group and mode of the folder are as in R00.
4. `m` again: nothing is made twice.

### R04 Keys
Make three key pairs on the test client: `cuda`, `lib`, `stranger`.
1. Key module, `m`: `cuda`, with `catalogue`, `mags` and `proxies`, its public key pasted (Tab, arrows, Space). At 120x36 and 150x42: the form, the list with "programs on other machines", the selected key.
2. On the command line: `lib` with `--folders catalogue-people,exports,events --kbps 20000`.
3. Refused, each with a clear reason: a label that is taken by a client key; the public key of `cuda` again; `--folders db`; no folder at all; `--kbps fast`; `--kbps` without `--folders`; `keys set` on a client key.
4. `m` with an empty public key: a pair is made. Esc: it is discarded and revoked. Once more, written to a file with `w`, and `magvault keys generate gen --folders mags --out <file>`. Both work from the test client (`folders`). Delete the files and revoke both.
5. `sudo -u magvault magvault --config /home/magvault/config authorized-keys magvaultreader`: a line per reader key, with `restrict`, and no client key. The same for `magvaultclient`: no reader key.

### R05 Copying, as a program would
1. `folders` with each key: what it was given.
2. `cuda`: `catalogue/`. Open it on the test client (`sqlite3 'file:…?immutable=1'`), pick a video mag, a photo mag if there is one, and one made before Phase 8a. Copy each with `rsync -a`. Every file's SHA-256 is the one in the catalogue's `files.sha256`. Copy a proxy the catalogue names.
3. Copy the same mag again: nothing is sent. `--files-from`, a single file, a listing (`rsync … mags/`) and a name with a space or another odd character (take one that is there) work.
4. `lib`: `exports/<name>/` and `events/`. A new event (make one: an export) can be read as well.
5. `lib` on `catalogue-people/` fails: the account has no yes for the names. `magvault keys` and the Key module say so. Settings, `a`, `p` on `magvaultreader`: now it works. `cuda` still cannot.
6. The server log has each copy under `reader`, with the key's label. Those of the catalogue and the events only with debug on.

### R06 What must be refused
With `cuda`. Record what the program sees, the exit status and the log line. Compare the file list of R00.2 before and after: nothing changed.
1. No command; `id`; `sh -c id`; `bash -i`; `-tt`; `sftp`; `scp` both ways; `magvault keys`; `folders; id`; a command with a line break in it.
2. An upload with rsync, into `mags/` and into `inbox/`, plain and with `--delete`. A copy with `--remove-source-files`; with `-M--log-file=/tmp/x` (`-M` sends the option to the server); with `--copy-unsafe-links`; with `--rsync-path='sudo rsync'`.
3. `events/`, `exports/`, `catalogue-people/`; `/etc/passwd`; `mags/../db/`; `mags/../../config/`; `proxies/../../db/`; `{mags,/etc}/`; two folders in one command.
4. `mags/.incoming/`; the `.magvault/` of a mag that was pulled back; all of `mags/` with `-a` (parts are closed: an error at the end is right, but nothing of `.incoming` may arrive).
5. Forwarding: `-L`, `-R` and `-D` through this key, each really used. The agent (`-A`).
6. `stranger`: no login. The keys of the system's own sshd: `ssh -p 22 magvaultreader@<test-server>` with `cuda`, no login.
7. **The kernel, without the gate:** `sudo -u magvaultreader sh -c '…'` on the test server: `ls` of `db`, `logs`, the config folder, `mags/.incoming`, `inbox/admin`, `answers`; writing, deleting, `chmod` and `setfacl` in `mags/`, `proxies/`, `bins/`, `events/` and `readers/`. All denied.

### R07 Load, and what goes wrong
1. `magvault keys set cuda --kbps 5000`. A copy of about 200 MB takes about the time it should (record it). The folders stayed as they were. The program's own `--bwlimit=1000` is kept, its `--bwlimit=0` is not.
2. While it runs: a second copy with `cuda` is refused with "one transfer at a time"; `folders` answers; a copy with `lib` runs; a client upload is committed.
3. Break a copy off: `kill -9` of rsync and ssh on the test client. Record how long the key stays busy (at most a few seconds is fine; say so if longer). Copy again: rsync goes on, and the SHA-256s are right.
4. Restart serve during a copy: the copy goes on. Its log line comes later.
5. Clear or rename nothing of the archive for this one: copy a mag while its export runs, and while it is reconciled with `--verify-hashes`. All end well.
6. Change the folders of `cuda` during a copy (`e` in the Key module, `mags` off): that copy ends as it began, and the next login has the new folders. Put them back.

### R08 Taking it away
1. Revoke `cuda` during a copy (`x`): the copy goes on to its end, the next login fails.
2. `magvault readers remove magvaultreader`: the question names the reader keys. After it `lib` cannot log in, the account's shell is `/usr/sbin/nologin`, and it is in no `magvault-…` group. The Key module says so.
3. Give it back (`m`): `lib` works again, with nothing done to the key.

### R09 Screens and end state
1. The Key module (list with both kinds, the form new and changed, revoke, the notes and problems), Settings → `a` (`m`, the two questions, the result) and F1 of both, at 120x36 and 150x42. Nothing is cut, no key is missing.
2. `docs/sop/reader-keys.md` read against what happened: every place where it is wrong or not enough.
3. Revoke every test key. `magvault readers remove magvaultreader`: the account stays, shut. The quotas are `none`; `snapshots.conf` is 0644; no `.mvtest-…` folder is left; every mag is online.
4. As in R00.2 and R00.3: every mag of R00 is there, `reconcile --all --verify-hashes` is clean, the health file is `ok`, sshd's files and `sudoers.d` are the same.
5. Close the tunnel. Delete the scratch folder with the keys.
6. The report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password, for secrets and for `PRIVATE KEY`, and say so. No names of people. Say at the end that the second server may stop `mvtest-sshd`.
