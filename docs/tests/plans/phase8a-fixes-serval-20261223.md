# Test plan: the Phase 8a Library test's fixes on the test server

A short retest of the 12 findings of `docs/tests/phase8a-library-serval-cc1fcdf-20261222.md`
(on its branch), fixed in `04c3648` (findings 1–7) and `f736b28` (findings 8–12).

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `f736b28`). **Before:** `cc1fcdf`.
- **Report:** `docs/tests/phase8a-fixes-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-fixes-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase8a-library-serval-20261223.md`, "Out of bounds", all of it. No
`zpool` command of any kind, no `zfs` command typed by hand. Leave zmag-02 imported and
ONLINE, with no snapshot added.

**Deleting:** only the one file F09.2 names, inside an export this test or the last one
made. **Groups and packages:** none made, none installed; the group `magvault-bins` stays.
Samba is not set up.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## Steps

### F00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build,
`magvault exports`, `magvault bins`, `getfacl` of `<bins>`, `<bins>/P8a-One`, its mag folder
and one of its files, the same for `<bins>/P-Close`, the events folder's last file,
`ls -l /etc/sudoers.d/`, dmesg's SATA and amdgpu lines.

### F01 Build and install (finding 12)
Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the
same build on both. Restart serve. Record the sha256s (and `/proc/<serve pid>/exe`). The log
has `export worker started: 0 mag(s) waiting` once.

### F02 Details follows an export (finding 1)
Server TUI as `magvault`, Library, TestProject, a warm mag on no export yet (not FS7 Mag07),
`e`, name `P8a-Fix`. Touch no key after the answer. Details shows `P8a-Fix` going from
`queued` (or `copying`) to `done` by itself, within about 10 s of the copy ending. Capture
each state.

### F03 Every project of a mag (finding 2)
1. FS7 Mag07, `c` into Unassigned, `y`. Details: `projects  TestProject (Mag07)` and, on the next row, `Unassigned (Mag<n>)`. `magvault mags show <FS7 Mag07>`: `projects TestProject (<name>), Unassigned (<name>)`.
2. In Unassigned, `u`, `y`: back to TestProject only; Details says `project   TestProject (Mag07)`.

### F04 Search drives Clips and Details (finding 3)
`/`, a word two or more mags have (a location or camera word: `fx6`), Enter. On the first
mag found, Clips and Details show that mag; `↓`: both change to the next one; `↑`: back.
Capture each. Enter opens the highlighted one in its project.

### F05 The producer (finding 4)
Producer TUI as `magvault-producer`, Library, at 150x42 and 120x36. The keys line has no
`e/E`, `m`, `c`, `u`, `z`; the Details legend says `exports and sorting: admin only`. `e`:
the note `admin only: you can browse`, whole at both sizes.

### F06 Texts at 120x36 (findings 5, 6)
1. `/`, a word nothing has, Enter: `no match for every word`, whole.
2. `d` on a mag: `mag id`, then the whole id on the rows under it (broken after a `-`), at 120x36 and 150x42.

### F07 Rate order (finding 7)
FS7 Mag07: the Mags pane and Details say `25i, 50 fps` (slowest first); `magvault mags show`
says `rate     25i/50 fps`. A mag of one rate is unchanged.

### F08 The old card (finding 8)
`magvault bins` and Export bins: `P5-close` says `an old clip-list card (magvault-exportcard/1,
before D35): not an export`.

### F09 bins grant and the exports before it (findings 9, 11)
1. As `magvault`: `magvault bins grant`. Its lines: the bins folder, then `<n> export(s) already in the bins granted too`; rc 0. `getfacl` of `<bins>/P8a-One`, its mag folder and one file: the folders have `group:magvault-bins:rwx` and the default entry; the file `group:magvault-bins:r--`, effective `r--` (no `w`). The same for P-Close.
2. Delete one media file of P8a-Fix's mag folder **as `magvault`** (the owner). Library, that mag, `e`, `P8a-Fix`: copied again; `getfacl` of the new file has the group entry, effective `r--`.
3. `stat -c %a <bins>/P8a-Fix/exportcard.txt` and its backup: `640` (finding 11). A card written before this build keeps its mode until it is rewritten: record P8a-One's.
4. The error case (rc ≠ 0 when the group is missing) is not run: the group is not removed. Record it as SKIPPED.

### F10 A re-export that changes nothing (finding 10)
Library, P8a-One's mag, `e`, `P8a-One`. The log: `checking <folder> in P8a-One`, then
`… already there and checked`; no `copying` line. The events folder: no new
`export-started` or `export-done` file. Compare with F09.2, which wrote an `export-done`.

### F11 End state
1. Recorded as in F00. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. P8a-Fix stays; FS7 Mag07 is in TestProject only, as Mag07.
3. dmesg: no new SATA or amdgpu errors since F00. No ERROR in the log but those a step expected.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
