# Phase 8a library test on serval — cc1fcdf, 2026-12-22

Plan: [plans/phase8a-library-serval-20261223.md](plans/phase8a-library-serval-20261223.md).
Commit under test: `cc1fcdf157e53986866f3fb61192d853c5a232fc` (head of `main`, includes 8b955bb). Before: 1d2da64.
Hosts: serval (server, admin `magvault`, producer account) and claude_vm (client, `magvaultclient` over the key `magvault_claude_vm`).
Run: 2026-12-22, 18:18–18:45 UTC. Captures and evidence: [assets/phase8a-library-serval-cc1fcdf-20261222/](assets/phase8a-library-serval-cc1fcdf-20261222/index.md).

## Status

**PASS with findings.** Nothing blocked the run.

- Non-blocking FAILs (as written in the plan): **L04.1** (the Library's Details does not move from `queued` to copying and done by itself; it changes only on `r`), and **L07.1** (after `c`, Details and `mags show` still show one project, not both).
- SKIPPED:
  - the cold-mag parts of L02.3 and L05.2–L05.3. A cold mag needs eviction, eviction needs copies on two zmags, and serval has only zmag-02;
  - L03.2's logged-word search, because nothing on serval is logged (0 tags, descriptions or ratings), and the plan adds no logging data.
- 12 findings below. Most are screen wording or text cut at 120x36.

## Rules kept

- **Out of bounds:** wildraid's drives, zmag, the OS disks, orphan mag folders, zmag-02's pre-wipe folders, sshd, authorized_keys, WireGuard, multipath, elever, dora and the production hosts were all left alone.
  - No `zpool` command of any kind was run, and no `zfs` was typed by hand.
  - `/etc/sudoers.d/` was only recorded, and it is the same at L00 and L11: README llm_runner llm_runner_reset llm_runner_setup magvault-zmag serval-test-nopasswd zfs.
  - The `""` folder stays. No card image was mounted.
- **zmag-02:** still imported, ONLINE and mounted, with 3 copies, auto-backup off, and no snapshot (the snapshots view says "no snapshots", `cap-l11-snapshots-150x42`).
- **Deleting:** the only file deleted was `bins/P8a-One/<FX6 Mag03 folder>/XDROOT/Clip/PDTV-FX6_3986.MXF`, in L06 as the plan says; the re-export put it back (the sha256 matches the manifest). The re-adds replaced their own `.exporting-<mag folder>` folders. The old clip-list export `bins/P5-close/` (exportcard.txt and exportcard.txt.backup, card `magvault-exportcard/1`) was recorded and left as it was.
- **Groups and packages:** the only change was `sudo groupadd magvault-bins` (gid 1005), as serval, in L10.2. No packages were installed. `setfacl`/`getfacl` were already there. No Samba.
- **Sudo:** no step asked for the magvault sudo password, so Esc was never needed.
- **Secrets:** no password was typed, logged or written anywhere. See "Secret search".

### Slips

- In L10.1 a scratch file `/tmp/.l10a` was created on serval to hold one command's output, and removed in the same command. Nothing is left.
- Two files from earlier runs are still in serval's `/tmp`: `/tmp/magvault-f03-1.sh` and `/tmp/magvault-g00.sh`. This run did not make them and left them in place.
- L02.5's first attempt: Esc after `e` closed the Library, so the next keys went to the dashboard. Nothing was sent, and no log line was written. Redone one key at a time.
- L04's bins watcher stopped at 18:32:06, before the copy finished. It saw `.exporting-P8a-One` (18:31:53–18:32:06) but not the rename to `P8a-One`. The rename was checked afterwards (`ev/l04-files.txt`), and later steps polled to the end (`l05-bins-poll.txt`, `l06-poll.txt`).

### Deviations

- **L07.3:** the mag was moved to Unassigned and back, not to P-Sync: `m` and `c` offer only open real projects and Unassigned (temps are not offered).
- **L07.4:** no closed project existed, so the producer made a real project **P8a-Closed** (`7e8b6969-a65b-49a4-8797-97d3913be655`, notes "made by the 8a test (L07.4)") and closed it. It stays.
- **L05:** the project export was named `P-Close`, after the project.
- Only the warm parts of L02.3 and L05 were run (see SKIPPED).

## Steps

| Step | Result | Notes |
|---|---|---|
| L00 before | PASS | backup made; 19 mags (all warm), 7 projects, 40 clips, 24 jobs; no magvault-bins group; bins and mags on the same pool |
| L01 install | PASS | build rc 0; same sha256 on both hosts and in /proc; schema 10 → 11 logged once; `exports` empty; old P5-close untouched |
| L02.1 projects pane | PASS | Unassigned, then open projects; closed last |
| L02.2 mag lines | PASS | finding 7 (rate order) |
| L02.3 mag details | PASS (warm) / SKIPPED (cold) | sizes and counts match manifests; finding 6 |
| L02.4 producer panes | PASS | Projects / Mags / Clips / Details, no Player |
| L02.5 producer keys | PASS | refused, nothing logged; finding 4 |
| L03.1 search | PASS | finding 3 |
| L03.2 words | PASS (both-words rule) / SKIPPED (logged word) | finding 5 |
| L03.3 CLI search | PASS | client refused, rc 1 |
| L04 export one mag | PASS, but **L04.1 FAIL as written** | copy right, files and sha256 match; Details stays `queued` (finding 1) |
| L05 export a project | PASS (warm) / SKIPPED (cold, .2–.3) | hidden until done |
| L06 re-export | PASS with notes | file restored; no-op re-add works (finding 10) |
| L07.1 `c` | PASS, but **FAIL as written** on the display | card lists both projects; screens show one (finding 2) |
| L07.2 `u` | PASS | |
| L07.3 `m` | PASS | via Unassigned (deviation) |
| L07.4 CLI | PASS | refusals worded well |
| L07.5 `z` | PASS | popup only, Esc |
| L08 client can't export | PASS | refused; forged request ignored |
| L09 Export bins screen | PASS | |
| L10 bins grant | PASS | finding 9 |
| L11 end state | PASS | |

## Evidence

### L00 — before (`ev/l00.txt`, 18:18:15)

- **Backup:** `/home/magvault/backup-20261222-precc1fcdf/`, holding magvault.sqlite (schema 10), the old magvault (1d2da64) and magvault-helper.
- **Database:** 19 mags, all warm; 7 projects; 40 clips; 24 jobs.
- **Exports:** one old clip-list folder, `bins/P5-close/`, with a `magvault-exportcard/1` card.
- **ACL:** bins has `user:magvaultclient:r-x`.
- **zmag-02:** ONLINE with 3 copies (P-Close Mag01, A7III Mag04, Mag13); auto-backup off.
- **Group:** `getent group magvault-bins` gives rc 2, so the group is not there yet. setfacl and getfacl are present.
- **Storage:** bins and mags are both on wildraid, so an export can be a block clone.
- **dmesg:** 0 error lines; the last line is [343007.839405].

### L01 — install (`ev/l01-build.txt`, `ev/l01.txt`, `ev/l01-2.txt`)

- **Build:** 18:18:26–18:24:18, rc 0.
- **Binary:** `magvault 0.1.0 (cc1fcdf)` on both hosts. The sha256 `754092855…` is the same for the build, /usr/local/bin, `/proc/1582276/exe` and the client. The helper is unchanged.
- **Log:**
  - 18:24:24 "database upgraded: schema 10 → 11", the only such line in all logs.
  - No ERROR.
  - The export worker writes no line when it starts; it logs only on a requeue or an error. See finding 12.
- **`exports`:** "no exports yet".
- **`bins`:** `P5-close  —  no card  exportcard.txt cannot be read` (finding 8). Its two files keep their sha256s.

### L02 — browse

- **ServalTest mags:** two lines per mag, e.g. `25i, 50 fps · 0/2 logged`. FX6 Mag08 shows `fps ? · 0/0 logged`.
- **Mag05:** 97.6 MB in 12 files; its manifest has 12 files and 97563602 bytes.
- **FX6 Mag03:** 726.3 MB in 12 files; its manifest has 12 files and 726317214 bytes (`ev/l02-manifest.txt`).
- **`d`:** adds the line `mag <uuid>`, which is cut at 120x36 (finding 6).
- **Producer:** has the panes Projects / Mags / Clips (read-only) / Details. Each of `e E m c u z` shows "exports and sorting are the admin's (magvault): this account browses". The note is cut at both sizes (finding 4), and no log line was written.

### L03 — search (`ev/l03.txt`)

- **`serengeti`:** `2 Search` lists 4 mags: FX6 Mag08 0/0, A7III Mag13 1/1, FS7 Mag09 3/3 and FX6 Mag03 2/2. Enter on Mag13 opens it in ServalTest.
- **`serengeti fx6`:** gives only Mag08 and Mag03.
- **`zebra`:** "nothing logged matches every word".
- **CLI on serval:** `mags search` gives the same mags and counts. `zebra` → `no mags match "zebra" (words ANDed …)`.
- **Client:** `mags search x` → "error: the search runs on the server…", rc 1.

### L04 — `e` on FX6 Mag03 → P8a-One (`ev/l04-*.txt`)

- **Name popup:** offered `2026_11_27_ServalTest_FX6_Mag03`; the export was named P8a-One.
- **Log:**
  - 18:31:53 export-create;
  - 18:31:55 export-add, export-started (event 48), copying;
  - 18:32:11 "copied and checked" (12 files, 726317214 bytes), complete;
  - event 49 export-done, `mags: 1`. The copy took 16 s.
- **Folder:** `.exporting-P8a-One` while building, then renamed to `P8a-One`.
- **Files:** the same 12 as the source, with no `.magvault`. The sha256s of PDTV-FX6_3985.MXF, PDTV-FX6_3986.MXF and the LUT match the source and the manifest.
- **Modes:** files 0640 and directories 0770, owned magvault:magvault, with the source's mtimes. exportcard.txt is 0644 (finding 11).
- **df:** bins Used went from 1 MB to 487.6 MB, but the pool's available space fell by only 1 MiB, so the copy was a block clone.
- **L04.1 FAIL as written:** Details showed `queued` right after Enter and was still `queued` 45 s after the export was done with no key pressed (`cap-l04-later-nokey`). It showed `done` only after `r` (`cap-l04-done`).

### L05 — `E` on project P-Close → `P-Close` (`ev/l05.txt`, `ev/l05-bins-poll.txt`)

- **Timeline:** created 18:34:17; copied 18:34:21–24 (97563602 bytes); event 51, `mags: 1`.
- **While copying:** `magvault bins` showed `warm/copying · hidden until every mag is in`, and the folder was `.exporting-P-Close` until the export was done.
- **TUI:** stayed `queued` until `r`, as in L04.
- **Hidden line not captured:** the "(hidden: being built)" line on the Export bins screen was not captured, because the copies finished in seconds. The CLI line above shows the same state.

### L06 — re-export (`ev/l06.txt`)

1. At 18:35:17 the file `PDTV-FX6_3986.MXF` was deleted from P8a-One.
2. `e` again: the popup lists "This project's exports … P8a-One".
   - 18:35:36 "added again", event 52.
   - `.exporting-<mag folder>` was built beside the old folder, then replaced it.
   - 18:36:06 "copied and checked"; event 53 export-done.
   - The file is back (sha256 `2112a007…`, the manifest's value), and the file lists match.
3. `e` once more, with nothing changed:
   - 18:36:27 added again, event 54;
   - 18:36:32 "copying … into P8a-One";
   - 18:36:47 "already there and checked" (15 s);
   - event 55 export-done. See finding 10.

### L07 — test mag FS7 Mag07, 9a129a62 (`ev/l07-*.txt`)

- **.1 `c`:**
  - The popup lists only Unassigned ("open real projects and Unassigned; temps are approved or merged in the Project manager").
  - Filter `z` gives "no open project matches"; `un` gives Unassigned.
  - The question reads "Copy … to Unassigned? It stays in ServalTest and also joins Unassigned."
  - 18:38:04: "copied to Unassigned (mag 1 there)". The card's `# projects` lists both projects, and a backup is in `.magvault/`.
  - **FAIL as written:** Details and `mags show` list one project only (finding 2).
- **.2 `u`** in Unassigned:
  - The question says "It is on 0 of this project's exports".
  - 18:38:43: "removed from Unassigned (in 1 other project(s))". The card lists ServalTest only again.
- **.3 `m`:** to Unassigned at 18:39:21, then back to ServalTest at 18:39:50 ("mag 7 there"). The requirements WARN is expected.
- **.4 CLI:**
  - `mags copy … --into P8a-Closed` → "a closed project takes no mags (PLAN.md D3)".
  - `mags remove … --project ServalTest` → "back in Unassigned".
  - `remove --project Unassigned` → "a mag always has a project (move it with m)".
  - `move … --into ServalTest` → "mag 7 there".
- **.5 `z`** on ServalTest: "Send ServalTest (13 mag(s)) … zmag-02 1.9 TB free 2 of 13 here". Esc; nothing was copied.
- **End:** FS7 Mag07 is in ServalTest only, as Mag07.

### L08 — the client cannot export (`ev/l08.txt`)

- **Client `exports`:** "error: exports are the server admin's (PLAN.md D35)…", rc 1. `mags` and `mags show` work.
- **Forged request:** a request `b7b71885-62bd-41d0-b1e2-be70004642f7.req` (action export-create, name P8a-Stolen, project ServalTest) was uploaded with rsync over the client key at 18:41:14, rc 0.
- **Result on serval:**
  - No export or folder P8a-Stolen was made, and no log line was written.
  - The file sits unread in `/srv/magvault/mags/.incoming/.clients/claude-vm/library/`, and was left there.

### L09 — Export bins screen (`ev/l09.txt`)

- **List:** P-Close done, P8a-One done, and P5-close `no card` with "exportcard.txt cannot be read". `e` on P5-close → "P5-close has no readable export card: nothing to edit".
- **Enter on P8a-One:**
  - The card pane lists its mags as `done`.
  - The On disk pane lists the files. At 120x36 the folder is cut with "…" and the list ends "… 12 more", which is acceptable.
- **`e` on an export:** opens the Library on ServalTest.
- **CLI:** `bins`, `bins show P8a-One` and `bins show P-Close` match the screen.

### L10 — bins grant (`ev/l10.txt`)

- **.1 (18:42:58), before the group exists:** "the group magvault-bins is not there: `sudo groupadd magvault-bins`, then `magvault bins grant` again (docs/sop/samba-exports.md)". rc 0, and the ACL is unchanged.
- **.2:** `sudo groupadd magvault-bins` made gid 1005. `bins grant` then said "/srv/magvault/bins: the group magvault-bins may read and delete exports (ACL)". No log line.
- **.3:** bins has `group:magvault-bins:rwx` and `default:group:magvault-bins:rwx`. The existing exports P8a-One and P-Close did not get the group (finding 9).
- **.4:** `e` VG20 Mag05 (0a7e3094) → P8a-Acl, 18:43:17–25, events 56 and 57.
  - The export's folder and the mag folder inherit `group:magvault-bins:rwx`.
  - The file M2U00001.MPG has `group:magvault-bins:rwx #effective:r--`.
  - exportcard.txt is 0664, with the group's effective rw- (finding 11).
- **.5:** a second `grant` gives the same line and changes nothing.

### L11 — end state (`ev/l11.txt`, 18:44:29)

- **Database:** cc1fcdf, schema 11, integrity ok. 19 mags, 8 projects (+P8a-Closed), 40 clips, 24 jobs, and 3 exports: P-Close, P8a-Acl, P8a-One.
- **serve:** pid 1582276, NRestarts 0. The binary and /proc sha256 is `75409285…`. Health ok. path.conf is unchanged.
- **Log:** only the expected WARNs (2 requirements warnings, 2 refusals); no ERROR.
- **dmesg:** 148 new lines (146 audit, 2 kauditd); no SATA or amdgpu lines.
- **df:** bins Used 540 MB; the pool has 1927833190400 bytes available.
- **zmag-02:** as in L00, with no snapshot. sudoers.d is as in L00. The group magvault-bins stays.
- **claude_vm:** no TUI is left running, the tmux server is killed, and `losetup -a` is empty.

## Screen review (§11)

Captures at 150x42 and 120x36.

- **Layout:** fits at both sizes. The four panes are readable, and the popups are centred and not clipped.
- **Text cut at 120x36:**
  - the `mag <uuid>` line under `d` (finding 6);
  - the no-match search line (finding 5);
  - the producer's refusal note, which is cut at 150x42 too (finding 4).
- **Stale panes:**
  - Details keeps the export state until `r` (finding 1);
  - in search results, Clips and Details stay on the mag picked before the search (finding 3).
- **Wording:** the popups and refusals are clear: closed project, last project, temps not offered, D35. The exceptions are findings 8 and 10.

## Findings

1. **Library Details does not refresh the export state.** After `e`/`E` it stays `queued` until `r` (L04.1, L05). *Fix:* redraw Details when an `export-*` event arrives, or poll while a shown export is not done.
2. **After `c`, Details and `mags show` list one project.** The card lists both. *Fix:* show every project the mag belongs to (e.g. `projects: ServalTest (Mag07), Unassigned (Mag01)`).
3. **Search results: Clips and Details do not follow the cursor.** They stay on the mag selected before the search. *Fix:* point them at the highlighted result.
4. **The producer's refusal note is cut** at 150x42 ("…(magvaul…") and at 120x36 ("…admin'…"). The key line also shows e/E/m/c/u/z to the producer. *Fix:* shorten it ("admin only: you can browse") or wrap it, and hide those keys for producers.
5. **The no-match search line is cut** at 120x36 ("…every w"). *Fix:* shorten it ("no match for every word").
6. **The `d` id line is cut** at 120x36 (`bc44cf…`). *Fix:* wrap the id or put it on its own full-width line.
7. **Rate order is not fixed.** FS7 shows `50, 25i fps`, and `mags show` shows `50/25i`. *Fix:* sort rates the same way everywhere.
8. **`bins` says "exportcard.txt cannot be read"** when the file can be read but is an old `magvault-exportcard/1` card. *Fix:* say "old clip-list card (exportcard/1): not an export" or similar.
9. **`bins grant`:**
   - it does not cover exports made before it. P8a-One and P-Close have no group entry, so the group cannot delete them;
   - it returns rc 0 when the group is missing and nothing was done.

   *Fix:* apply the ACL to existing exports, or say that it skips them; return a non-zero rc when the group is missing.
10. **A no-op re-export logs "copying … into P8a-One"** and emits export-started and export-done events. *Fix:* log "checking" for mags already there, and leave out the events, or mark them as a check.
11. **exportcard.txt is 0644** (0664 under the group ACL), while files are 0640. *Fix:* write it 0640 like the rest, unless world-readable is meant; if so, document it.
12. **The export worker writes no start line**, but the plan expected one at L01. *Fix:* log one INFO line at start, or change the plan.

## sha256

| What | sha256 |
|---|---|
| magvault cc1fcdf (build, /usr/local/bin, /proc, client) | `75409285582dccb40c14caa56192e45432808c4bf6daa4e4e65adb9213edaf68` |
| magvault-helper (unchanged) | `156232619c0e128ebaa7a938aa09e1f4236b0401e42fe765d622925fcb292792` |
| old magvault 1d2da64 (backup) | `899c45daa5715b426513c51fe86790a745762a177fbaa5c90c16c119d749fdf7` |
| magvault.sqlite before (backup, schema 10) | `126bb9fcd3b363053f476e6be564caa93090459fe2bc6c394b2b067fd5bc0c0a` |
| /home/magvault/config/path.conf (unchanged) | `c72b6eb69e30174586f6da0eb737f672932486b485ea6de014334da3fe4376ae` |

**Backup:** `/home/magvault/backup-20261222-precc1fcdf/` on serval (magvault.sqlite, magvault, magvault-helper).

## What stays on serval

- **Exports:**
  - **P8a-One** — FX6 Mag03 (`bins/P8a-One/`);
  - **P-Close** — project P-Close (`bins/P-Close/`);
  - **P8a-Acl** — VG20 Mag05 (`bins/P8a-Acl/`).
- **Project P8a-Closed** (closed, empty).
- **Group magvault-bins** (gid 1005) and its ACL entries on `/srv/magvault/bins`.
- **The forged request** `/srv/magvault/mags/.incoming/.clients/claude-vm/library/b7b71885-62bd-41d0-b1e2-be70004642f7.req`.
- **The old `bins/P5-close/`**, untouched.
- **Events** 48–57, and the database at schema 11.

## Secret search

- **What was searched:** this report and every file in the assets folder.
- **Patterns:** `PRIVATE KEY`, `BEGIN OPENSSH`, `AAAAC3NzaC1lZDI1NTE5` (an ed25519 public key body), and `passw(or)?d *[:=] *<value>`.
- **Result:** no matches.
- **Not checked:** the test machine holds no copy of any real password, so a `grep -F -f <passwords>` was not possible. No password was typed in this run.
