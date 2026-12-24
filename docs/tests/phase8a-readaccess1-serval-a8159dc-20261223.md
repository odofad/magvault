# Catalogue and sealed mags test on serval (D36, steps 1 and 2) — a8159dc, 2026-12-23

Plan: [plans/phase8a-readaccess1-serval-20261224.md](plans/phase8a-readaccess1-serval-20261224.md). SOP: [../sop/event-folder.md](../sop/event-folder.md). Formats: [../app-access.md](../app-access.md) §4–§5.

- **Commit under test:** `a8159dc84a702bdcf594187253033b3a35abc880`, the head of `main`. It includes e46e12f, c6c24e1, f4f2151, ad58a05 and ce9d411. **Before:** 1c9fc63.
- **Hosts:** serval is the server; claude_vm is the client (key `claude-vm`, an operator key).
- **Run:** 2026-12-23, 10:39–11:02 UTC.
- **Captures and evidence:** [assets/phase8a-readaccess1-serval-a8159dc-20261223/](assets/phase8a-readaccess1-serval-a8159dc-20261223/index.md).

## Status

**PASS with findings.** No step failed, and nothing blocked the run.
- **Sealing:** the first start sealed all 20 committed mags in under a second. Every file kept its inode, size, time, owner and mode.
- **The upload account:** it cannot list, stat, read, touch, chmod, link or rename anything in a sealed mag.
- **Uploads:** a new upload is sealed as it commits, and an upload with a hard link is refused.
- **The catalogue:** it matches the live database, keeps people's names out of the general copy, and changes only when something real changes.
- **The event folder fixes:** they hold.

**SKIPPED:** R06.3, because no mag on serval is cold.

**Slip in R05.1:** my first hand upload went wrong (see below). It led to finding 1, a defect outside the plan.

## Rules kept

- **Out of bounds:** I kept all of it, as in the phase8a-library plan.
  - No `zpool` command of any kind, and no `zfs` typed by hand. Pools and snapshots were seen only through `magvault zmags`, the Zmag manager and a read-only `ls` of `mags/.zfs/snapshot`.
  - wildraid's drives, zmag's drives, the OS disks, WireGuard, multipath, elever, dora and the production hosts were left alone.
  - There are no orphan mag folders on serval: the 20 folders in `mags/` at R00 were the 20 mags of the database. So none could be touched.
- **zmag-02:** still imported, ONLINE and mounted, with auto-backup off. It has 4 copies (+Mag15 in R06.2) and no snapshot (`cap-r09-snapshots`).
- **sshd:** unchanged. `sshd_config`, every file in `sshd_config.d/` and `~magvaultclient/.ssh/authorized_keys` have the same sha256 and mtime at R00 and R09.
- **Mags:** no file in `mags/` was changed by hand. All four writes of R03.4 were refused, and the file's atime, mode and link count are the same after them.
- **What I made by hand:** in `.incoming/.clients/claude-vm/`, R05.1's upload folder, `second-name` and the `.ready` file, as the plan says. serve took the upload folder away. I removed `second-name` as R05.3 says, and also my temporary folder `/tmp/r05-claude` on serval.
- **Deleting:** nothing else was deleted by hand.
- **Groups and packages:** none made, none installed. The only group change was R01.3's `chgrp -R magvault-scripts`, which the owner approved.
- **Sudo:** no prompt asked for the magvault sudo password. `/etc/sudoers.d/` is the same at R00 and R09.
- **ZFS snapshot:** no `db@pre-a8159dc` snapshot was taken (testing guidelines §10), because the brief forbids `zfs` typed by hand. The sqlite `.backup` is the backup.
- **Card images:** opened read-only (`losetup -r`, `mount -o ro`), then unmounted and detached. `losetup -a` is empty at the end.
- **People's names:** none is in this report or its captures. The checks print counts only, and the people are called "person 1" and "person 2".
- **Secrets:** no password was typed, and no key body was printed.
- **Reading done first:** the brief (unchanged since 2026-12-20), the whole plan, testing guidelines §9–§11 (unchanged since 1c9fc63), `docs/sop/event-folder.md` and `docs/app-access.md` §4–§5.

### Slip in R05.1, and what was done

My first script (`scripts/r05.sh.txt`) ran `cp -r` and then `find … -exec chmod` as `magvaultclient`, from serval's home folder, which that account cannot enter.
- `find` failed, so the folders stayed at 2750 and the files at 0640, and the hard link was never made.
- The script did not stop there and wrote the `.ready` file anyway (10:53:28).

