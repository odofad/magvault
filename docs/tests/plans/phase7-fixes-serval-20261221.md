# Test plan: the fixes after the Phase 7 test at 80f08bb, on the test server

A short retest of the fixes made for the findings of `docs/tests/phase7-names-serval-80f08bb-20261220.md` (findings 1–17), before Phase 7 step 7. It also records the folder layout of each real camera card image, for step 7's camera profiles.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first (testing guidelines §9, "Where hardware tests run").
- **Tester:** a Claude bot on the test client that runs and checks every step itself. No LLM runner.
- **Commit under test:** the head of `main` when the run starts. Record it. **Before:** `80f08bb` (as left by the last run).
- **Report:** `docs/tests/phase7-fixes-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (§10, §11).
- **Rules:** every rule in `docs/testing-guidelines.md` §9, §10 and §11, whether or not a step repeats it. No commits to `main` while the test is open: the report goes on its own branch.

## What is tested

| Finding | Fix | Steps |
|---|---|---|
| 1 | serve adds shipped short names to installed profiles; the server's names on every card | R02, R03, R04 |
| 2 | `bins show` names mags | R07 |
| 3, 4 | Encoder keeps `MagNN` and the status | R05 |
| 5, 6 | right pane frame rates and columns | R08 |
| 7 | `encoder new` / `encoder clips` / `reconcile` take a name | R06 |
| 8 | cut names give up the day first | R09 |
| 9 | Zmag snapshots name the mag | R09 |
| 10, 12 | Dashboard keys line and its own help | R10 |
| 11 | Project manager keys line at 120x36 | R08 |
| 13 | `z` says "accepted by serve" | R08 |
| 14 | Zmag help: 2 to 12 drives | R09 |
| 15 | Esc on a changed form asks | R08 |
| 16 | jobs of the same second run in order | R05 |
| 17 | merged temp shown as merged; mag count first; wrapped indent; ingest's profile line | R04, R08, R11 |

## Out of bounds

- wildraid and its drives, the old pool `zmag`, the OS disks, orphan mag folders
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard
- `/etc/multipath.conf`; do not flush mpatha
- sdm, sdo, the failing Seagate Z1Z91EMK (mpathb)
- The alpha server, test machine A and the production hosts. Work on the test client and the test server only.
- `/etc/sudoers.d/`: record what is there (R01), change nothing.
- No `zpool import`/`export`, `zfs destroy`, `zfs rollback` or `zfs receive -F` by hand. The only `zfs` command typed is R00's snapshot.
- Do not change a `path.conf` root or `magvault.conf`.
- The card images in `/home/ubuntu` are opened read-only (`losetup -r`, `mount -o ro`) and never written. The originals on the alpha server are not touched.

## Sudo

No step needs the `magvault` account's sudo password. A step that would need it (a magvault popup asking for the password) is **sudo: Wednesday**: do not answer the popup, press Esc, and list the step in the report as deferred to the sudo test on Wednesday 23 December. Setup commands use the test server's passwordless `sudo` as the brief says.

## Steps

### R00 Backup
Back up the binaries, the config, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Take the snapshot `wildraid/magvault/db@pre-<commit>`.

### R01 Start state
Record:
- the installed build (`magvault --version`) and `schema_version` (9)
- for each `*.cam` in the test server's cameras folder: whether it has a `short_name:` line
- the mags with their names (`magvault mags`), and two mag cards' `# projects` lines: `042abf48…` (the VG20 mag) and `113b8bfe…` (the A7 III mag), on the test server and in the test client's staging
- the encoder queue and whether it is paused, zmag-02's state and copies
- `ls -l /etc/sudoers.d/` (record only).

