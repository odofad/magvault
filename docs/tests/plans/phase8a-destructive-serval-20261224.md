# Test plan: a destructive test on the test server (D36, step 4: snapshots)

Magvault takes a snapshot of the mags and the proxies every night, and an admin can free the
space they hold. This is the first time that runs on real ZFS. With the archive on the test server
expendable, the test also does what earlier ones had to skip: mags deleted, damaged, cleared
for real and pulled back, serve killed in the middle of its work, and a full disk.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first; where it and this plan differ about wildraid, this plan wins.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `4780139`). **Before:** `2be32cc`.
- **Report:** `docs/tests/phase8a-destructive-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-destructive-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11, but for what the next section allows. No commits to `main` while the test is open.

## What may be destroyed, and what may not

The owner, 23 December 2026: a complete destructive test on the test server is allowed; the host OS is not touched.

**Allowed on the test server:** anything below `/srv/magvault`, the datasets `wildraid/magvault` and below, zmag-02's contents through Magvault, killing serve.

**Not touched:**
- The host OS: the OS disk, its partitions and packages, the kernel, boot, network, WireGuard, the clock, `/etc/sudoers.d/`, other services and accounts. Nothing is installed.
- sshd's configuration and `~magvaultclient/.ssh/authorized_keys`.
- The pool `wildraid` itself and its drives (no `zpool` command at all), and any dataset of it outside `wildraid/magvault`, but for the quota of X08.
- `/home/magvault/backup-*`, the alpha server, test machine A and the production hosts.

**Exceptions in `/etc` and `/home`,** each undone or named in X11:
- the accounts `mvtestreader` and `mvtestlib`;
- `/etc/magvault/allow-loop-devices` (Magvault's own test switch);
- what Magvault itself writes: `/etc/magvault/snapshots.conf` and the units `magvault-snapshots.service` and `.timer`;
- a timer drop-in under `/run/systemd/system/` (X03.5);
- loop files in `/home/<user>/mvloops/` (at most 9 GB; check that `/home` has 12 GB free first, else SKIP X05 and X06).

**`zfs` commands typed by hand:** only `zfs list` and `zfs get` (read), and these, as the test server with `sudo`, word for word but for the numbers:
- `zfs snapshot -r wildraid/magvault@before-destructive` (X00);
- `zfs hold` and `zfs release` with the tag `mvtest` on one `magvault-auto-…` snapshot (X03.4, X07.4);
- `zfs snapshot wildraid/magvault/db@magvault-auto-20261201-024000`, and `zfs destroy` of exactly that one (X07);
- `zfs set quota=<bytes>` and `quota=none` on `wildraid`, `wildraid/magvault/mags` and `wildraid/magvault/bins` (X08, X09).

No `zfs rollback`, `zfs receive`, `zfs destroy -r` or any other destroy by hand. Before each command that writes, check the name in it twice.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", but with no wrong password on purpose. It is `magvault`'s, in `MV_SUDO_PW`. If it is not set, stop and ask. Before X00, as the test server: `sudo -l -U magvault` lists only the helper, and without NOPASSWD. If not, stop and ask.

## Stop at once if

- anything outside "Allowed" changed, or `wildraid` is not ONLINE;
- a snapshot goes that is not a `magvault-auto-…` one of `mags` or `proxies`;
- a mag is lost for good that the step did not mean to lose (no copy in the archive, on a zmag or in a snapshot).

Record the state and report. Do not repair by hand. Any other FAIL is recorded and the run goes on.

## Steps

### X00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. `sudo zfs snapshot -r wildraid/magvault@before-destructive`.
3. Record: the build, `magvault mags`, `projects --all`, `exports`, `zmags`, `zmags mags`, `reconcile --all`; `zfs list -o space -r wildraid/magvault`; `zfs list -t snapshot -o name,creation,used,userrefs -r wildraid/magvault`; `losetup -a`; `systemctl list-timers --all`; every file below `mags/`, `proxies/` and `bins/` with inode, size, mtime, owner and mode; dmesg's SATA lines.

### X01 Build, install, the last test's fixes
1. Build; install `magvault` and `magvault-helper` on the test server, `magvault` on the test client, the same build. Restart serve. Record the sha256s. The log says once that `/srv/magvault/logs` is closed; it is `2750 magvault:magvault-producer`. As `magvault-producer`, the Logs screen and `magvault logs` still work. `llmtest` cannot list it.
2. Make the accounts: `sudo useradd --system --no-create-home --shell /usr/sbin/nologin mvtestreader`, and `mvtestlib`.
3. Refusals before the password: `magvault readers add root`, `magvault`, `magvaultclient`, `magvault-producer`, `nosuch`; `magvault readers remove mvtestreader --yes`. No prompt is shown. The same for `root` in the popup.
4. Settings, `a`: give `mvtestreader` read access without names, and `mvtestlib` with them. The result is whole in the popup; its two key rows are clear of the border and end with `Esc close`. The file named follows the selection (`readers/share.txt`, `library/share.txt`).
5. `p` on `mvtestlib`: "Take the names of people from mvtestlib needs your sudo password". Run it. `p` again: "Let mvtestlib read the names of people". Run it.
6. With the popup open and at rest in a second admin TUI: it shows each change of step 5 within 10 s, without a key.
7. The test client, Settings at 120x36 and 150x42: a long value of the selected line is whole.

### X02 Setting the snapshots up
1. The Dashboard has the Snapshots row in amber: not taken yet, `f` opens it. `magvault snapshots` says the same. As the producer: no row, and `f` is refused.
2. `f`: both datasets, what snapshots hold, the hand-made ones counted as "of others". `s`, Esc at the password: nothing was made (`/etc/magvault/snapshots.conf` and the units are not there).
3. `s` with the password. Record the lines and the log (`snapshots`). `snapshots.conf` is root's, 0644, and names `wildraid/magvault/mags` and `wildraid/magvault/proxies`. The timer is enabled and active, next at 02:40. One `magvault-auto-…` snapshot of each is there with the same time in its name, and none of `db` or any other dataset.
4. The amber is gone within 10 s. `s` again: "last night's snapshots are there; none taken now", and none is.

### X03 The nightly run
1. `sudo systemctl start magvault-snapshots.service`: succeeded; `journalctl -u magvault-snapshots` says what it took.
2. Run it until each dataset has had 10. After each run at most 7 `magvault-auto-…` ones are left, the newest. `before-destructive`, `golden` and every other snapshot of X00 is still there.
3. serve and an upload that runs meanwhile are not disturbed.
4. Put `sudo zfs hold mvtest` on the oldest daily one of `mags`. Two more runs: it stays, and 7 or 8 are left. Leave the hold for X07.
5. **The timer itself:** a drop-in `/run/systemd/system/magvault-snapshots.timer.d/test.conf` with `[Timer]`, `OnCalendar=`, and `OnCalendar=` three minutes from now; `daemon-reload`, restart the timer. It fires by itself. Remove the drop-in, `daemon-reload`, restart the timer: next is 02:40 again.

### X04 A mistake is undone
Ingest one card on the test client and sync it (`--force`): call it **N1**. Wait for its proxies. Run the snapshot service once.
1. **A mag deleted:** `sudo rm -rf` of N1's folder in `mags/`. Record what the Library, `magvault reconcile N1`, the health file and an export of N1 say: a clear reason, no crash, and no other mag affected.
2. Bring it back as `docs/sop/snapshots.md` says. After a restart of serve: `reconcile N1 --verify-hashes` is clean, the folder is `750 magvault:magvault`, `mvtestreader` reads every file of it, the export works. Record every place where the SOP was wrong or not enough.
3. **A file damaged:** in another mag, change one byte in the middle of a media file (`dd conv=notrunc`). `reconcile <mag> --verify-hashes` names that file. Copy it back from a snapshot: clean.
4. **A proxy deleted:** remove one 320p proxy. Record what Magvault says and does, then bring it back from the snapshot.
5. **What a snapshot shows to others:** under `mags/.zfs/snapshot/<newest>/`, `mvtestreader` reads a mag's files, but not `.incoming` or a mag's `.magvault/`; `magvaultclient` and `llmtest` read nothing.

### X05 Clear a mag, and get its space back
1. Loop files: three sparse files of 3 GB in `/home/<user>/mvloops/`, `losetup` on each; `sudo install -o root -m 0644 /dev/null /etc/magvault/allow-loop-devices`. `magvault zmags drives` offers those three and no drive of the OS or of wildraid.
2. In the Zmag manager, `n`: a new backup zmag from two of them (check the loop names twice). It is ONLINE, listed as backup.
3. Ingest one more card (**N2**, the largest that fits). Copy N1 and N2 to zmag-02 and to the new zmag: complete, verified. Run the snapshot service.
4. Record `zfs list -o space wildraid/magvault/mags`. Evict N1 and N2 (`e`): cold. The recycle bin, `b`: clearing them says that the snapshots keep the files up to 7 nights more, how much they hold, and where to free it. Read that text at 120x36.
5. Clear them (typed yes, password). The folders are gone. `USEDSNAP` rose by about their size, and `AVAIL` did not.
6. `f` on the Dashboard: "older than 3 days" and "older than 1 day" say none; "all" says how much. Record the number. `n` at the question: nothing goes. Then `y` and the password.
7. After 30 s, `AVAIL` rose by that number (within 5 %, and note N1 and N2 are in no other snapshot). The held one stays, and the popup counts it as there. Every snapshot of others is still there. The row says the next is taken tonight.

### X06 Cold mags come back
1. An export of N1 (cold): it is pulled back from a zmag by itself, then exported. The folder is `750`, serve's; `reconcile N1 --verify-hashes` is clean; `mvtestreader` reads it with no step in between; the catalogue says where it is.
2. Eject zmag-02. An export of N2 pulls it from the other zmag. Import zmag-02 again.
3. **Replace a drive:** pool health of the loop zmag, replace one loop with the third. It resilvers to ONLINE; a mag on it still verifies.
4. **A damaged copy:** eject the loop zmag. In one of its loop files overwrite 1 MB where it holds data (`filefrag -v` shows the used parts; the middle of a sparse file is empty) (`dd conv=notrunc`). Import it (`magvault zmags import`; allowed for the loop zmag here, whatever the brief says), scrub it: ZFS repairs it from the mirror, and the pool health says so.

### X07 What must never go
Run as the test server: `sudo env SUDO_UID=$(id -u magvault) /usr/lib/magvault/magvault-helper snapshots-clear …`, which skips every check of the app.
1. Make `wildraid/magvault/db@magvault-auto-20261201-024000`. Clearing it: refused. Clearing `wildraid/magvault/mags@before-destructive`, `…@golden`, a daily name with `,golden` or `%` behind it, the dataset without a snapshot, and one good name together with one bad: each refused, and nothing went (list before and after).
2. `snapshots-setup /srv/magvault/db /srv/magvault/proxies`; `… /srv/magvault/event_folder …`; `… /etc …`: refused, and `snapshots.conf` is as it was.
3. Make `snapshots.conf` writable for all (`chmod 666`): the service fails and the helper refuses. Set it back to 0644: the service works.
4. The held snapshot named by itself: "is held and stays". Release it. Destroy by hand only the one snapshot of `db` made in 1.

### X08 The pool runs low
1. Record `zfs get quota wildraid`. Set a quota of 1.05 × `used`. Within 10 s the row is amber with the percentage left; `f` and `magvault snapshots` say the same.
2. Put the quota back to what it was. The amber goes.

### X09 A full disk
1. `quota` on `wildraid/magvault/mags`: `used` + 50 MB. Sync a card larger than that from the test client. The client says why it failed and keeps the mag; serve stays up; nothing half is in `mags/`; other mags are readable.
2. `quota=none`. Sync again: committed, clean.
3. The same with `wildraid/magvault/bins` and an export: `failed` with the reason, nothing half visible in the bins; after `quota=none`, `E` adds it again: done.

### X10 Attacks and sudden stops
1. **A program tries to destroy the archive:** as `mvtestreader`, then as `magvaultclient`: `rm -rf` of everything in `mags/`, `proxies/` and `bins/`, and of `event_folder/readers/`; `find … -delete`; `setfacl` and `chmod -R` on them. Compare the file list before and after: nothing gone, nothing changed, but for what is `magvaultclient`'s own in `.incoming/.clients/`.
2. **serve killed** (`kill -9` of its main process; systemd starts it again, or start it): once in each of: an upload being sealed or checked; a proxy encode; an export copy; a copy to a zmag; a cold pull (evict and clear N2 again for it). Each ends as if nothing happened: finished or started again by itself, `reconcile --verify-hashes` clean, no `.sealing-…`, `.exporting-…` or `.clearing-…` left, no lost mag.
3. Restart serve once more: no WARN or ERROR of an earlier step comes back.

### X11 Screens and end state
1. The popup Snapshots in every state at 120x36 and 150x42: not set up, set up, a question, the password, a result, a refusal, low pool. The Dashboard with the row, plain and amber; F1. Nothing is cut and no key is missing.
2. Bring every cold mag back online. Eject and forget the loop zmag (`magvault zmags eject`, `forget`), `losetup -d` its loops, delete `/home/<user>/mvloops/` and `/etc/magvault/allow-loop-devices`.
3. Take the read access from both accounts, then `sudo userdel` both.
4. The quotas are as at X00, no drop-in is left, no hold is left, sshd and `sudoers.d` are unchanged (sha256).
5. **Left on purpose:** the nightly timer stays on, so that "older than 1 day" and "older than 3 days" can be looked at later; the snapshot `before-destructive` stays, for the owner.
6. Recorded as in X00.3; every mag of X00 is there and `reconcile --all --verify-hashes` is clean. zmag-02 ONLINE. dmesg: nothing new from the disks.
7. The report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password, for secrets and for `PRIVATE KEY`, and say so. No names of people.