serve refused that upload. But the reason was not the one the step tests:

```
error: cannot move …/.clients/claude-vm/20110501_Serengeti_VG20_video_9f19e285-…/ascmhl into /srv/magvault/mags/.sealing-20110501_Serengeti_VG20_video_9f19e285-…: Permission denied (os error 13)
```

- Nothing had been moved: the upload folder was whole.
- An empty `mags/.sealing-20110501_Serengeti_VG20_video_9f19e285-…` (700 magvault:magvault) was left (`ev/r05-slip-state.txt`). That is finding 1.
- I touched neither the upload folder nor `.sealing-`.

I then did R05.1 as written, on that same upload folder, with `cd /` and `set -e` (`scripts/r05b.sh.txt`): folders 2770, files 0660, the hard link, then `.ready`. R05.2 and R05.3 are from that second try. The sync in R05.3 reused the empty `.sealing-` folder, and none is left.

### Other things done that the plan does not spell out

- **R05.1's card:** `Sony-FX6-PMHOME.img` was refused at ingest ("no camera profile matches"; it holds no clip). So R05 used `Sony-NEX-VG20.img` again with `--force`, as R04 did.
- **R06.2:** `z` in the Library offers only the whole project ("Send ServalTest (16 mag(s)) to a zmag"). I cancelled it with Esc and used `magvault zmags copy 2011_05_01_ServalTest_VG20_Mag15 zmag-02` (finding 6).
- **Extra read-only check in R03:** `mags/.zfs/snapshot/golden` (finding 3).

## Steps

| Step | Result | Notes |
|---|---|---|
| R00.1 backup | PASS | `/home/magvault/backup-20261223-prea8159dc/`, sqlite `.backup` integrity ok, schema 12 |
| R00.2 start state | PASS | 20 mags (all online), 9 projects, 6 exports, `mags/` 2.25 GB used |
| R00.3 every folder and file of `mags/` | PASS | 20 mag folders + `.incoming`, 542 entries below the mags; no orphan folder |
| R00.4 `reconcile --all` | PASS | 20 × `ok`, rc 0 |
| R00.5 event folder, dmesg | PASS | `events/` still `magvault:magvault` (the open repair); no SATA or amdgpu error |
| R01.1 build and install | PASS | same sha256 on serval and claude_vm; serve not restarted |
| R01.2 screens, stop serve | PASS | no Magvault screen open; stopped 10:46:41 |
| R01.3 the events' group | PASS | `chgrp -R` 10:46:41; folder 2750 `magvault-scripts`, 113 files 640 `magvault-scripts`; `llmtest` reads |
| R02.1 first start seals | PASS | `serve.alive` fresh after 0.7 s; one line `20 mag folder(s) sealed …`; no `is not sealed`, no `has a second name` (note on N: finding 2) |
| R02.2 mag folders | PASS | all 20 are `750 magvault:magvault`; no `.sealing-`; no orphan folder |
| R02.3 files against R00.3 | PASS | all 20 mags and `.incoming` identical (inode, size, time, owner, mode, type); no `magcard.txt` rewritten |
| R02.4 `reconcile --all --verify-hashes` | PASS | 20 × `ok`, rc 0, 1 min 19 s |
| R02.5 restart | PASS | no `sealed` line; the whole record of `mags/` identical |
| R03.1 upload account cannot see in | PASS | `ls`, `stat`, `head -c 1`: Permission denied |
| R03.2 `stat` of the mag folder | PASS | `750 magvault:magvault` |
| R03.3 client | PASS | status, mags, `mags show`, projects as before |
| R03.4 four writes refused | PASS | `touch -c -a`, `chmod u+r`, `ln`, `mv`: Permission denied; nothing changed |
| R03.5 producer | PASS | `magvault ui` (Dashboard, Library) and `projects --all` as before |
| R04.1 new upload | PASS | VG20 with `--force`: committed 10:51:29 as `2011_05_01_ServalTest_VG20_Mag15`; client `pending none` |
| R04.2 sealed as it commits | PASS | `.sealing-…` 700 at 10:51:27, then the mag folder 750 at 10:51:29; files `magvaultclient`; upload folder gone; no `.sealing-` |
| R04.3 proxies and events | PASS | 320p in 5 s; events 68 and 69 640 `magvault-scripts`, `llmtest` reads |
| R04.4 `reconcile <mag> --verify-hashes` | PASS | `ok` |
| R05.1 hand upload with a second name | PASS (second try) | see the slip; folders 2770, files 0660, `second-name` (2 links), `.ready` |
| R05.2 refused | PASS | answer and ERROR `… has a second name (a hard link)`; nothing in `mags/`; upload folder gone. The empty `.sealing-` of the first try stayed until R05.3 (finding 1) |
| R05.3 sync as usual | PASS | committed 10:54:48 as `2011_05_01_ServalTest_VG20_Mag16`; `.sealing-` reused and gone; reconcile `ok` |
| R06.1 export of a sealed mag | PASS | `P8a-Sealed`, Mag14: `copied and checked (12 file(s), 97563602 bytes)`, `done` |
| R06.2 zmag copy | PASS | `zmags copy`: `copied to zmag-02 and verified`; no sudo password asked |
| R06.3 pull of a cold mag | SKIPPED | no cold mag on serval |
| R07.1 folders, files, share.txt | PASS | 2750 / 0640; `/run/magvault/share.txt` 0644 = `readers/share.txt`; every path exists (note: finding 4) |
| R07.2 catalogue against the live database | PASS | `magvault-catalogue/1`; mags 22, projects 9, clips 46, files 309, exports 7, copies 4, locations 7, all equal; names and states as `magvault mags`; 46 proxies `done`, all on disk |
| R07.3 people | PASS | general: no `people` table, `camera_operator` empty in all 22, 0 occurrences of either name; fuller: `people` 2 rows, `camera_operator` set in 7 |
| R07.4 following changes | PASS | add: +1 in 2.5 s, new inodes; retire: +1 in 5.1 s, `retired` 1; 60 s idle: no change |
| R07.5 an open reader | PASS | same connection: generation 11, no `P8a-Cat2`; opened again: 12, there |
| R07.6 during an encode | PASS | R04's encode, 10:51:30–35: generation 2 (commit, 10:51:31), 3 (proxies done, 10:51:36); nothing between |
| R07.7 log, health, access | PASS | no `readers` WARN; health says nothing of the catalogue; `magvaultclient`, `llmtest`: Permission denied on both |
| R08.1 `answers/admin/` | PASS | `700`; producer `ls` Permission denied; encoder pause/resume answered (note: finding 7) |
| R08.2 clients while serve is stopped | PASS | `server up, committer down … stopped at 10:59:40Z`; projects listed from the cache |
| R08.3 Settings | PASS | typing `x`: `+ will be created`; Esc: old value, `✓ exists`; hint whole at both sizes; not saved (findings 5, 8) |
| R08.4 client TUI | PASS | Local media whole; Job card wrap keeps its indent; no `e change` |
| R09.1 end state | PASS | as below |
| R09.2 dmesg, log | PASS | no new SATA or amdgpu line; 2 ERRORs, both R05's refusals (the first from the slip) |

