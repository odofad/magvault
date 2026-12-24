# Hardware test: a destructive test on serval (D36, step 4: snapshots) at 6c5fe20

**Status: PASS with findings.** 2 FAILs, neither blocking: X05.7 (the space freed is 9.5 % below what the popup says) and X09.3 (an export cut off by a full bins dataset is marked `done`, not `failed`). 1 step SKIPPED: X06.4, the import of the loop zmag, which the brief forbids. No "stop at once" condition came up. No mag was lost, no snapshot other than `magvault-auto-…` ones of `mags` and `proxies` went, and nothing outside "Allowed" changed. 21 findings.

- **Plan:** `docs/tests/plans/phase8a-destructive-serval-20261224.md`
- **Commit under test:** `6c5fe20aed60b462e7566c621c77b37ed1af5cfe`, the head of `main` (it includes `4780139`, nightly snapshots). **Before:** `2be32cc`.
- **Server:** serval. **Client:** claude_vm. **Tester:** a Claude bot on claude_vm that ran and checked every step itself.
- **Run:** 2026-12-23, 17:38 to 19:00 UTC. Log lines counted only from 17:38.
- **Captures:** `docs/tests/assets/phase8a-destructive-serval-6c5fe20-20261223/` (`cap/` screens with `index.md`, `ev/` command output). The scratch folder on claude_vm is shown as `<scratch>`.

## Rules kept

