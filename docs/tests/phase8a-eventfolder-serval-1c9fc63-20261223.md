# Event folder test on serval (D42 step 1) — 1c9fc63, 2026-12-23

Plan: [plans/phase8a-eventfolder-serval-20261224.md](plans/phase8a-eventfolder-serval-20261224.md). SOP: [../sop/event-folder.md](../sop/event-folder.md).

- **Commit under test:** `1c9fc63abab63948010729b71176712042717001`, the head of `main`. It includes 492fbe7 and b26e15e. **Before:** d0e4037.
- **Hosts:** serval is the server; claude_vm is the client (key `claude-vm`, an operator key).
- **Run:** 2026-12-23, 08:04–08:28 UTC.
- **Captures and evidence:** [assets/phase8a-eventfolder-serval-1c9fc63-20261223/](assets/phase8a-eventfolder-serval-1c9fc63-20261223/index.md).

## Status

**PASS with findings.** serve started after the move, and every client and account kept working. Nothing blocked the run, and nothing was repaired by hand.

**Non-blocking FAILs (as written):**
- **E02.2:** between the save and the restart, claude_vm already saw the server as "committer down", and its project list went empty. Finding 2.
- **E03.2 / E03.4:** the move logged `cannot give /srv/magvault/event_folder/events the group of /srv/magvault/events`. The events folder and all 109 moved event files lost the group `magvault-scripts`, so outside scripts can no longer read them. Finding 1.
- **E03.4:** `answers/admin/` has group `magvault-producer`, where the SOP table gives serve's own group, so producers can read the admin's answers. Finding 3.

**SKIPPED:** none. E06.2's `magvaultclient` part ran, because `sudo -n -u magvaultclient` needs no password on serval.

## Rules kept

- **Out of bounds:** I kept all of it, as in the phase8a-library plan.
  - No `zpool` command of any kind, and no `zfs` typed by hand.
  - wildraid's drives, zmag, the OS disks, WireGuard, multipath, elever, dora and the production hosts were left alone.
  - The `""` folder stays.
- **sshd:** unchanged. The sha256s of `sshd_config`, `sshd_config.d/*` and `~magvaultclient/.ssh/authorized_keys` are the same at E00, E08 and E11.
- **zmag-02:** still imported, ONLINE and mounted, with 3 copies and auto-backup off. The snapshots view says "no snapshots" (`cap-e11-snapshots`).
- **Deleting:** nothing by hand. serve removed the old folders in the move. The old forged request in `.clients/claude-vm/library/` stays, unread.
- **Groups and packages:** none made, none installed.
- **Sudo:** no prompt asked for the magvault sudo password. `/etc/sudoers.d/` is the same at E00 and E11.
- **ZFS snapshot:** no `db@pre-1c9fc63` snapshot was taken, since the brief forbids `zfs` typed by hand. The sqlite `.backup` is the backup.
- **Card image:** `Sony-NEX-VG20.img` was opened read-only (`losetup -r`, `mount -o ro`), unmounted and detached afterwards. `losetup -a` is empty at the end.
- **Secrets:** no password was typed. Key bodies are cut from every printed key line.
- **Reading done first:** the brief (unchanged since 2026-12-20), the whole plan, testing guidelines §9–§11 (`git diff d0e4037 HEAD` empty) and `docs/sop/event-folder.md`.

### Things done that the plan does not spell out

- **The old `p5tui` screen:** E02.4 says to close every Magvault screen on serval. Besides my own TUIs, one was left from Phase 5: a `p5tui` tmux session of `magvault`, running `magvault ui` since 2026-12-18 (an old binary, pid 77875). I quit it with `q`, and its tmux session ended (`ev/e02-4.txt`). Notes from earlier runs said to leave it; the plan's step takes precedence.
- **E04.1 and the old key line:** on serval, `magvaultclient` has `AuthorizedKeysFile none`. sshd asks `magvault authorized-keys` for the lines at each login (`sshd_config.d/60-magvault-keys.conf`). So no client uses a hand-written or old line: after the save, claude_vm gets the new line (`--results …/event_folder/answers`).
  - To check the old line, I ran its gate command by hand as `magvaultclient`, in both forms (Key module with `--config`, hand-written without), with `--results …/.incoming/.results` and the read-only commands `ping`, `projects` and `role`. All were answered through the `.results` link (`ev/e04-1-oldline.txt`).