## Evidence

### R00 (`ev/r00.txt`, `ev/r00-3/`, `ev/r00-4.txt`, 10:39)

- **Running:** serve pid 1839014 at 1c9fc63 (sha256 `6305fc74…`), active, NRestarts 0.
- **Database:** schema 12; 20 mags (all online), 9 projects, 42 clips, 285 files, 25 jobs, 6 exports, 3 placements.
- **path.conf:** sha256 `246914e1…`, with the line `event_folder: /srv/magvault/event_folder` since the last test.
- **id:**
  - `magvault` is in magvault, video, render, magvault-spool and magvault-producer.
  - `magvaultclient` is in magvault-spool; `magvault-producer` is in magvault-producer; `llmtest` is in magvault-scripts.
  - The groups `magvault-readers` and `magvault-library` do not exist.
- **`mags/`:** `755 magvault:magvault`. Of the 20 mag folders:
  - 19 were `2770 magvaultclient:magvault-spool`;
  - one, `20261127_Serengeti_FS7_video_31133ffc-…` (pulled back from zmag-02 in an earlier test), was `755 magvault:magvault`.

  Below the mags were 542 entries: 191 folders `2770 magvaultclient:magvault-spool`, 311 files `660 magvaultclient`, 21 `magcard.txt` (and backups) `644 magvault:magvault-spool`, and the 31133ffc mag's own `magvault:magvault` 750/640/644 entries.
- **reconcile:** `reconcile --all` gave 20 × `ok` in 2.3 s.
- **Event folder:** as the last test left it. `events/` was `2750 magvault:magvault` with 113 files, and `llmtest` got `Permission denied`. `answers/admin/` was `2750 magvault:magvault-producer`.

### R01 (`ev/r01-*.txt`)

