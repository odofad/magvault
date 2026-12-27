# Test plan: programs ask for cold mags on the test server (D36, step 6), and the last test's fixes

A program may ask for a mag that is only on a zmag. serve checks the request, Magvault says
which zmag to dock, and the mag comes back by itself. A program on the server asks with a
file in its own folder; a program on another machine asks with its reader key. The fixes of
the reader-keys test (`aa01d1f` to `da0f648`) have not run on hardware yet, so they are
checked first. This is the last step of D36.

- **Server:** The test server (`ssh <test-server>`). **Client and "other machine":** The test client. Read `the test server's brief` on the test client first; where it and this plan differ, this plan wins. That holds for `magvault zmags import` of the loop zmag too.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `5091a16`, and the commit "serve answers a request it cannot remove once, not on every pass"). **Before:** `2638d60`.
- **Report:** `docs/tests/phase8a-pulls-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-pulls-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## What the second server makes ready

- The test's own sshd, as in `docs/tests/plans/phase8a-readerkeys-serval-20261224.md`, "The test's own sshd": the unit `mvtest-sshd`, on `127.0.0.1:7022` of the test server only, for `magvaultreader` only. The tunnel and the `ssh` options are the ones in that plan.
- Three accounts: `mvtestask` (asks), `mvtestread` (reads, and may not ask) and `mvtestother` (nothing). System accounts, no home, `/usr/sbin/nologin`, in no group but their own.
- The password buffer on the test client.

If one of these is missing at P00, stop and say so.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", with no wrong password on purpose. It is `magvault`'s, in the tmux server `pw` on the test client (`tmux -L pw`), as in the last test. List buffers only with `-F '#{buffer_name} #{buffer_size}'`. If there is none, stop and ask.

## Allowed, and not

**Allowed on the test server:**
- Magvault's own actions; restarting serve; `kill -9` of serve's main process where P05 says so.
- What the steps name below `/srv/magvault`, on the test mags only (Mag18 to Mag25, and new ones).
- zmag-02 through Magvault: copy, eject, import.
- One loop zmag: at most three sparse files of 3 GB in `/home/<user>/mvloops/` (first check that `/home` has 12 GB free), `losetup` on each, and `/etc/magvault/allow-loop-devices`. All three go in P09.
- `debug: yes` in the test server's `/home/magvault/config/magvault.conf`, set back in P09.

**Typed by hand as the test server with `sudo`, and nothing else that writes to ZFS or the database:**
- `zfs set quota=<bytes>` and `quota=none` on `wildraid/magvault/mags` (P04.4) and `wildraid/magvault/bins` (P02.1). `zfs list` and `zfs get` are fine.
- Once, in P06.2, as `magvault`: `sqlite3 <database> "UPDATE cold_pull_requests SET created_at = '2026-12-01T00:00:00Z' WHERE id = '<id>'"`, for the one test request named there. Seven days cannot be waited for.

**Not touched:**
- The test server's own sshd: `/etc/ssh/`, `ssh.service`, `~magvaultclient/.ssh/authorized_keys`. The files in `/run/mvtest-sshd/` are the second server's: read, not changed.
- The rest of the host OS: packages, network, WireGuard, firewall, `/etc/sudoers.d/`, `/etc/multipath.conf`, other services and accounts. Nothing is installed.
- The pool `wildraid`, its drives and its datasets outside `wildraid/magvault`. No `zpool` command at all.
- Every real drive but zmag-02's, and those only through Magvault. The new zmag is made from the loop devices only: check each name twice.
- The snapshots `golden`, `before-destructive` and `db@pre-…`; `/home/magvault/backup-*`; the alpha server, test machine A and the production hosts.

**Keys:** test keys are made in a scratch folder of the test client (0700, not in `/tmp`, which is small) and deleted at the end. No private key goes into a report, a capture or a chat.

## Stop at once if

- a program without the right gets a mag pulled back, or any program changes something other than its own folder in the inbox;
- a program reads the database, the config, the logs, an upload, or another sender's requests or answers;
- a request of a program makes serve do anything but a cold pull;
- a mag is lost, or comes back with a file that differs;
- serve stops, or stops taking client uploads;
- anything under "Not touched" changed.

Record the state and report. Do not repair by hand. Any other FAIL is recorded and the run goes on.

## Steps

### P00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record: the build, `magvault mags`, `exports`, `zmags`, `zmags bin`, `keys`, `readers`, `snapshots`, `status --check`; `getfacl -p` of `event_folder`, `inbox`, `answers` and what is in them; `id` of the three accounts; every file below `mags/`, `proxies/`, `bins/` with inode, size, mtime, owner and mode.
3. sha256 of `/etc/ssh/sshd_config`, `sshd_config.d/*`, `/etc/sudoers.d/*`, `/etc/multipath.conf` and `~magvaultclient/.ssh/authorized_keys`.
4. `systemctl is-active mvtest-sshd ssh`; 7022 on 127.0.0.1 only.

### P01 Build and install
Build; install `magvault` and `magvault-helper` on the test server, `magvault` on the test client, the same build, owned by root and 0755. Restart serve. Record the sha256s. No new WARN or ERROR; the health file is `ok` after two minutes. The client on the test client syncs one small card (**N1**); before it is ingested, give one of its clips or side files a name with a space and an odd character (`Clip 01 (a) é.MP4`), on a copy of the card. Its commit is clean.

### P02 The reader-keys test's fixes
1. **A failed export says why:** `quota` on `wildraid/magvault/bins`: `used` + 50 MB. Export a larger mag to `P02-Full`. The Library's details, the card, `magvault bins show` and `magvault exports show` all give the reason, and the card says it failed, not "being built". `quota=none`; add the mag again: done.
2. **A missing mag:** rename the folder of a test mag to `mags/.mvtest-<folder>`. The Library's count has it as `missing`, not warm, and its row shows the whole camera. Rename it back.
3. **A failed snapshot run:** `sudo chmod 666 /etc/magvault/snapshots.conf`, start `magvault-snapshots.service`: it fails. The **first** row of Snapshots on the Dashboard says so in amber, and the first lines of `magvault snapshots` are the WARNINGs. "The next one tonight" is not said. Back to 0644, start it again: plain.
4. **Shut out:** with no read access for `magvaultreader`, add a key (`magvault keys add early … --folders mags`). `authorized-keys magvaultreader` prints no key, and says why on stderr. The login fails. Revoke it.
5. Settings, `a`, `m`, `n`, the password. `m` again says that it is set up already. The line on `share.txt` speaks of the reader keys' programs. Then the key module's words for a reader key: the pair's screen says "label (program)" and offers `<label>.key`; `e` is on the key line; `keys set` on a client key says that it is a client key.
6. With a key **cuda** (`catalogue,mags,proxies,catalogue-people`): `folders` has `closed: catalogue-people`, and copying it says what the admin does about it. Give the names (`p`): it works. Take them away again.
7. Refusals say why and are logged, under `reader` with the command: `mags/nosuch/`, `mags/.incoming/`, the `.magvault/` of a mag that has one, no command at all, `--remove-source-files`, a second copy at the same time.
8. A mag with a closed `.magvault/`: without `--exclude` the copy ends with 23 and a hint; with the SOP's command it ends with 0. Every SHA-256 is right.
9. **N1** with its odd name is copied, and a single file of it by name. The SHA-256s are the catalogue's.
10. **Debug:** `debug: yes` in magvault.conf, restart serve. A copy of `catalogue/` and one of `events/` (a key with `events`) are in the log now. Leave debug on to the end.
11. **A stalled copy:** a key **slow** (`mags`). Start a copy of a large mag (200 MB or more), and stop the rsync on the test client in the middle (`kill -STOP`, of rsync, not of ssh). Go on with the next steps. After a little over 30 minutes the copy is ended on the test server: no `rsync` of `magvaultreader` is left, the key is free, and the log says so. Then `kill -9` the stopped one. Record the times.
12. Revoke a key that copied something: its folder in `inbox/.reader-keys/` is gone within a few seconds.

### P03 Cold mags
1. The loop files, `losetup`, the switch (`sudo install -o root -m 0644 /dev/null /etc/magvault/allow-loop-devices`). `magvault zmags drives` offers those loops and no drive of the OS or of wildraid. In the Zmag manager, `n`: a new backup zmag from two of them (it is called zmag-04 or later: **L** below).
2. Copy four test mags to zmag-02 and to **L**: **W1** (about 700 MB: Mag20), **W2**, **W3** and **W4** (small ones). Complete and verified.
3. `e` on W1: the message says `hot & cold`. The same for W2, W3 and W4. Clear W1, W2 and W3 from the bin (typed `yes`, the password). W4 stays hot & cold.
4. The catalogue: W1 to W3 are `cold`, W4 is `hot_and_cold`.

### P04 A program on the server asks
As `mvtestask`: `sudo -u mvtestask sh -c '…'`, with the commands of `docs/sop/read-access.md`, "Let it ask for cold mags", word for word. Record every place where the SOP is wrong or not enough.
1. **Before it may:** `magvault readers pulls mvtestask yes` is refused, as it has no read access. Give read access to `mvtestask` and `mvtestread` (Settings, `a`, `a`). Neither can write into `inbox/`; there is no folder for them.
2. Settings, `a`, on `mvtestask`: `c`, the password. The popup says what it may do now, at 120x36 and 150x42. `inbox/mvtestask` is `2770`, the account's, with serve's group; `answers/mvtestask` is `2750`, serve's, with the account's group. `magvault readers` says "may ask for cold mags". `c` on `magvaultreader` says that each key has its own right. `share.txt` names `inbox` and `answers`.
3. Eject **zmag-02 and L** in Magvault. The program asks for **W1** with a reason. The answer comes within a few seconds and names the zmag to dock. Record: the answer, the log line, the Dashboard, the Zmag manager's strip, `u` (who, what to dock, since when, the reason), `magvault zmags pulls`, at both sizes. Ask again: "asked for already", and one request.
4. **Refused, each with its reason:** a mag that is online; a mag that is not there; `mag:` with a path in it; a reason of 300 letters; no `mag:`. Then `quota` on `wildraid/magvault/mags` to `used` + 50 MB, and ask for **W2** after W1: no room. `quota=none`: accepted.
5. **W4** (hot & cold): online again within a few seconds, nothing copied. The event file `mag-pulled` names it, with an empty `zmag:`.
6. Import the zmags (`i`). W1 and W2 come back by themselves. While W1 is copied the catalogue says `pulling`, then `online`, and the Dashboard says "coming back from …". Each mag's folder is `750`, serve's; `reconcile --verify-hashes` is clean; `mvtestask` reads every file with no step in between. An event `mag-pulled` for each, with `asked_by: program mvtestask` and the zmag.
7. **An export and a program for one mag:** W1 cold and cleared again, both zmags ejected. An export of W1, and the program asks for it. `u` lists both. Import: it is copied back once, the export is done, and one event names both askers.

### P05 A program on another machine asks
1. A key **far** with `--folders catalogue,mags` and no right: `ssh … pull <W3>` is refused with exit status 3, and says who allows it. Key module, `e` on it: tick "may ask for cold mags" (both sizes). `magvault keys` and `folders` say so.
2. With the zmags ejected: `pull <W3> species run 7`: `ok …`, exit 0, the zmag named. Again: "asked for already". `u` shows `reader key far` and the reason.
3. Refused, with the exit status and the log line of each: `pull`; `pull nosuch`; `pull ../db`; `pull <an online mag>`; `pull <W3>; id`; `pull $(id)` (quoted, so that it reaches the server); a line break in the reason. Nothing runs, and nothing but the reason is kept of it.
4. serve stopped (`systemctl stop`): `pull` waits 30 seconds and ends with status 1. Start serve: the request is answered within a few seconds (the log), and nothing is asked for twice.
5. **serve killed in the middle of a pull:** import the zmags, and `kill -9` of serve's main process while W3 (or W1, asked for again, if W3 is too small) is copied. It is taken up again by itself; the mag is whole, one event, no `.pull-…` left in `.incoming`.
6. The program copies the mag that came back, with the same key. The SHA-256s are the catalogue's.

### P06 Cancel, expire, take away
1. W1 cold and cleared again, zmags ejected. Asked for by `mvtestask` and `far`, and by an export. In `u`, `x` on one: the question names the mag and the asker; `n` keeps it; `y` cancels it, and the others stay. Cancel the export's: its mag is `failed` on the export, with a reason and what to do. `magvault zmags cancel <W1>` cancels the rest. Ask once more: accepted.
2. **Seven days:** `created_at` of that one request set back, as above. It is cancelled within a minute, with a WARN; `u` no longer shows it; the program may ask again.
3. A request waits. `c` on `mvtestask` takes the right away: both of its folders are gone, and what it asked for still waits. Give it back (`magvault readers pulls mvtestask yes`). Then, with a request waiting, `x` on it (all read access): the folders are gone too; `readers add` alone does not bring the right back.
4. Take the right of `far` away (`magvault keys set far --pulls no`): refused at the next login. The folders it may read stayed.
5. Import the zmags: what still waits comes back.

### P07 What must not work
Give `mvtestask` the right again. Record what each one sees, and the log. Compare the file list of P00.2 before and after.
1. `mvtestread` and `mvtestother`: list, read or write `inbox/`, `inbox/admin`, `inbox/producer`, `inbox/mvtestask`, `answers/mvtestask`, `answers/admin`, `inbox/.reader-keys`; make a folder `inbox/mvtestother`. All denied. The same with `mvtestask` for everyone else's.
2. `mvtestask` sends requests that are not `mag-pull`: `mag-purge`, `mag-evict`, `key-add`, `settings-save`, `export-create`, `pull-cancel`, each well made. All refused, nothing done.
3. A request written by somebody else and moved into its folder is not possible; a **hard link** and a **symlink** named `<uuid>.req` (to `/etc/hostname`, and to one of its own files); a **named pipe** `<uuid>.req`; a file of 50 MB; an empty one; one with bytes that are no text; a `request_id` that is not the file's name. serve answers or passes over each, logs it, and does not stop or wait on it.
4. A **folder** `<uuid>.req` with a file in it: answered once, one WARN that it cannot be removed, and no more lines in the next minute. The same after `chmod 0750` of its own inbox folder with a request in it. Put both right.
5. **200 requests at once** for a mag that is not there. While they are answered, a client upload is committed and the TUI answers. Record how long all take.
6. A client key with the label `mvtestask` is refused, by the CLI and in the Key module. `magvault readers pulls admin yes` and `… producer yes` are refused.
7. `magvaultreader` without the gate (`sudo -u magvaultreader sh -c '…'`): a request in `inbox/.reader-keys/far/` is what the gate could write as well, so it is only accepted for a key with the right. One in a folder `inbox/.reader-keys/nokey/` is refused. Remove what was made.

### P08 Screens and documents
1. At 120x36 and 150x42: the Dashboard with four and more requests; the Zmag manager's strip, `u` (list, question, empty) and its key line; Settings → `a`; the Key module's form and list; F1 of each. Nothing is cut that matters, and no key is missing.
2. `docs/sop/read-access.md`, `docs/sop/reader-keys.md` and `docs/app-access.md` §10b against what happened.

### P09 End state
1. Every mag back online. Eject and forget **L** (`magvault zmags eject`, `forget`), `losetup -d` its loops after checking each one's file, delete `/home/<user>/mvloops/` and `/etc/magvault/allow-loop-devices`. The health file is `ok`: a forgotten zmag is no problem. zmag-02 is ONLINE.
2. Revoke every test key. `magvault readers remove` for `mvtestask`, `mvtestread` and `magvaultreader`. `inbox/` and `answers/` have nothing of theirs left; `inbox/.reader-keys/` is empty.
3. `debug` as it was, serve restarted. The quotas are `none`; `snapshots.conf` is 0644; no `.mvtest-…` folder and no `.pull-…` is left.
4. As in P00.2 and P00.3: every mag of P00 is there, `reconcile --all --verify-hashes` is clean, the files of P00.3 are the same.
5. Close the tunnel. Delete the scratch folder with the keys.
6. The report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password, for secrets and for `PRIVATE KEY`, and say so. No names of people. Say at the end that the second server may stop `mvtest-sshd` and remove the three accounts.