- **E04.2, `--force`:** every card image on claude_vm was ingested before, so ingest refused with "already dumped … pass --force". I passed `--force`, which made a second mag of VG20's files: `2011_05_01_ServalTest_VG20_Mag14` (f8e1d14f). It stays. `--location Lake-Natron` was needed for `--yes`.
- **E03.3:** `locations retire P8a-Waits` asks for `--yes`; given.

### Slips

None that changed anything.
- The first folder record in E00 ran its globs as the `serval` user, so it listed nothing under `.clients`. I reran it as root before the build; both are in `ev/e00.txt`.
- My first `ingest --yes` lacked `--location` and stopped before copying (rc 1, nothing copied).

## Steps

| Step | Result | Notes |
|---|---|---|
| E00 backup and start | PASS | schema 12; old folders, groups, counts, key lines recorded |
| E01.1 build and install | PASS | same sha256 on both hosts and in /proc |
| E01.2 upgrade changes nothing | PASS | no `moved to`; folders the same; `serve.alive` fresh |
| E01.3 settings and screen | PASS | `not set: requests and answers stay under incoming`; nine roots; Save not blocked; F1 fits; finding 7 |
| E01.4 client | PASS | status, mags |
| E02.1 set event_folder | PASS | `+ will be created` (only after Enter: finding 5); answer names it, asks for a restart (finding 6) |
| E02.2 client before the restart | **FAIL** (non-blocking) | committer down, empty project list (finding 2) |
| E02.3 path.conf | PASS | one line added, the rest as before |
| E02.4 close every screen | PASS | mine and the old `p5tui` |
| E03.1 a waiting request | PASS | `.producer/<uuid>.req` as magvault-producer, serve stopped |
| E03.2 the move's log | **FAIL** (non-blocking) | the request applied; five `moved to`; `events:` not used; but `cannot give … the group` (finding 1) |
| E03.3 the waiting answer | PASS | `answers/producer/<uuid>.result` `status: ok`; P8a-Waits listed, then retired |
| E03.4 modes and groups | **FAIL** (non-blocking) | as the SOP table except `events/` (magvault, not magvault-scripts) and `answers/admin/` (magvault-producer) (findings 1, 3); every inbox there |
| E03.5 counts, links, gone | PASS | counts the same; `.results` and `events` are links; `.admin`, `.producer`, `.producer-results` gone; `.clients` kept; finding 4 |
| E04.1 client after the move | PASS | status, mags, projects, locations; the old line by hand too |
| E04.2 ingest and sync | PASS | committed; synced; result in `answers/claude-vm/` |
| E04.3 Job card | PASS | operator key: refused, WARN in the server log |
| E04.4 client TUI | PASS | header `● server ready`, sync, Job card; finding 8 |
| E05 producer | PASS | `server running`; P8a-Inbox created and closed; answers in `answers/producer/` |
| E06.1 admin request | PASS | encoder pause and resume; answers in `answers/admin/` |
| E06.2 who may do what | PASS | all six refused with Permission denied |
| E07 events | PASS | `mag-committed` 64, `proxies-done` 65 after 63, seen through the old path (but see finding 1) |
| E08 Key module lines | PASS | `--results /srv/magvault/event_folder/answers`, nothing else new; sshd unchanged |
| E09 second restart | PASS | no `moved to`, no `left in the old`; client as E04.1 |
| E10 newly copied export file | PASS | `group:magvault-bins:r--`, mask `r--`, 640; 17 of 17 files |
| E11 end state | PASS | |

## Evidence

### E00 (`ev/e00.txt`, `ev/e00-keys.txt`, 08:04–08:06)