- **.1:** built 10:39:53–10:45:57 from a8159dc, rc 0. Installed at 10:46:24 while the old serve kept running.

  | Binary | sha256 |
  |---|---|
  | magvault (build, /usr/local/bin, claude_vm) | `da994e11d8ed42d3fd9c589db3657883b191257fdb4c5baa4655afc0afb2eb34` |
  | magvault-helper (build, /usr/lib/magvault) | `88eabd4da67d20b62a4d2aa6f4e3f82aee4d211fe514b24daf81b87e83d45603` |

  Both report `magvault 0.1.0 (a8159dc)`.
- **.2:** no `magvault ui` process and no tmux of magvault or magvault-producer. serve was stopped at 10:46:41 (`serve stopped`).
- **.3:** `chgrp -R magvault-scripts /srv/magvault/event_folder/events`, rc 0. Then `drwxr-s--- magvault magvault-scripts` and 113 × `640 magvault-scripts`, and `llmtest` read `…00000067-export-done.txt`.

### R02 (`ev/r02-*.txt`)

- **.1:** `systemctl start` at 10:46:55.42; `serve.alive` was fresh at 10:46:56.12 (0.70 s), and health was ok. The log:

  ```
  10:46:55Z INFO system  20 mag folder(s) sealed: the upload account cannot reach them any more
  10:46:55Z INFO events  the line events: /srv/magvault/events in path.conf is not used: …
  10:46:55Z INFO system  serve started (client commits)
  10:46:55Z INFO readers the catalogue for other programs is in /srv/magvault/event_folder/readers
  ```

  N = 20: the 19 folders of `magvaultclient`, and the 31133ffc folder, which was serve's own but open to others (755) and was closed in place (finding 2).
- **.2:** all 20 folders are `750 magvault:magvault`. 19 have a new inode (a new folder, with the contents moved in); 31133ffc keeps inode 189658. No `.sealing-` is left.
- **.3:** for all 20 mags and `.incoming`, the sorted `%i %s %T@ %u:%g %m %y %P` records are byte for byte the same as R00.3's (`ev/r02-23.txt`). Nothing was copied or written, and no `magcard.txt` changed.
- **.4:** `reconcile --all --verify-hashes` gave 20 × `ok`, rc 0, in 1 min 18.7 s.
- **.5:** restart at 10:48:45, pid 1881836: no `sealed` line, and `diff` of the whole `mags/` record is empty.

### R03 (`ev/r03-*.txt`)

- **The mag:** `2011_05_01_ServalTest_VG20_Mag14` (`…f8e1d14f-…`), uploaded from claude_vm in the last test. `sudo -n -u magvaultclient` needs no password.
- **.1:** as magvaultclient: `ls` of the folder, `stat` and `head -c 1` of `PRIVATE/AVCHD/BDMV/STREAM/00000.MTS`, and `ls` of a subfolder all gave `Permission denied`.
- **.2:** `stat -c '%a %U:%G'` of the folder gave `750 magvault:magvault`, rc 0.
- **.3:** the client's `status` (ready), `mags` (20), `mags show … Mag14` (both clips `320p ready`) and `projects` answered as before.
- **.4:** `touch -c -a`, `chmod u+r`, `ln … .clients/claude-vm/r03-link` and `mv` of the folder each gave `Permission denied`. The MTS file's atime, mode (660) and link count (1) are the same before and after. Neither `r03-link` nor `…-r03` exists.
- **.5:** the producer TUI shows `server running`, the Library lists the 16 ServalTest mags with their details, and `projects --all` is as at R00.
- **Extra:** `mags/.zfs/snapshot/golden` exists, and `magvaultclient` can list it (finding 3).

### R04 (`ev/r04-*.txt`)

- **.1:**
  - Ingest: `Sony-NEX-VG20.img` (sha256 `3dbac7e3…`) with `--project ServalTest --location Lake-Natron --no-sync --yes --force` made `20110501_Lake-Natron_VG20_video_ec7a0e0b-…`, rc 0.
  - Sync, 10:51:15–10:51:32: `1 synced, 0 failed`, rc 0, and `status` says `pending none`.
  - Log at 10:51:29: `Mag … committed from client claude-vm · 97.6 MB · 12 files, 2 clips`. It is `2011_05_01_ServalTest_VG20_Mag15`.