### R02 Build, install, and the short names
1. Build the commit; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client. Restart serve. Record the sha256s (both binaries, `/proc/<serve pid>/exe`, the client's).
2. serve's log has one INFO `profiles` line per shipped camera profile that had no `short_name:`, saying `camera profile <id> saved (short_name) by serve (shipped short name)`. Each of those files now has its `short_name:` (for example `sony-vg20.cam` has `short_name: VG20`), and nothing else in it changed (diff against the R00 backup).
3. A profile that had a `short_name:` already, and any profile that does not ship with Magvault, is unchanged.
4. Restart serve again: no new `profiles` line.

### R03 The server's names on every card
1. `magvault reconcile --all` rewrites the cards whose names changed (`projects`), each with its backup. Run it again: every mag `ok`.
2. The VG20 mag's server card now says `…_VG20_Mag06`, and the A7 III mag's says `…_A7III_Mag07`. The screens (Library, Logging) show the same names.
3. On the test client: `magvault sync`. `<config>/cameras.cache` starts with `format: magvault-cameras/2` and each line ends with the short name (`… | VG20`).
4. The staged cards of those two mags on the test client have the same `# projects` line as the test server's.

### R04 Real cards: layouts, and an ingest from an image
1. **Layouts.** For each image in `/home/ubuntu` (`Panasonic-AG-CX350.img`, `Sony-FDR-AX3.img`, `Sony-FX6-ACAE-E116.img`, `Sony-FX6-PMHOME.img`, `Sony-ILCE-7M3.img`, `Sony-NEX-VG20.img`, `Sony-PXW-FS5.img`, `Sony-PXW-FS7.img`): attach it read-only, mount it read-only, and save `find . -printf '%y %s %p\n' | sort -k3` into `docs/tests/assets/<report>/layouts/<image>.txt`. Names and sizes only, no file contents. Mount each one under a common scratch folder (`<scratch>/cards/<image name>/`) and save `magvault cards --details --scan-root <scratch>/cards` beside its listing (what Magvault detects: layout, camera guess, shoot day, clips; `--scan-root` treats each folder in it as a volume). Unmount and detach each one.
2. **Client ingest.** Mount `Sony-FX6-PMHOME.img` read-only. On the test client, ingest it into TestProject (`--camera sony-ilme-fx6`, the card's own shoot day, `--no-sync`). The staged card's `# projects` line ends `_FX6_MagNew`. `magvault sync`: the test server commits it, and its card and the staged card both end `_FX6_Mag<next number>`.
3. **Server ingest summary.** Copy `Sony-PXW-FS7.img` to `/tmp` on the test server, attach and mount it read-only there, and run `magvault ingest <mount> --project TestProject --camera sony-pxw-fs7` without `--yes`. The summary's proxy line is `proxy       320p job queued: default-320p-gpu (GPU), else default-320p` (with `encoder: gpu` in magvault.conf; with `cpu`, only the CPU profile). Answer yes; the mag is committed with one 320p job. Unmount, detach and delete the copy.
4. If an image does not mount, or Magvault does not detect it, record what it says and go on (a finding for step 7, not a FAIL here).

### R05 Encoder
1. Pause the queue. At 150x42 and 120x36: every job line keeps its status at the end (`· done …`, `· cancelled …`, `· prio …`), and the selected job's `Mag` line ends with `MagNN`.
2. **Same second.** In one shell line, make two ad-hoc jobs: `magvault encoder new <mag A> --profile hevc-hq; magvault encoder new <mag B> --profile hevc-hq` (two small test mags, by display name). `select id, created_at from encoder_jobs order by rowid desc limit 2`: if both have the same `created_at`, the list shows A's job above B's, and on resume A's starts first. If they fall in different seconds, run the line again (up to three times) and say so. Cancel both jobs once A has started, and resume the queue as it was in R01.

### R06 A mag by its name
1. `magvault encoder clips <display name>` lists the mag's clips.
2. `magvault encoder new <display name> --profile hevc-hq --file <one clip>` is accepted by serve; cancel the job.
3. `magvault reconcile <display name>` checks that mag (`ok`).
4. `magvault encoder --help`, `zmags --help`, `logging --help`, `mags --help`, `exports --help` and `reconcile --help` give display names in their examples.

### R07 `bins show`
`magvault bins show <an export>` lists each clip under its mag's display name, as the Export bins screen does.

### R08 Project manager
At 150x42 and 120x36, as `magvault`:
1. **Right pane.** Select TestProject: frame rates read as `25 fps`, `25/50 fps` or `25i/25/50…`, never `25/1`. Each column is cut with a space before the next; nothing runs together.
2. **Project list.** Each line reads `<name>  · <n> mag(s)  · requires …`; at 120x36 the count is whole.
3. **Merged temp.** Select P7-Temp (closed): its details say `Merged <time> into TestProject by magvault`, not "Approved". `magvault projects show P7-Temp` says the same.
4. **Keys line.** At 120x36 it ends `· z zmag · r · Esc · F1`; at 150x42 it is the full line with `z to a zmag`.
5. **Esc on a form.** `n`, type a name, Esc: "Discard changes?" appears. A key other than `y` goes back with the name kept; Esc then `y` closes it, nothing sent. `n` then Esc at once closes without a question.
6. **`z` status line.** Press `z` on TestProject with zmag-02 mounted (R04 made new mags that are not on it). If it fits, `y`: with three or more copies the status line reads `<n> accepted by serve; the last: …`; with one or two it gives serve's answer for each. The copies finish `complete`.

### R09 Zmag manager
1. With the project filter on all projects, the mag list shows names that differ between projects (TestProject's and P7-TempS's first mags no longer look the same): cut names start with the project, not the date.
2. `s` (snapshots), then `m` on a selected mag: "selected mag" and the title show its display name, not a folder prefix. View only: do not hold or destroy anything.
3. F1 help and the empty contents text say a new zmag takes 2 to 12 drives.

### R10 Dashboard
1. As `magvault` at 150x42 and 120x36: the keys line ends `F1 help · q quit` (the short line); as `magvault-producer` at 150x42, the full line with the five modules.
2. F1 on the Dashboard opens "Help · Dashboard", listing each module with its letter; not the Project manager's help.

### R11 Wrapped text keeps its indent
At 120x36: the Encoder's new-job question and Logging's "logging complete" question (start each, capture, cancel). A wrapped line goes on under the start of its first row, not at the popup's left edge.

### R12 Screen tour
Capture at 150x42 and 120x36 the states of `docs/screen-tour.md` for the Dashboard, Encoder, Project manager, Zmag manager (main, snapshots, help) and Export bins. Review every capture (§11).

### R13 End state
1. Leave the test mags (step 7 wipes them later). Cancel any job this run left queued; leave the queue as in R01; leave zmag-02 as in R01.
2. Record the end state as in R01, plus the new mags and the profile files changed in R02.
3. Write the report (§10): status line, rules kept, the PASS / FAIL / SKIPPED / deferred table, evidence per step, the screen review, numbered findings with a suggested fix, the sha256s, the backup location, and the layouts folder. Search the report and every capture for secrets before committing, and say so.

## Known gaps (not FAILs)
- serve's answers and log lines name mags by folder, not by display name.
- `magvault projects --all` on a client: not changed (finding 17 asked; unconfirmed).
- The Library's project list does not show Unassigned.
- New mag folders are still `YYYYMMDD_<uuid>`; location, camera and kind come with step 7.