- **Backup:** `/home/magvault/backup-20261223-pre1c9fc63/`, holding magvault.sqlite (`.backup`, integrity ok, **schema 12**), magvault (d0e4037), magvault-helper, config, etc-magvault and the unit with its drop-in.
- **Start state:** 19 mags, 9 projects, 40 clips, 24 jobs; `exports`: P-Close, P8a-Acl, P8a-Fix, P8a-One, P8a-Two.
- **path.conf:** sha256 `c72b6eb6…`, with `events: /srv/magvault/events` and no `event_folder`.
- **Accounts:** `id magvault` gives groups magvault, video, render, magvault-spool and magvault-producer. It is **not** in `magvault-scripts`.
- **Old folders:**

  | Folder | Mode | Owner:group |
  |---|---|---|
  | `.incoming` | 755 | magvault:magvault |
  | `.admin` | 700 | magvault:magvault |
  | `.clients` | 2770 | magvault:magvault-spool |
  | `.producer` | 3770 | magvault:magvault-producer |
  | `.producer-results` | 2750 | magvault:magvault-producer |
  | `.results` | 2750 | magvault:magvault-spool |
  | `.clients/<label>` (6) | 2770 | magvaultclient:magvault-spool |
  | `.results/<label>` (4) | 2750, magvault-client 2755 | magvault:magvault-spool |
  | `/srv/magvault/events` | 2750 | magvault:magvault-scripts |

  The event files there were 640 `magvault:magvault-scripts`. There were no extended ACLs.
- **File counts:**
  - `.results`: 8 top-level files, `claude-vm` 21, `magvault-client` 1, `rafiki` 1, `serihopper` 2;
  - `.producer-results` 191; `.admin` 1 (seq); `.producer` 1 (seq);
  - events 109 (seq 1–63).
- **Key lines:** the hand-written `authorized_keys` has 3 lines (rafiki, serihopper, magvault-client), each `--results …/.incoming/.results`. But the drop-in sets `AuthorizedKeysFile none` for magvaultclient, and `magvault authorized-keys` prints 4 lines (with claude-vm), all `--results /srv/magvault/mags/.incoming/.results`.
- **dmesg:** no SATA or amdgpu lines.

### E01 (`ev/e01*.txt`, `cap-e01-*`)

- **.1:**
  - Build: 08:06:47–08:12:46, rc 0.
  - Install at 08:13:00; serve pid 1831535.
  - sha256 `6305fc74…` is the same for the build, /usr/local/bin, `/proc/1831535/exe` and the client binary. All of them report `magvault 0.1.0 (1c9fc63)`. The helper is unchanged.
  - Schema stays 12.
- **.2:** the log since the restart has no `moved to`. The folder record is identical to E00's (`diff` empty). `.results/serve.alive` was written at 08:13:30: `alive 1798013610 1831535 idle`.
- **.3:**
  - `magvault settings` gives `event_folder    (not set)    not set: requests and answers stay under incoming`.
  - **Settings screen:** nine roots at both sizes, with `event_folder` `· not set`. Ctrl+S with nothing changed: "nothing to save: the file is as shown". It is not blocked, and path.conf is unchanged.
  - **F1 help:** whole at both sizes.
- **.4:** `magvault status` says `server ready (magvaultclient@10.66.0.9): uploads are verified and committed`. `mags`, `projects` and `locations` were answered.

### E02 (`ev/e02-*.txt`, `cap-e02-*`)

- **.1:** event_folder, Enter, `/srv/magvault/event_folder` (beside mags, bins and the other roots).
  - While typing, and 3 s later, the row still said `· not set`. After Enter it said `*/srv/magvault/event_folder  + will be created` (finding 5).
  - Ctrl+S at 08:15:35: `path.conf saved (event_folder:  → /srv/magvault/event_folder, folder created); restart serve to use the new roots`. The same line is in the log (finding 6).
  - The folder was made at 755 `magvault:magvault`, empty.
- **.2, before the restart, 08:15:55:**
  - `magvault status` gives `server up, committer down (magvaultclient@10.66.0.9): the server answers but does not commit; not running`.
  - `magvault projects` lists only the local temp project, and `projects.cache` and `requirements.cache` were rewritten empty (`ev/e02-2-cache.txt`).
  - serve logged `WARN client claude-vm … server up, committer down (not running)`.
  - **The cause:** `magvault authorized-keys` already prints `--results /srv/magvault/event_folder/answers` for claude-vm (`ev/e02-3.txt`). That folder has no `serve.alive` and no lists until serve restarts (finding 2).
- **.3:** path.conf differs from E00's only by the added `event_folder: /srv/magvault/event_folder`. Every other line and comment is the same, and the file is still 0644 `magvault:magvault`.
- **.4:** my two TUIs quit (EXIT 0), and the old `p5tui` session was quit with `q`. No `magvault ui` process is left on serval.