- **.2:** what the watcher on `mags/` saw:

  | Time | State |
  |---|---|
  | 10:51:18 | upload folder in `.clients/claude-vm/` (2770 `magvaultclient`) |
  | 10:51:26.8 | `.….ready` |
  | 10:51:27.2 | `.sealing-…` `700 magvault:magvault`, upload folder gone |
  | 10:51:29.8 | `…ec7a0e0b-…` `750 magvault:magvault`, `.sealing-` gone, `.ready` gone |

  Afterwards the files are `660 magvaultclient:magvault-spool` and the folders `2770 magvaultclient`, all with one link; `magcard.txt` is `644 magvault:magvault`. The answer is `committed`.
- **.3:** 320p job 24e70374 ran 10:51:30–35 on the GPU. Event 68 `mag-committed` and 69 `proxies-done` are 640 `magvault:magvault-scripts`, and `llmtest` read both.
- **.4:** `reconcile … --verify-hashes` gave `ok`, rc 0.

### R05 (`ev/r05-*.txt`)

- **.1 (second try, 10:54:14):** the upload folder `20110501_Serengeti_VG20_video_9f19e285-…` (VG20 with `--force`, `--no-sync`) had 12 folders 2770 and 15 files 0660, all `magvaultclient:magvault-spool`. `second-name` and `MP_ROOT/100PNV01/M2U00001.MPG` share inode 231812, with 2 links. `.….ready` was made at 10:54:15.17.
- **.2, the answer at 10:54:15.20:**

  ```
  format: magvault-commit-result/1
  error: /srv/magvault/mags/.incoming/.clients/claude-vm/20110501_Serengeti_VG20_video_9f19e285-…/MP_ROOT/100PNV01/M2U00001.MPG has a second name (a hard link)
  ```

  - **Log:** `10:54:15Z ERROR ingest Upload … from client claude-vm refused; nothing committed`, with the same reason.
  - **`mags/`:** no `…9f19e285…` folder.
  - **The upload:** the folder was removed by serve. `second-name` is left, now with 1 link.
  - **`.sealing-`:** the empty one from the first try was still there.
- **.3, 10:54:31:**
  - `second-name` (as magvaultclient) and `/tmp/r05-claude` were removed.
  - Sync gave `1 synced`. Log at 10:54:48: `committed … 97.6 MB · 12 files, 2 clips`. It is `2011_05_01_ServalTest_VG20_Mag16`.
  - The folder is `750 magvault:magvault`, no `.sealing-` is left, and `.clients/claude-vm/` holds only `library/`. Reconcile with hashes gave `ok`.

### R06 (`ev/r06-*.txt`, `cap-r06-*`)

- **.1:** Library, ServalTest, Mag14, `e`, `P8a-Sealed`, Enter at 10:55:47. The log at 10:55:49: `copied and checked (12 file(s), 97563602 bytes)` and `P8a-Sealed is complete: 1 mag(s), every file checked`; events 72 and 73.
  - The TUI showed `exports P8a-Sealed done`.
  - The export's files are 640 with ACL `group:magvault-bins:r--`, `mask::r--`.
- **.2:** `magvault zmags copy 2011_05_01_ServalTest_VG20_Mag15 zmag-02`, 10:56:34–41: `copied to zmag-02 and verified (copy 1)`. `zmags show zmag-02` lists it `complete`. No sudo prompt.
- **.3:** SKIPPED. `magvault zmags` shows 0 cold mags, and all 22 are warm.

### R07 (`ev/r07-*.txt`)

- **.1:**
  - `readers/` and `library/` are `2750 magvault:magvault`. Each holds `catalogue-1.sqlite` and `share.txt`, `640 magvault:magvault`.
  - `/run/magvault/share.txt` is `644` and equal to `readers/share.txt`, so it names `…/readers/catalogue-1.sqlite`. `library/share.txt` names the library copy.
  - All six paths in each file exist.
- **.2:** opened with `file:…?mode=ro&immutable=1` as root at generation 9, and the live database read with `mode=ro` and `query_only`.

  | Table | Catalogue (both copies) | Live |
  |---|---|---|
  | mags (not failed or ingesting) | 22 | 22 |
  | projects (not merged; none are) | 9 | 9 |
  | clips | 46 | 46 |
  | files | 309 | 309 |
  | exports (rows of export and mag) | 7 | 7 |
  | copies | 4 | 4 (placements) |
  | locations | 7 | 7 (`locations.txt`) |

  - The 22 display names are exactly those of `magvault mags`.
  - `state` is `online` for all 22, and the Library shows `warm` for each.
  - All 46 proxies are `done`, and each file is under `proxies/`.
  - `meta`: `format magvault-catalogue/1`, `magvault_version 0.1.0`; the same `content` hash in both copies.