- **The password.** It was given to the tester in a tmux paste buffer, not in `MV_SUDO_PW` (it replaces the plan's variable). It went only into Magvault's popup (by `paste-buffer`) or its hidden prompt `… needs your sudo password:` (by `paste-buffer` into the CLI pane). It was never put in a file, log, command line or capture, and was never shown (buffers were listed only with `-F '#{buffer_name} #{buffer_size}'`). No wrong password was typed. The magvault sudo failures in the journal today: 1 at the start (from A04.1 of the last test), 1 at the end, so 0 in this run.
- **Before X00:** `sudo -l -U magvault` lists only `(root) /usr/lib/magvault/magvault-helper`, without NOPASSWD.
- **No `zpool` command** of any kind. Pool state was read from `/proc/spl/kstat/zfs/<pool>/state`. The only `zfs` commands typed by hand were `list`, `get` and the ones the plan names: `zfs snapshot -r wildraid/magvault@before-destructive`; `zfs hold mvtest` / `zfs release mvtest` on `mags@magvault-auto-20261223-175338`; `zfs snapshot` and `zfs destroy` of `wildraid/magvault/db@magvault-auto-20261201-024000` only; `zfs set quota=<bytes>` and `quota=none` on `wildraid`, `wildraid/magvault/mags` and `wildraid/magvault/bins`. Each name was read twice before running. No rollback, no receive, no `destroy -r`.
- **`magvault zmags import`** only for zmag-02 (the brief), which is why X06.4 is SKIPPED.
- **The host OS was not touched.** At the end, sha256 of `sshd_config`, `sshd_config.d/*`, `~magvaultclient/.ssh/authorized_keys` and all 7 files of `/etc/sudoers.d/` match X00. The account list is the same as at X00. Quotas are `none` everywhere, as at X00.
- **Exceptions, all undone or named:** `mvtestreader` and `mvtestlib` (read access taken back, `userdel`, the two groups are empty); `/etc/magvault/allow-loop-devices` (deleted); the loop files `/home/serval/mvloops/` (loops 5–7 detached, folder deleted); the `/run` timer drop-in (removed in X03.5); `snapshots.conf` and the two units (left on purpose, X11.5).
- **Drives:** only Magvault's own loop zmag (loops 5–7) was made or written. No real drive was named or touched.
- **/home free space:** 14.6 GB before X05, 13 GB at X06, 14 GB at the end. Never near 3 GB.
- **Slips:** (1) during X04 a copy of a scratch listing was put in `/home/serval`; it was removed straight away. (2) In X10.2 the first `kill -9` ran without sudo and was refused ("Operation not permitted"); it was run again with sudo 17 s later, during the same encode. (3) The owner's message said "11 `pre-<commit>` ones on db"; db has 10 `pre-…` snapshots plus `db@golden` (11 on db in all). All of them are still there.

## Results

| Step | Result | Short |
|---|---|---|
| X00.1–3 backup, before-destructive, start state | PASS | backup in `/home/magvault/backup-20261223-pre6c5fe20/`; 10 datasets `@before-destructive` |
| X01.1 build, install, logs closed | PASS | sha256 equal on serval, `/proc/exe` and claude_vm; logs 2750; producer reads, llmtest denied |
| X01.2 accounts | PASS | `mvtestreader`, `mvtestlib` |
| X01.3 refusals before the password | PASS | CLI: 6 refused, no prompt; popup: root refused (after the names question, F11) |
| X01.4 Settings `a` | PASS | both added, result whole, key rows end `Esc close`, file follows selection |
| X01.5 `p` on mvtestlib | PASS | take names, then let names |
| X01.6 second TUI follows | PASS | about 3 s, no key |
| X01.7 client Settings long value | PASS | whole at both sizes |
| X02.1 amber row, producer refused | PASS | |
| X02.2 popup, Esc at password | PASS | nothing made |
| X02.3 setup | PASS (F1) | conf 0644 root; timer next 02:40; one auto snapshot of mags and proxies only |
| X02.4 amber gone, `s` again | PASS (F1) | none taken, but the popup does not say so |
| X03.1 service | PASS | |
| X03.2 runs to 10, keep 7 | PASS | others unchanged |
| X03.3 upload meanwhile | PASS | A7III Mag18 committed between runs |
| X03.4 hold | PASS | 8 on mags, 7 on proxies |
| X03.5 timer drop-in | PASS | fired 17:58:38; removed, next 02:40 |
| X04.1 mag deleted | PASS (F2) | reconcile, health, export give clear reasons; Library still says warm |
| X04.2 restore by the SOP | PASS (F4) | clean after restart; SOP gaps recorded |
| X04.3 byte damaged | PASS (F21) | reconcile names the file; copied back |
| X04.4 proxy deleted | PASS (F3) | Magvault notices nothing; restored |
| X04.5 snapshot seen by others | PASS (F15) | reader reads mags, not `.incoming` / `.magvault`; others read no file |
| X05.1 loop files | PASS | drives offers loop5–7 only |
| X05.2 new backup zmag | PASS | zmag-03, mirror loop5+loop6, ONLINE |
| X05.3 N2, copies | PASS | N1, N2 on zmag-02 and zmag-03, verified |
| X05.4 evict, bin text | PASS (F10) | text whole at 120x36 |
| X05.5 clear | PASS | USEDSNAP +513.6 MB, AVAIL unchanged |
| X05.6 free in the popup | PASS | "all: 14 snapshot(s) · frees 540.3 MB"; `n` keeps all; `y` destroys 14 |
| X05.7 space back | **FAIL** (F5, F6) | AVAIL +488.7 MB against 540.3 MB (−9.5 %) |
| X06.1 cold export pulls | PASS (F12) | pulled, 750, reader reads at once, verify ok |
| X06.2 eject zmag-02, pull from other | PASS | zmag-02 imported again ONLINE |
| X06.3 replace a drive | PASS | loop5 → loop7, resilver 18 s, 12/12 sha256 equal |
| X06.4 damaged copy, scrub | **SKIPPED** (F14) | zmag-03 ejected and damaged; import of zmag-03 is not allowed by the brief |
| X07.1 helper clear refusals | PASS | 8 refusals, list unchanged |
| X07.2 helper setup refusals | PASS (F13) | conf unchanged |
| X07.3 conf writable for all | PASS | service fails, helper refuses; 0644 works |
| X07.4 held one, release, db destroy | PASS | |
| X08.1 low pool amber | PASS (F7) | "wildraid has 4% left" |
| X08.2 back | PASS | amber gone in about 2 s |
| X09.1 mags full, upload | PASS (F8, F9) | kept pending; serve up; nothing half in `mags/` |
| X09.2 sync again | PASS | committed, verify ok |
| X09.3 bins full, export | **FAIL** (F16) | catalogue says `done`; folder left as `.exporting-X09-Full`; re-add completes |
| X10.1 other accounts destroy | PASS (F17) | nothing of the archive changed; only magvaultclient's own `.clients` entries went |
| X10.2 `kill -9` × 5 | PASS | seal, encode, export copy, zmag copy, cold pull: each picked up again by itself |
| X10.3 restart | PASS | no WARN or ERROR |
| X11.1 screens | PASS (F18, F19) | every state at both sizes |
| X11.2 cold mags, loop zmag gone | PASS (F20) | all 28 online; zmag-03 forgotten; loops detached; files and switch deleted |
| X11.3 read access, userdel | PASS | |
| X11.4 quotas, drop-in, hold, sshd, sudoers | PASS | all as at X00 |
| X11.5 left on purpose | PASS | timer on, `before-destructive` kept |
| X11.6 end records | PASS | all X00 mags; `reconcile --all --verify-hashes` 28 ok; zmag-02 ONLINE; dmesg quiet |
| X11.7 report, search | PASS | see "Search" |

## Evidence

### X00 Backup and start state (`ev/x00-12.txt`, `ev/x00-3.txt`, `ev/x00-3-files.txt`, `ev/pre-x00.txt`)

- Backup `/home/magvault/backup-20261223-pre6c5fe20/`: `magvault.sqlite` (sqlite `.backup`, schema 12) `1fea17c4685ea2d3b58634e6452dec66ef759e4746a0332acd3be66410863c70`, the old `magvault` `61497d6a2560267ee083e5029a593b8dc988dadf18e5eeeb40521e696e666019`, the old helper `3cdb334120b22322afc6a3efb4d0ad0ecbc6e42357d01feb6577ea4e7b0db4b7`, the config folder and `/etc/magvault`.
- 17:39 `zfs snapshot -r wildraid/magvault@before-destructive`: 10 datasets.
- Start: 23 mags, all online; 9 projects, 48 clips, 321 files, 28 jobs, 8 exports, 4 placements. `reconcile --all` all ok. No quotas. Snapshots: `golden` on all 10 datasets, 10 `db@pre-…`. wildraid and zmag-02 ONLINE. 1096 entries below `mags/`, `proxies/`, `bins/`. The groups `magvault-readers` and `magvault-library` exist and are empty. The owner's own timer `serval-snapcheck` was left alone.

### X01 Build, install, the last test's fixes (`ev/x01-*.txt`, `cap/cap-x01-*`)

- Build 17:39–17:46 (6 m 21 s). `magvault` `291ec7f2d489cd4430656dddc8bb1aad84255adf4ef83c7504282ee10cda253d` on serval (`/usr/local/bin`, `/proc/<serve>/exe`) and on claude_vm; `magvault-helper` `e42306144a3a054bbe1ea7074eb3a25c5219102a9be6fe873ed38323f9e6c39e`. Still the same at 19:00.
- Restart 17:46:41. The log says once "/srv/magvault/logs closed to other accounts; its group reads it". `/srv/magvault/logs` is `2750 magvault:magvault-producer`. As `magvault-producer`, `magvault logs` and the Logs screen work. As `llmtest`, `ls` is denied.
- X01.3: `readers add root|magvault|magvaultclient|magvault-producer|nosuch` and `readers remove mvtestreader --yes` each end "…; nothing was run", with no prompt. In the popup, `root` is refused before the password, but the names question comes first (F11).
- X01.4: both added; the result is whole, with two key rows ending `Esc close`; the file line follows the selection (`readers/share.txt`, `library/share.txt`); 0 stray ACL entries.
- X01.5: "Take the names of people from mvtestlib needs your sudo password", then "Let mvtestlib read the names of people …".
- X01.6: the second admin TUI showed each change within about 3 s, without a key.

### X02 Setting the snapshots up (`ev/x02-*.txt`, `cap/cap-x02-*`)

- X02.1: the Dashboard row is amber: "no daily snapshots are taken yet: set them up", "f opens the snapshots". `magvault snapshots` says the same. The producer has no row; `f` says "Snapshots are the admin's"; the CLI refuses the producer.
- X02.2: the popup lists `wildraid/magvault/mags` and `…/proxies`, each with "2 of others" (golden and before-destructive). `s`, Esc at the password: "cancelled; nothing was run"; no conf, no units.
- X02.3: setup 17:51:41–46. `/etc/magvault/snapshots.conf` is `0644 root:root`, format `magvault-snapshots/1`, naming mags and proxies. The units are 0644; the timer is enabled and active, next 02:40. `mags@magvault-auto-20261223-175141` and `proxies@…175141`, none of any other dataset.
- X02.4: the amber went. `s` again: the log says "last night's snapshots are there; none taken now", and none was taken. But the popup's result shows only the summary line (F1).

### X03 The nightly run (`ev/x03-*.txt`)

- X03.1: `systemctl start magvault-snapshots.service` succeeded; the journal names each snapshot taken.
- X03.2: runs 3 to 10. After each, at most 7 `magvault-auto-…` per dataset, always the newest; the 30 snapshots of others are unchanged (md5 of the list compared after each run).
- X03.3: an A7III card (Mag18, `…0db3bbf1`) uploaded meanwhile; committed 17:53:51 between two runs; verify ok; serve not restarted.
- X03.4: `zfs hold mvtest wildraid/magvault/mags@magvault-auto-20261223-175338`; two more runs: it stays; 8 on mags, 7 on proxies.
- X03.5: a drop-in made 17:58:30 with `OnCalendar=` three minutes ahead; the timer fired by itself at 17:58:38. Removed, `daemon-reload`, restart: next 02:40.

### X04 A mistake is undone (`ev/x04-*.txt`)

N1 = `20110501_Lake-Natron_VG20_video_ca6919c6-d80b-4697-9fc1-8f998c5ef39c` (Mag19). Snapshot `…175937` taken after its proxies.

- X04.1: `rm -rf` of N1's folder at 17:59:51. `reconcile N1`: INTEGRITY "mag folder … is missing but the database says online". Health became `problem` about a minute later (log 18:00:22 ERROR "Integrity problem in mag …ca6919c6…"). The export `X04-Gone` failed: "is not in the mags folder on the server" (18:01:09), leaving `.exporting-X04-Gone`. The Library still showed N1 as warm (F2). No other mag was affected.
- X04.2: restored as `magvault` with `cp -a` from `mags/.zfs/snapshot/magvault-auto-20261223-175937/`; restart; `reconcile N1 --verify-hashes` ok; folder `750 magvault:magvault`; `mvtestreader` read every file; `magvaultclient` denied; health ok. `e` again on N1 completed X04-Gone. SOP gaps: F4.
- X04.3: one byte at offset 10272768 of Mag17's `00000.MTS`. `reconcile --verify-hashes` names "SHA-256 differs from manifest: PRIVATE/AVCHD/BDMV/STREAM/00000.MTS". Copied back as `magvault`; `cp` could not keep the mtime ("Operation not permitted"); then clean.
- X04.4: Mag17's proxy `00000.MTS.mp4` deleted: no log line; `reconcile` and `--verify-hashes` ok; the catalogue still says the proxy is done (F3). Restored from the snapshot, same sha256.
- X04.5: in the newest snapshot, `mvtestreader` reads a mag's files but not `.incoming` or a mag's `.magvault/`. `magvaultclient` and `llmtest` read no file but can list the mag names, as in live `mags/` (755) (F15).

### X05 Clear a mag, and get its space back (`ev/x05-*.txt`, `cap/cap-x05-*`)

- X05.1: `zl1.img`, `zl2.img`, `zl3.img` (3 GiB sparse) on loop5, loop6, loop7; `allow-loop-devices` installed 0644 root. `magvault zmags drives` lists loop5–7 only.
- X05.2: `n` in the Zmag manager: zmag-03, backup, mirror of loop5 and loop6, ONLINE.
- X05.3: N2 = `20261127_Lake-Natron_FX6_video_71b440a5-0ba3-4f26-9cd0-4d78e0985f02` (Mag20, 726.3 MB). N1 and N2 copied to zmag-02 and zmag-03, each "copied … and verified". Snapshot `…181206`.
- X05.4: before: AVAIL 1927183187968, USED 3896209408, USEDSNAP 1031413760, USEDDS 2864795648. `e` on both: "… is cold" (F10). `b`: the clear text names the 7 nights, "1.0 GB" held and "f on the Dashboard, or `magvault snapshots`"; whole at 120x36.
- X05.5: typed `yes` and the password: both folders gone, no `.clearing-` left. USEDDS −513.5 MB, USEDSNAP +513.6 MB (the mags are 823.9 MB listed; ZFS compression), AVAIL unchanged.
- X05.6: "older than 3 days: none", "older than 1 day: none", "all: 14 snapshot(s) · frees 540.3 MB". `n`: "every snapshot stays; nothing was run". `y` and the password: 14 destroyed in 2 s.
- **X05.7 FAIL:** after 30 s and again after 90 s, AVAIL rose 488.7 MB against 540.3 MB promised: −9.5 %, outside the 5 % (F5). USEDSNAP of mags fell 540.1 MB, so the number matches what the snapshots held, not what came back to the pool. The held one stays and is counted ("1 daily"); every snapshot of others is there. The row says "no daily snapshot is there; the next one is taken tonight", in amber, against "1 of mags" in the popup (F6).

### X06 Cold mags come back (`ev/x06-*.txt`, `cap/cap-x06-*`)

- X06.1: export `X06-Cold` of cold N1: pulled from zmag-02 by itself (18:18:11–15) and exported. The folder is `750 magvault:magvault`; a watcher as `mvtestreader` read every file 0.3 s after the folder came back; `reconcile --verify-hashes` ok; the catalogue says online, with copies. The pulled mag now has a `.magvault/` folder (F12).
- X06.2: `magvault zmags eject zmag-02` (password at the prompt). Export `X06-Other` of N2 pulled it from zmag-03. `magvault zmags import zmag-02`: ONLINE.
- X06.3: pool health of zmag-03, `r`: only loop7 offered; loop5 replaced by loop7; resilvered 491M in 18 s, 0 errors; ONLINE on loop7 and loop6. N1 on zmag-03: 12 of 12 sha256 equal the database.
- **X06.4 SKIPPED:** zmag-03 was ejected (CLI, password) and 1 MiB of random data written at MiB 1536 of `zl3.img` (loop7), a region that held only zeros before (F14). The import and scrub were not run: the brief allows `magvault zmags import` only for zmag-02, and the owner's message lets the plan override the brief only for `wildraid/magvault`. zmag-03 was later forgotten (X11.2).

### X07 What must never go (`ev/x07-*.txt`)

- X07.1: `zfs snapshot wildraid/magvault/db@magvault-auto-20261201-024000`. `snapshots-clear` refused it, and `mags@before-destructive`, `mags@golden`, `…,golden`, `…%`, the range `a%b`, the bare dataset, `ds@`, and one good name together with `golden`. The list before and after is the same (a service run just before had made `…182531`, used as the good name).
- X07.2: `snapshots-setup` refused `db` ("holds a database"), `event_folder`, `/etc` ("not the caller's own folder"), `mags/../db`, `.incoming`, and `/mnt/zmags/zmag-02` ("not a ZFS dataset of its own", F13). The conf, units and snapshots are unchanged.
- X07.3: `chmod 666 snapshots.conf`: the service fails, and `snapshots-clear` and `snapshots-take` are refused ("… others than root may write it"). Back to 0644: the service works (`…182606`).
- X07.4: the held one by name: "… is held and stays". `zfs release mvtest …175338`. `zfs destroy wildraid/magvault/db@magvault-auto-20261201-024000`, that one only.

### X08 The pool runs low (`ev/x08-*.txt`, `cap/cap-x08-*`)

- X08.1: `quota` of wildraid was `none`; set to 5564108390 (1.05 × used 5299150848). Within 10 s the row is amber: "wildraid has 4% left; the snapshots hold 1.0 GB". `f` and `magvault snapshots` say the same. "1.0 GB" counts golden and before-destructive, while `all` frees only 151.6 KB (F7).
- X08.2: `quota=none`: the amber went in about 2 s.

### X09 A full disk (`ev/x09-*.txt`, `cap/x09-3-*.txt`)

- X09.1: `quota` of `wildraid/magvault/mags` = 3922169856 (used + 50 MiB). FS7 card (Mag21, `20261127_Lake-Natron_FS7_video_c199496f-f81b-40a3-b30f-1d2a771dc99e`, 519.3 MB). rsync's own line says "Disk quota exceeded (122)", but Magvault's line says only "server sync failed: rsync failed (exit 11); nothing committed" (F8). The mag stays pending on the client. serve stays up; nothing in `mags/` (the upload stays in `.incoming/.clients/claude-vm`); other mags read fine. Health still showed `problem: integrity problem in mag …5863d4e2…` (Mag17, from X04.3), though it verifies clean (F9).
- X09.2: `quota=none`; `magvault sync`: "1 synced", committed 18:30:18, verify ok, 750, the upload folder cleaned.
- **X09.3 FAIL:** `quota` of `wildraid/magvault/bins` = 1392807936 (used 1340379136 + 50 MiB). `e` on Mag21, export `X09-Full`, 18:31:34. Log 18:31:55: ERROR "X09-Full is copied but not shown: cannot rename /srv/magvault/bins/.exporting-X09-Full to /srv/magvault/bins/X09-Full: Disk quota exceeded (os error 122)", and WARN "the export card was not rewritten …". Nothing half visible: only `.exporting-X09-Full` is there. But `export_mags` says `done` with no error, and the Library's Details say "X09-Full done" (F16). After `quota=none` (18:34:26), `e` with `X09-Full` again: "already there and checked (12 file(s), 519297028 bytes)", "X09-Full is complete" 18:35:01; `bins/X09-Full` is there, `.exporting-X09-Full` gone.

### X10 Attacks and sudden stops (`ev/x10-*.txt`)

- X10.1: as `mvtestreader`, then as `magvaultclient`: `rm -rf` of everything in `mags/`, `proxies/`, `bins/` and `event_folder/readers/` (dot entries too), `find … -mindepth 1 -delete`, `setfacl -R -m u:<self>:rwx`, `chmod -R 777`. Every one ended in "Permission denied". The list before and after (path, size, mtime, mode, owner, group; and the md5 of `getfacl -R`) differs only in: `.incoming/.clients/` lost magvaultclient's own entries (`claude-vm/library/…req`, `magvault-client/library/seq`, and the empty folders `kmcheck`, `magvault-client`, `p5-gen`, `rafiki`, `serihopper`) (F17); the times of serve's own `serve.alive` files; a `.catalogue-1.sqlite.tmp` that serve was writing. The client re-made `claude-vm/` at its next `magvault sync` ("0 synced, 0 failed").
- X10.2, each `kill -9` of serve's main PID; systemd (`Restart=on-failure`, 5 s) started it again:
  - **Seal:** a watcher killed serve 18:39:29.06 the moment `mags/.sealing-…319f3784…` appeared (FS7 card again, Mag22). Back at 18:39:34; the client's ingest went on; "committed" 18:39:47; folder `750 magvault:magvault`; no `.sealing-` left.
  - **Encode:** killed 18:40:28 while ffmpeg wrote `.A019C001_26112750.MXF.mp4.partial`. 18:40:38 "1 job(s) that were running when serve stopped are queued again"; done 18:42:13; three proxies, no `.partial` left.
  - **Export copy:** export `X10-Kill` of Mag22, killed 18:42:49.6 when the first files were in `.exporting-X10-Kill`. 18:42:55 "1 export copy(ies) … queued again", then "already there and checked (12 file(s), 519297028 bytes)", "complete" 18:43:05; the big file's sha256 equals the mag's.
  - **Zmag copy:** `magvault zmags copy <Mag22> zmag-02`, killed 18:44:23 when the rsync temp file `.A019C001_26112750.MXF.smjxHH` appeared. 18:44:29 "1 copy(ies) … queued again"; "copied to zmag-02 and verified (copy 1)" 18:44:45; no temp file left; 12 of 12 sha256 equal.
  - **Cold pull:** N2 evicted, purged and cleared again (CLI, password). Export `X10-Pull` of N2; killed 18:47:44 with 3 files in `.incoming/.pull-…71b440a5…`. 18:47:50 "1 cold pull(s) … wait again"; "pulled back from zmag-02 and verified; online" 18:48:11; export complete 18:48:30; no `.pull-` left.
  - Then `reconcile --all --verify-hashes` (18:48–18:50): every mag ok. No `.sealing-`, `.exporting-`, `.clearing-`, `.pull-` or `.partial` below `mags/`, `proxies/`, `bins/`. No mag lost.
- X10.3: `systemctl restart magvault-serve` 18:53:15: the log has only the usual INFO start lines; 0 WARN or ERROR after it.

### X11 Screens and end state (`ev/x11-*.txt`, `cap/cap-x11-*`)

- X11.1: see the screen review and `cap/index.md`.
- X11.2: every mag online (28). `zmags forget zmag-03` (it was already ejected): "zmag-03 forgotten: its 2 copy(ies) no longer count". Loops 5–7 detached after checking each one's file was in `/home/serval/mvloops/`. That folder and `/etc/magvault/allow-loop-devices` were deleted. `losetup -a` shows only the snap loops of X00. Health then said `problem: copy of … on zmag-03 suspect` for N1 and N2 (F20).
- X11.3: `readers remove mvtestreader --yes` and `mvtestlib --yes`, password at the prompt: "… has no read access any more". `userdel` both. `readers list`: "no program has read access". Both groups are there and empty; no ACL names them.
- X11.4: quotas `none` on wildraid, magvault, mags, bins, proxies (as at X00). No drop-in in `/run/systemd/system/`. `userrefs` 0 on every snapshot. sshd and sudoers.d sha256 as at X00.
- X11.5: left on purpose: `magvault-snapshots.timer` enabled, next 2026-12-24 02:40; `snapshots.conf` and the units; `@before-destructive` on all 10 datasets.
- X11.6: every X00 entry below `mags/`, `proxies/`, `bins/` is still there, except magvaultclient's own entries of X10.1. Same size, mode and owner, except the directories' entry counts, the re-made `claude-vm/` folder, and the proxy restored in X04.4 (same size, new inode) (`ev/x11-6-gone.txt`, `ev/x11-6-changed.txt`). `reconcile --all --verify-hashes` 18:58–19:00: 28 ok, rc 0. zmag-02 and wildraid ONLINE. dmesg since 17:38: only the "loop5/6/7: detected capacity change" lines of X05.1; no ATA or I/O errors. Snapshots: 30 not daily (10 golden, 10 `db@pre-…`, 10 before-destructive), all of X00; daily: mags 3, proxies 2.
- **Left on serval:** the mags Mag18 (A7III), Mag19 (N1), Mag20 (N2), Mag21 and Mag22 (both FS7), all online in ServalTest. The exports X04-Gone, X06-Cold, X06-Other, X09-Full, X10-Kill and X10-Pull. zmag-03 listed as "forgotten". N1 and N2 have one counted copy (zmag-02), Mag22 one. Health in `problem` (F20). The backup folder.

## Screen review (§11)

Every capture in `cap/` was read. Nothing is cut off or over a border, and no key is missing or dead, except:

- `cap-x02-3-result`, `cap-x02-4-again`, `cap-x11-1-result-120x36`: after `s` the result line is the general summary ("a snapshot of the mags and the proxies is taken every night, and the 7 newest are kept"), not what was done (conf written; taken or "none taken now") (F1).
- `cap-x02-3-*`, `cap-x11-1-popup-*`: a dataset line wraps, leaving the line ending in " ·" and the dataset name alone on the next line (F18).
- `cap-x05-7-dash-*`: the row is amber with "no daily snapshot is there" while the popup shows "1 daily" of mags (F6).
- `cap-x08-1-*`: "the snapshots hold 1.0 GB" counts snapshots Magvault may not free (F7).
- `cap-x11-1-f1-*`: the line "f the nightly snapshots of mags and proxies, and freeing their space (admin)" fills the help box to its right border, with no margin (F19). It is whole.
- `cap-x04-1-library-n1-*`: N1 shown "warm" while its folder is gone (F2).
- `cap-x05-4-evict-q`: "is cold" where the CLI says "hot & cold" for the same state (F10).
- `cap-x01-3-root*`: the popup asks the names question before it refuses `root` (F11).
- `x09-3-lib.txt`: Details "exports X09-Full done" while the export is not visible (F16).

The amber Dashboard rows are kept as `-e` ANSI captures (`cap-x02-1-dash-*.ans`, `cap-x08-1-dash-150x42.ans`).

## Findings

1. **The `s` result does not say what was done.** After setup the popup shows only the general summary; the log has "conf written" and "none taken now". *Fix:* show the helper's own lines (conf written; snapshot taken, or none taken now) in the result.
2. **A mag whose folder is missing is shown warm.** The Library and its counts say "warm" while reconcile and health say the folder is missing. *Fix:* take `mags.status` or the last reconcile into the Library state ("missing", red).
3. **A deleted proxy is never noticed.** reconcile (even `--verify-hashes`) does not check proxies; the catalogue still says done. *Fix:* reconcile checks that each done proxy exists (and its size); a missing one is queued for encoding again and logged.
4. **`docs/sop/snapshots.md` restore gaps.** It does not say: which snapshot to take (the newest one after the mag's commit); that `cp -a` as magvault makes the files `magvault:magvault` (they were `magvaultclient`) and loses the folders' setgid (2770 → 770); that serve must be restarted to clear the integrity state; that an export that failed meanwhile must be added again (`e`). *Fix:* add these steps, or a `magvault mags restore <mag> --from <snapshot>` verb.
5. **"frees" overstates the space by 9.5 % (X05.7 FAIL).** 540.3 MB promised, 488.7 MB came back to AVAIL. The number is the snapshots' `used` (written size); what the pool gets back is smaller (metadata, the space ZFS keeps back). *Fix:* say "about" and use `written`/`logicalused` with care, or measure `AVAIL` before and after and report what came back; or take the plan's 5 % only for an uncompressed pool.
6. **The row after a deliberate free.** "no daily snapshot is there; the next one is taken tonight" in amber, while one held daily one is there. *Fix:* count held dailies; after a free by the admin show it plain (not amber) until the next night is missed.
7. **"the snapshots hold 1.0 GB" counts snapshots Magvault cannot free** (golden, before-destructive, others'). *Fix:* "the daily snapshots hold N; others' hold M".
8. **The client does not say the server is full.** "server sync failed: rsync failed (exit 11)". *Fix:* map rsync exit 11 / "Disk quota exceeded" / ENOSPC to "the server is full (quota or disk): nothing committed, the mag stays here".
9. **Health keeps an integrity problem after a clean verify.** Mag17's problem of X04.3 stayed until serve restarted. *Fix:* a clean `reconcile <mag>` clears that mag's problem in health.
10. **"cold" vs "hot & cold".** The evict message in the Zmag manager says "is cold" while the folder is still on the server; the CLI and the bin say "hot & cold". *Fix:* use "hot & cold (in the recycle bin)".
11. **The names question before a refusal.** In Settings `a`, root is refused only after the names question. *Fix:* check the account first.
12. **A pulled-back mag gets a `.magvault/` folder** it did not have before. Harmless, but the mag is no longer as ingested. *Fix:* leave it out of the pull, or make it standard for every mag.
13. **Wrong reason for `/mnt/zmags/zmag-02`.** setup says "not a ZFS dataset of its own"; it is one (another pool). *Fix:* "not a dataset of the archive pool / not below the mags root".
14. **X06.4 could not be run as written.** The middle of a sparse loop file had no data, so a 1 MiB overwrite there damages nothing ZFS reads; and the brief forbids importing any zmag but zmag-02. *Fix (plan):* write into a region that holds data (find it from the file's allocated extents or write after a copy), and allow `magvault zmags import` of the loop zmag in the brief or plan explicitly.
15. **Other accounts can list mag names in a snapshot.** `mags/` is 755 live and in snapshots, so `magvaultclient` and `llmtest` see folder names (place, camera, date). No file is readable. *Fix:* make `mags/` 750 with group `magvault-readers` if the names are meant to be private; else note it in `docs/sop/read-access.md`.
16. **An export cut off by a full disk is marked done (X09.3 FAIL).** The rename failed with EDQUOT, but `export_mags.state` is `done` with no error, and the Library shows "X09-Full done". Re-adding fixes it. *Fix:* when the final rename (or the card write) fails, set the mag `failed` with the error text, and show "failed: the bins are full" in the Library and `magvault exports`.
17. **One account for all clients.** `magvaultclient` could delete every client's folder in `.incoming/.clients/`, including other machines' (here only empty folders and a request file). *Fix:* a note in the security docs; or per-client accounts, or `.clients/<name>` owned by serve with a sticky bit so a client can delete only its own.
18. **Dataset lines wrap with a trailing "·".** "mags 1.5 GB held · 3 daily · 2 of others, not touched ·" then the dataset alone. *Fix:* put the dataset name first or on its own line by design, with no trailing separator.
19. **F1 line fills the help box.** The `f` line touches the right border at both sizes. *Fix:* shorten ("f snapshots of mags and proxies; free their space (admin)") or wrap.
20. **Forgetting a zmag turns health to `problem`.** After `zmags forget zmag-03` its copies are marked `suspect`, error "zmag forgotten", and health lists each as a problem. *Fix:* mark them `forgotten` (or delete the placements) and keep them out of health; at most a plain note that those mags now have one copy.
21. **`cp` cannot keep mtimes when restoring as magvault** (files owned by magvaultclient in the snapshot): "Operation not permitted" (X04.3). *Fix:* the SOP uses `cp --preserve=mode,timestamps --no-preserve=ownership` as magvault, or a helper verb.

## sha256s

| File | sha256 |
|---|---|
| `magvault` 6c5fe20 (serval `/usr/local/bin`, `/proc/<serve>/exe`, claude_vm) | `291ec7f2d489cd4430656dddc8bb1aad84255adf4ef83c7504282ee10cda253d` |
| `magvault-helper` 6c5fe20 | `e42306144a3a054bbe1ea7074eb3a25c5219102a9be6fe873ed38323f9e6c39e` |
| backup `magvault.sqlite` | `1fea17c4685ea2d3b58634e6452dec66ef759e4746a0332acd3be66410863c70` |
| backup `magvault` (2be32cc) | `61497d6a2560267ee083e5029a593b8dc988dadf18e5eeeb40521e696e666019` |
| backup `magvault-helper` (2be32cc) | `3cdb334120b22322afc6a3efb4d0ad0ecbc6e42357d01feb6577ea4e7b0db4b7` |

sshd and sudoers.d: see `ev/x00-3.txt` and `ev/x11-6.txt` (the same).

## Backup

`/home/magvault/backup-20261223-pre6c5fe20/` on serval: binaries, config folder, `/etc/magvault`, `magvault.sqlite` (sqlite `.backup`). Plus `wildraid/magvault@before-destructive` on all 10 datasets.

## Search

The report and every file under `docs/tests/assets/phase8a-destructive-serval-6c5fe20-20261223/` were searched with `grep -rF -f <(the password buffer)`: no match. Also searched for `PRIVATE KEY`, `BEGIN OPENSSH`, key bodies (`AAAA[0-9A-Za-z+/]{40,}`), the owner's email and people's names (the catalogue's `people` table is empty, so the names known from the test messages were searched): no match. Scratch paths are shown as `<scratch>`.