### E03 (`ev/e03-*.txt`)

- **.1, 08:17:09:** serve stopped (inactive). As `magvault-producer`, with umask 007, I wrote `d81975c2-1aa9-4a7f-838c-521c02d874e9.tmp` in `.producer/`, then renamed it to `.req` (0660, `magvault-producer:magvault-producer`):

  ```
  format: magvault-request/1
  request_id: d81975c2-1aa9-4a7f-838c-521c02d874e9
  action: location-add
  name: P8a-Waits
  ```

- **.2, 08:17:17, `systemctl start magvault-serve`:** active, pid 1834133, NRestarts 0, health ok. The log:

  ```
  08:17:17 WARN  system  cannot give /srv/magvault/event_folder/events the group of /srv/magvault/events: Operation not permitted (os error 1); its accounts cannot use it until it has
  08:17:17 INFO  lists   location-add by magvault-producer: location P8a-Waits added
  08:17:17 INFO  system  1 request(s) left in the old request folders applied
  08:17:18 INFO  system  /srv/magvault/mags/.incoming/.results moved to /srv/magvault/event_folder/answers
  08:17:23 INFO  system  /srv/magvault/mags/.incoming/.producer-results moved to /srv/magvault/event_folder/answers/producer
  08:17:23 INFO  system  /srv/magvault/mags/.incoming/.admin moved to /srv/magvault/event_folder/inbox/admin
  08:17:23 INFO  system  /srv/magvault/mags/.incoming/.producer moved to /srv/magvault/event_folder/inbox/producer
  08:17:25 INFO  system  /srv/magvault/events moved to /srv/magvault/event_folder/events
  08:17:25 INFO  events  the line events: /srv/magvault/events in path.conf is not used: the events are in /srv/magvault/event_folder/events
  08:17:26 INFO  system  serve started (client commits)
  ```

  There is no `not moved whole`, but there is one `cannot give … the group` (finding 1).
- **.3:**
  - `answers/producer/d81975c2-….result` (640 `magvault:magvault-producer`): `status: ok`, `message: location P8a-Waits added`.
  - `magvault locations` lists `P8a-Waits in use`.
  - `locations retire P8a-Waits --yes` at 08:17:59; its answer is in `answers/admin/`. It is now `retired`.
- **.4, against the SOP table:**

  | Folder | SOP | serval | |
  |---|---|---|---|
  | `event_folder/` | 0755, serve's | 755 magvault:magvault | ok |
  | `events/` | 2750 magvault-scripts | 2750 **magvault:magvault** | finding 1 |
  | `inbox/` | 0751 serve's | 751 magvault:magvault | ok |
  | `inbox/admin/` | 0700 serve's | 700 magvault:magvault | ok |
  | `inbox/producer/` | 3770 magvault-producer | 3770 magvault:magvault-producer | ok |
  | `inbox/<label>/` (6, one per `.clients/<label>`) | 2770 magvault-spool | 2770 magvault:magvault-spool | ok |
  | `answers/` | 2751 magvault-spool | 2751 magvault:magvault-spool | ok |
  | `answers/producer/` | 2750 magvault-producer | 2750 magvault:magvault-producer | ok |
  | `answers/admin/` | 2750, serve's own | 2750 **magvault:magvault-producer** | finding 3 |
  | `answers/<label>/` | 2750 as `answers/` | 2750 magvault-spool (magvault-client 2755, as before) | ok |