- **.3:**
  - **General copy:** tables without `people`; `camera_operator` empty in all 22 rows. Each name from `people.txt` (two people) occurs 0 times in the file, and so does each first name. No clip description holds one.
  - **Fuller copy:** `people` with 2 rows; `camera_operator` set in 7 mags. Each name occurs once.
- **.4:**
  - `locations add P8a-Cat` at 10:57:54.5: both files went to generation 10 with new inodes after 2.5 s, and `P8a-Cat` is there with `retired` 0.
  - `retire --yes` at 10:57:57.4: generation 11 after 5.1 s, with new inodes and `retired` 1.
  - 60 s with no change, to 10:59:02: generation 11 and the same inodes.
- **.5:**
  - A connection held at generation 11; `add P8a-Cat2` at 10:59:02.8; new file (generation 12) at 10:59:04.4.
  - The same connection still read generation 11 with no `P8a-Cat2`. A new connection read 12 with `P8a-Cat2` = 0.
  - Retired at 10:59:04.7, which made generation 13.
- **.6, the whole poll (`ev/r07-poll.txt`, once a second, 10:50:39–10:59:10):**

  | Generation | Built at | Cause |
  |---|---|---|
  | 1 | 10:46:55 | first start; kept through the restart of 10:48:46 |
  | 2 | 10:51:31 | R04 commit |
  | 3 | 10:51:36 | R04 proxies done; the encode ran 10:51:30–35 |
  | 4, 5 | 10:54:48, 10:54:54 | R05 commit, proxies |
  | 6, 7 | 10:55:48, 10:55:53 | R06.1 export queued, done |
  | 8, 9 | 10:56:37, 10:56:42 | R06.2 copy started, verified |
  | 10–13 | 10:57:56, 10:58:02, 10:59:03, 10:59:09 | R07.4, R07.5 |

  Each is a real change, with at least 5 s between builds.
- **.7:**
  - Log: 0 `WARN … readers` lines today.
  - Health: `format`, `at` and `state: ok` only.
  - As `magvaultclient` and as `llmtest`, `sqlite3.connect` gives `unable to open database file` and `head -c 1` gives `Permission denied` on both copies.

### R08 (`ev/r08-*.txt`, `cap-r08-*`)

- **.1:** `answers/admin/` is `700 magvault:magvault-producer` (finding 7), with its 12 answers `640 magvault:magvault`.
  - As magvault-producer, `ls` and `head` give `Permission denied`.
  - `encoder pause` and `resume` as magvault: `encoder queue paused …`, `… resumed`, rc 0, with the answer `status: ok` in `answers/admin/`.
- **.2:** serve stopped at 10:59:40.
  - claude_vm `magvault status`: `server up, committer down (magvaultclient@10.66.0.9): the server answers but does not commit; stopped at 2026-12-23T10:59:40Z`.
  - `magvault projects` lists the six server projects (plus the local temp one). `projects.cache` was rewritten at 10:59:46 with them, not emptied.
  - serve started at 10:59:47, pid 1903090; `status` says ready again.
- **.3:**
  - Settings at both sizes, `event_folder`, Enter: `✓ exists`.
  - `End`, `x`: the row shows `/srv/magvault/event_folderx▏  + will be created`, and so does the right pane's Validation, before any Enter.
  - Esc: `/srv/magvault/event_folder  ✓ exists`. path.conf is unchanged (`246914e1…`).
  - The right pane's last line `Enter edit · Esc dashboard` is whole at 150x42 and 120x36.
- **.4:**
  - **Client Dashboard:** Local media `21 on the server, kept`, the bar and `3.3 GB used / 10.5 GB free`, whole at both sizes (wrapped at 120x36).
  - **Job card:** at 120x36 `the project.` keeps its two-space indent. The key line is `↑↓ project · r refresh · d details · Esc dashboard · F1 help`, with no `e`, and the card says `This key: read-only (a producer key may change the Job card)`.

### R09 (`ev/r09.txt`, 11:01:44)

- **Build and database:** a8159dc, pid 1903090, NRestarts 0. `/proc/1903090/exe` is `da994e11…`. Integrity ok, schema 12.
  - 22 mags (all online), 9 projects, 46 clips, 309 files, 27 jobs, 7 exports, 4 placements.
- **path.conf:** `246914e1…`, as at R00.
- **id:** the same lines as R00.
- **`mags/`:** 22 folders `750 magvault:magvault`, `.incoming` 755, no `.sealing-`. 2.30 GB used.
- **Event folder:** as R00.5, but `events/` is now `2750 magvault-scripts` (120 files, all `magvault-scripts`) and `answers/admin/` 700, plus `readers/` and `library/`.
- **zmag-02:** ONLINE, mirror of ZC20L911 and 314AKTRKFWCC, no errors, 4 copies, auto-backup off, no snapshots.
- **Unchanged:** sudoers.d and sshd, as R00.
- **dmesg:** 100 new lines (96 audit, 4 kauditd), no SATA or amdgpu.
- **Log since 10:46:**
  - 2 ERRORs, both R05's (10:53:28 the slip, 10:54:15 the hard link).
  - WARNs: forced re-ingest ×2, frame rate ×4, committer down (R08.2).
- **Nothing left:** no `magvault ui` process, no `/tmp/r05-claude`; `.clients/claude-vm/` holds only `library/`.

## Screen review (§11)

- **`cap-r08-3-typed-x-*`:** while a value is being edited, the right pane's last line and the bottom key line still say `Enter edit · … · Esc dashboard`. But Enter keeps the value and Esc cancels the edit (finding 5).
- **`cap-r08-3-*-120x36`:** the right pane's `on disk   /srv/magvault/event_fo…` is cut. The whole path is in the list on the left (finding 8).
- **`cap-r06-2-zmag-popup-150x42`:** `z` in the Library, with a mag selected, offers only the whole project: `Send ServalTest (16 mag(s)) to a zmag … Enter copy the missing mags`. The key line says only `z zmag` (finding 6).
- **`cap-r06-1-done-*`:** after one export, the status line says `2 accepted by serve; the last: … added to P8a-Sealed`. The two are the create and the add, which reads oddly for one action. Noted, not a finding.
- **The Library's clip paths** (`…TE/AVCHD/BDMV/STREAM/00000.MTS`): cut from the left on purpose, as before.
- **The client's `● server ready`:** it stays by design (ce9d411).
- **No other problems:** no overlaps, no destructive choice preselected, and no key shown that does nothing. Colours were not checked (text captures only).

## Findings