- **.5, counts in the new places, the same as in E00:**
  - `answers/`: 8 top-level files, `claude-vm` 21, `magvault-client` 1, `rafiki` 1, `serihopper` 2;
  - `answers/producer`: 193 (191 + the waiting request's answer + 1 written since);
  - `events/`: 109;
  - `inbox/admin` and `inbox/producer`: only the new `seq`.

  `.results` is a link to `event_folder/answers`, and `/srv/magvault/events` is a link to `event_folder/events`. `.admin`, `.producer` and `.producer-results` are gone. `.clients/` keeps its folders, `claude-vm/library/b7b71885-….req` and `magvault-client/library/seq`. Every moved file got a new mtime of 08:17:18–25 (finding 4).

### E04 (`ev/e04-*.txt`, `cap-e04-*`)

- **.1, 08:18:58:**
  - `status`: server ready. `mags`, `projects` (the server's again), `locations` and `projects.cache` are refilled.
  - **The old line by hand,** as `magvaultclient`: `ping` gives "magvault-gate ok claude-vm / serve alive"; `projects` the list; `role` "operator". This holds for both forms, rc 0.
- **.2:**
  - **Card:** `Sony-NEX-VG20.img` (sha256 `3dbac7e3…`), loop0p1 exfat ro.
  - **Ingest:** `magvault ingest <card> --project ServalTest --location Lake-Natron --no-sync --yes --force` made `20110501_Lake-Natron_VG20_video_f8e1d14f-…`, rc 0. Then `magvault sync` reported "1 synced, 0 failed", rc 0, and `status`: `pending none`.
  - **On serval:**
    - 08:20:31 `committed from client claude-vm · 97.6 MB · 12 files, 2 clips`;
    - event 64 mag-committed; 320p job done;
    - event 65 proxies-done.
  - **Answer:** `answers/claude-vm/20110501_Lake-Natron_VG20_video_f8e1d14f-….result` is `committed`. The mag is `2011_05_01_ServalTest_VG20_Mag14`.
  - **Expected WARNs:** forced re-ingest; frame rate 50/25i vs 25.
- **.3:**
  - `magvault jobcard` says `this key: operator (the Job card is read-only)`.
  - `jobcard ServalTest --require-fps 50` gives `error: the key claude-vm is not a producer key; the Job card is read-only for it`, rc 1.
  - **Log:** `WARN client claude-vm Job card by client key claude-vm refused …`. ServalTest still requires 25 fps.
- **.4, the client TUI:**
  - The header reads `● server ready` (the plan says `server running`; finding 8).
  - `y` sync says "Nothing to sync: no mag is waiting for the server."
  - The Job card shows ServalTest at 25 fps, `This key: read-only`.

### E05 (`ev/e05.txt`, `cap-e05-*`)

- The producer TUI header reads `server running` at both sizes.
- In the Project manager, `n` opened the new-project popup: `P8a-Inbox`, 25 fps, Enter. 08:22:57: "real project P8a-Inbox created (requires 25 fps)".
- `c`, `y` at 08:23:38: "P8a-Inbox closed (hidden from ingest)".
- Both answers are in `answers/producer/` with `status: ok`, project `d18ba077-…`.

### E06 (`ev/e06-*.txt`)

- **.1:** `encoder pause` gives `encoder queue paused`, and `encoder status` shows `PAUSED`. `encoder resume` gives `running`. Both answers are in `answers/admin/` with `status: ok`.
- **.2, each refused with `Permission denied`, rc ≠ 0:**
  - as magvault-producer: `touch inbox/admin/e06-probe`; `mv inbox/admin inbox/admin-x`; `mkdir inbox/e06-probe`;
  - as magvaultclient: `touch` in `inbox/admin/`, in `inbox/producer/` and in `answers/`.

  `find` shows nothing left.
- **Extra read checks:**
  - `magvault-producer` **can** read an admin answer (finding 3);
  - `magvaultclient` cannot list `answers/producer/`.

### E07 (`ev/e07.txt`)

- `event_folder/events/` has `…00000064-mag-committed.txt` (`seq: 64`, mag f8e1d14f, `by: ubuntu@claude-vm`) and `…00000065-proxies-done.txt` (`seq: 65`). They follow 63, the last before the move.
- The same files are seen through `/srv/magvault/events`, a link.
- But the one member of `magvault-scripts` (`llmtest`) gets `Permission denied` on the folder (finding 1).

### E08 (`ev/e08.txt`)

- `magvault authorized-keys magvaultclient` prints 4 lines. Each is `restrict,command="/usr/local/bin/magvault --config /home/magvault/config gate --spool /srv/magvault/mags/.incoming/.clients --results /srv/magvault/event_folder/answers --client <label>" ssh-ed25519 <key cut> magvault:<label>`.
- Compared with E00, only `--results` differs.
- The sshd files and `authorized_keys` keep their sha256s and mtimes.

### E09 (`ev/e09.txt`)

- 08:25:07 restart: active, pid 1839014. The log has 0 `moved to` and 0 `left in the old`, and still says the `events:` line is not used.
- The `cannot give … the group` WARN is not logged again, though the group is still wrong.
- The client gave the same answers as in E04.1, now with VG20 Mag14.

### E10 (`ev/e10.txt`, `cap-e10-*`)

- Library, VG20 Mag11 (on no export), `e`, `P8a-Ace` at 08:26:00.
- **Log:** copying 08:26:02; `copied and checked (12 file(s), 97563602 bytes)` 08:26:05; events 66 and 67.
- Both TUIs showed `done` by themselves.
- **`MP_ROOT/100PNV01/M2U00001.MPG`:** 640 `magvault:magvault`. Its ACL is `group:magvault-bins:r--` and `mask::r--`, with `user:magvaultclient:r-x #effective:r--`. All 17 files have `group:magvault-bins:r--`, and none has an `x` bit.

### E11 (`ev/e11.txt`, 08:26:55)

- **Build and database:** 1c9fc63, schema 12, integrity ok. 20 mags (+VG20 Mag14), 9 projects (+P8a-Inbox, closed), 42 clips, 25 jobs, and 6 exports (+P8a-Ace).
- **Settings:** `magvault settings` gives `event_folder /srv/magvault/event_folder ok`. serval stays on the event folder.
- **serve:** pid 1839014, NRestarts 0. The binary and /proc sha256 is `6305fc74…`. Health ok.
- **zmag-02:** ONLINE, mounted, mirror of ZC20L911 and 314AKTRKFWCC, 3 copies, auto-backup off, no snapshots.
- **Unchanged since E00:** sudoers.d, sshd, `authorized_keys`, and the `id` lines.
- **Log since 08:13:00:** 0 ERROR. The WARNs are the steps' own (committer down in E02.2; the group in E03.2; forced re-ingest; frame rate ×2; Job card refused).
- **dmesg:** 90 new lines (88 audit, 2 kauditd), with no SATA or amdgpu line.
- **Folders:** the new-place record is as in E03.4, plus what was written since.

## Screen review (§11)

- **`cap-e01-settings-*` (both sizes):** the right pane's last line `Enter edit · Esc dashboard (asks if unsave…` is cut (finding 7).
- **`cap-e02-typed*`:** the help says each value is checked as it is typed, but the row stays `· not set` until Enter (finding 5).
- **`cap-e02-save`:** `event_folder:  →` shows an empty old value (finding 6).
- **`cap-e04-client-dash-150x42`:** the Local media pane cuts `kept (one backup` and `10.7 GB f` (finding 8).
- **`cap-e04-client-jobcard-120x36`:** the wrapped `the project.` loses its indent and touches the border. The key line shows `e change (producer key)` to an operator key (finding 8).
- **`cap-e04-client-*`:** the header says `● server ready`, while the plan (and the server TUI) say `server running` (finding 8).
- **No problems found elsewhere:** no overlaps, no wrong colours (text captures only), no preselected destructive choice. The close popup's default is cancel (`Esc / n cancels`).

## Findings

1. **The move takes the group `magvault-scripts` off the events.** serve runs as `magvault`, which is not in `magvault-scripts`.
   - The `chgrp` of the new `events/` fails (EPERM, the WARN in E03.2).
   - The 109 event files are copied by a new write, so they come out `magvault:magvault`, not `magvault:magvault-scripts`.
   - Scripts lose read access to old and new events (E07). The WARN is logged only once, at the first start.

   *Fix:* on the same file system, rename the events folder into place, which keeps its group, mode and mtimes. Otherwise, let the root helper set the group, or add `magvault` to `magvault-scripts` at install. Say in the SOP's "An older server" part to run `sudo chgrp magvault-scripts "$EF/events" "$EF/events"/*` when the WARN shows.
2. **The save moves the clients before serve does.** `magvault authorized-keys` reads `path.conf` at every SSH login. Right after the save it hands clients `--results <event_folder>/answers`, which is empty until the restart.
   - For the minutes between, clients see "committer down" and replace their project and requirement caches with empty lists (E02.2).
   - A sync in that window would not commit.

   *Fix:* print the new `--results` only once serve uses the event folder (e.g. once `<event_folder>/answers/serve.alive` is there), or keep the old path until then. At the least, say in the save's answer and the SOP: "clients cannot commit until serve is restarted".
3. **`answers/admin/` takes the group `magvault-producer`, from the old shared `.producer-results`.** Producers can read every admin answer. The SOP table gives serve's own group.
   - *Fix:* make `answers/admin/` with serve's own group (no `like` folder), or change the SOP.
4. **The move gives every answer and event file a new mtime.** The files were rewritten at 08:17:18–25, so "newest first" lists no longer follow when the files were written.
   - *Fix:* keep the mtime (`set_times`) after the copy, or rename where on the same file system.
5. **Settings checks a value on Enter, not as it is typed.** The row says `· not set` while `/srv/magvault/event_folder` is typed. The help says "Each value is checked as it is typed".
   - *Fix:* check on each key, or change the help to "when Enter keeps it".
6. **The save message shows an empty old value:** `event_folder:  → /srv/magvault/event_folder`.
   - *Fix:* `event_folder: (not set) → …`.
7. **Settings: the right pane's key hint is cut at both sizes** (`… (asks if unsave…`).
   - *Fix:* shorten it ("Esc dashboard") or wrap it; the whole hint is in F1.
8. **Client TUI wording and cuts:**
   - The header says `● server ready`, while the server TUI and the plan say `server running`.
   - The Local media pane is cut at 150x42.
   - The Job card's wrapped line touches the border at 120x36.
   - `e change (producer key)` is shown to an operator key.

   *Fix:* use one word for the server state (or fix the plan), wrap the Local media lines, keep the indent on wrapped Job card lines, and show `e` only to a producer key.

## sha256

| What | sha256 |
|---|---|
| magvault 1c9fc63 (build, /usr/local/bin, /proc, client) | `6305fc743508bef22141e5883db914537438492d20d07d904848bb8f50218ecc` |
| magvault-helper (unchanged) | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| old magvault d0e4037 (backup) | `992fcf4d8ef328063e9450ff72be7536b518efae83c3f6446b20a3630b4d4c7f` |
| magvault.sqlite before (backup, schema 12) | `31abd9df6232abea7d520964110cd7805793b0cf6b55cec479fab15e913d737a` |
| path.conf before | `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae` |
| sshd_config (unchanged) | `f5f0b40412fd9a84b787d967efbcb576728d398e8d40d0d32c825004a04a4999` |
| sshd_config.d/60-magvault-keys.conf (unchanged) | `ec77b2e5f4d5a07c2442f5a887717905d3b4966a49307b49f586e740fadd1dfb` |
| ~magvaultclient/.ssh/authorized_keys (unchanged) | `783f5983a3a20cea9c5faf07e5c4c4a7ff8d407860442367ad0ed509d2598774` |
| Sony-NEX-VG20.img (read only) | `3dbac7e368c37bf609e1377c78b53b86f6f85fbb649c8127ff453b00a227a1d3` |

**Backup:** `/home/magvault/backup-20261223-pre1c9fc63/` on serval.

## What stays on serval

- **path.conf:** `event_folder: /srv/magvault/event_folder`. serve uses `/srv/magvault/event_folder/`, with the links `mags/.incoming/.results` and `/srv/magvault/events`.
- **events/ group:** `/srv/magvault/event_folder/events/` and its files are `magvault:magvault` (finding 1). Not repaired.
- **The new mag** `2011_05_01_ServalTest_VG20_Mag14` (f8e1d14f), a second ingest of VG20's files.
- **The project P8a-Inbox,** closed.
- **The location P8a-Waits,** retired.
- **The export P8a-Ace** (VG20 Mag11).
- **Events** 64–67; jobs +1 (the 320p job of Mag14).
- **The old `p5tui` screen is no longer running.**
- **On claude_vm:** the new mag is in local staging, kept (one backup).

## Secret search

- **What was searched:** this report and every file in the assets folder.
- **Patterns:** `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` (an ed25519 public key body), and `passw(or)?d *[:=] *<value>`.
- **Result:** no matches, except the pattern list in this section. Every printed key line has `<key cut>` for its key.
- **Not checked:** the test machine holds no copy of any real password, so a `grep -F -f <passwords>` was not possible. No password was typed in this run.