1. **A refused upload can leave a `.sealing-<folder>` behind in `mags/`.** The cause is that a subfolder of the upload is not writable by serve's group.
   - **When:** in my first R05.1 try, the subfolders were 2750. A rename of a folder needs write access to that folder (for its `..`), so `take_in` failed on the first entry.
   - **What happens:** the answer says only `cannot move …/ascmhl into …: Permission denied (os error 13)`. The `.sealing-` folder that `move_contents` had already made stays, because the error returns before `commit_upload`'s cleanup.
   - **Risk:** here nothing had moved, and the next upload of the same folder reused it. But if a move stops part-way, the moved files sit in a 700 folder that the database does not know and that `reconcile` does not report, until the same upload comes again. An upload that is never sent again stays there for good.
   - **Can a real client cause it?** The real client's uploads had 2770 folders, so they were not affected. Another client, or an upload made by hand, can do it.
   - *Fix:*
     - Check before moving anything, in `one_name_each` or a sibling, that every folder in the upload lets serve's group write. If one does not, refuse with a clear reason ("folder … is not writable by magvault-spool; send folders 2770").
     - Remove an empty `.sealing-` folder when `take_in` fails.
     - Have `reconcile` (or serve's start) list `.sealing-` folders that no upload or mag claims.
2. **The sealing count counts mags that were serve's own already.** The log said 20; 19 folders belonged to the upload account. The 20th (31133ffc, pulled back from a zmag) was `755 magvault:magvault`, which is open to others, and was closed in place. The code is right to close it. But the plan's "N … whose folder was not serve's own" and the log line count differently.
   - *Fix:* say both in the line ("20 mag folder(s) sealed (19 moved in, 1 closed in place)"), or word the plan as "not sealed (750, serve's own)".
3. **Snapshots of the mags dataset keep the folders open.** serval's mags dataset has the snapshot `golden` (from before 16 December), and `magvaultclient` can list the old mags in `mags/.zfs/snapshot/golden/`, which are still 2770. Snapshots are read-only, so nothing can be changed, and serval's snapshot holds no current mag. But on a production server, any snapshot taken before the upgrade still lets the upload account read the mags it holds.
   - *Fix:* say this in the upgrade notes (and in `app-access.md`'s part on sealing). Consider `snapdir=hidden` plus a note that hidden still allows the path, or have the SOP name snapshots taken before sealing as something the admin may want to destroy.
4. **The catalogue folders have serve's own group until the admin acts, and the group-change path is untested.** `readers/` and `library/` are 2750 `magvault:magvault`, so no other program can read either catalogue until the admin makes `magvault-readers` and `magvault-library` and runs the SOP's `chgrp -R`. This is as the SOP says. But this test could not make those groups, so it could not check that a new `catalogue-1.sqlite`, renamed in at every build, keeps the folder's group.
   - *Fix:* no code change. Test it in the run that makes the groups: one build after the `chgrp`, then `stat` of the new file.
5. **Settings' key hints do not change while a value is edited.** During the edit, both the pane's line and the bottom line say `Enter edit · Esc dashboard`. But Enter keeps the value and Esc gives back the old one.
   - *Fix:* while editing, show `Enter keep · Esc cancel` (and leave out `Ctrl+S`, `r` and `Ctrl+L` if they do not work then).
6. **There is no zmag copy of one mag in the Library.** With a mag selected, `z` offers only the project ("Send ServalTest (16 mag(s))"), and the key line says only `z zmag`. To copy one mag, the admin needs `magvault zmags copy`.
   - *Fix:* offer the selected mag in the popup (mag / project), or call the key `z project to a zmag`. Plans should name `magvault zmags copy` for one mag.
7. **`answers/admin/` keeps the group `magvault-producer`.** It is 700, so the group gives no access. But it still shows the producers' group, and the SOP says "not used".
   - *Fix:* give it serve's own group when serve sets the mode at start.
8. **Settings at 120x36 cuts the right pane's "on disk" value** (`/srv/magvault/event_fo…`).
   - *Fix:* wrap it, or cut it in the middle so the end of the path stays.

## sha256

| What | sha256 |
|---|---|
| magvault a8159dc (build, /usr/local/bin, /proc, claude_vm) | `da994e11d8ed42d3fd9c589db3657883b191257fdb4c5baa4655afc0afb2eb34` |
| magvault-helper a8159dc | `88eabd4da67d20b62a4d2aa6f4e3f82aee4d211fe514b24daf81b87e83d45603` |
| old magvault 1c9fc63 (backup) | `6305fc743508bef22141e5883db914537438492d20d07d904848bb8f50218ecc` |
| old magvault-helper (backup) | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| magvault.sqlite before (backup, schema 12) | `8814943ddbe7c1cbaadc4db8cc6d6dc7ec701029b32ecd12a04fc74df7949d80` |
| path.conf (unchanged) | `246914e159fed0d73eb8095bbc9c41dea528b4dab757dafff217b23a09d33b3b` |
| sshd_config (unchanged) | `f5f0b40412fd9a84b787d967efbcb576728d398e8d40d0d32c825004a04a4999` |
| sshd_config.d/60-magvault-keys.conf (unchanged) | `ec77b2e5f4d5a07c2442f5a887717905d3b4966a49307b49f586e740fadd1dfb` |
| ~magvaultclient/.ssh/authorized_keys (unchanged) | `783f5983a3a20cea9c5faf07e5c4c4a7ff8d407860442367ad0ed509d2598774` |
| Sony-NEX-VG20.img (read only) | `3dbac7e368c37bf609e1377c78b53b86f6f85fbb649c8127ff453b00a227a1d3` |
| Sony-FX6-PMHOME.img (read only; refused at ingest) | `7e518b2aaa587cb3f640f92dd980bc89b9d0061a900bada312a17e8c2200b170` |

**Backup:** `/home/magvault/backup-20261223-prea8159dc/` on serval.

## What stays on serval

- **The build:** a8159dc is installed and serve runs it. Every mag folder is sealed (750, serve's own).
- **`events/`:** now `magvault-scripts`, with every event file in it.
- **New mags:**
  - `2011_05_01_ServalTest_VG20_Mag15` (ec7a0e0b), with a copy on zmag-02;
  - `2011_05_01_ServalTest_VG20_Mag16` (9f19e285).

  Both are further ingests of VG20's files.
- **The export `P8a-Sealed`** (Mag14).
- **The locations `P8a-Cat` and `P8a-Cat2`,** retired.
- **Events and jobs:** events up to 74; jobs +2.
- **The catalogues:** in `event_folder/readers/` and `library/`, at generation 13.
- **On claude_vm:** both new mags are in local staging, kept (one backup).

## Secret search

- **What was searched:** this report and every file in the assets folder.
- **Patterns:**
  - `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` (an ed25519 public key body);
  - `passw(or)?d *[:=] *<value>`;
  - the two people's names from `people.txt`.
- **Result:** no matches, except the pattern list in this section.
- **Not checked:** the test machine holds no copy of any real password, so a `grep -F -f <passwords>` was not possible. No password was typed in this run.
