# Test plan: the Phase 8a fixes retest's fixes on the test server

A short retest of the 7 findings of `docs/tests/phase8a-fixes-serval-9bb3276-20261222.md`
(on its branch), fixed in `89ffc47` (findings 1–3), `76b79b1` (4, 5, 7) and `0e1e9c9` (6,
schema 12).

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `0e1e9c9`). **Before:** `9bb3276`.
- **Report:** `docs/tests/phase8a-fixes2-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-fixes2-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase8a-library-serval-20261223.md`, "Out of bounds", all of it. No
`zpool` command of any kind, no `zfs` command typed by hand. Leave zmag-02 imported and
ONLINE, with no snapshot added.

**Deleting:** only the one file G04.1 names, inside P8a-Fix. **Groups and packages:** none
made, none installed. Samba is not set up.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## Steps

### G00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build, the
schema version (11), `magvault exports`, `magvault bins`, and for each of P8a-One, P-Close,
P8a-Acl, P8a-Fix and P5-close: `getfacl` and `stat -c '%a %n'` of the export folder, one mag
folder and two files (a media file and `exportcard.txt`). Note which files are 0650 or 0654
now (the last build's `rX`). `ls -l /etc/sudoers.d/`, dmesg's SATA and amdgpu lines.

### G01 Build, install, schema 12
Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the
same build on both. Restart serve. Record the sha256s (and `/proc/<serve pid>/exe`). The log
has `database upgraded: schema 11 → 12` once and `export worker started: 0 mag(s) waiting`.
`magvault exports` lists the same exports and states as in G00.

### G02 bins grant mends the files (findings 1, 2)
1. As `magvault`: `magvault bins grant`; rc 0. Its lines: the bins folder; `4 export(s) already in the bins granted too` (or the number of exports there with a `/2` card); `P5-close: not an export (no export card Magvault reads), left as it is`.
2. The same `getfacl` and `stat` as in G00, for the same paths. Every file of the four exports: `group:magvault-bins:r--`, mask `r--`, mode `640`, no `x` for anyone. Their folders: `group:magvault-bins:rwx` and `default:group:magvault-bins:rwx`. P5-close's files and folders exactly as in G00 (the last build's entries stay; nothing new).
3. `magvault bins grant` once more: the same lines; `stat` and `getfacl` unchanged.

### G03 The old card's line (finding 3)
Export bins at 120x36 and 150x42, P5-close selected: the line `an old clip-list card
(magvault-exportcard/1, before D35): not an export` is whole (wrapped at 120x36).

### G04 Checking, then copying (finding 6)
1. Delete one media file of P8a-Fix's mag folder as `magvault`. Library, that mag, `e`, `P8a-Fix`: Details shows `checking`, then `copying`, then `done`, by itself (a state shorter than the 5 s refresh may not be seen: the log is the evidence). The log: `checking … in P8a-Fix`, then `copying … into P8a-Fix`, then `copied and checked`. The file is back; `stat` 640.
2. `e` once more, `P8a-Fix`, nothing changed: Details shows `checking`, then `done` (never `copying`); the log has no `copying` line; no new `export-started` or `export-done` file.
3. `exportcard.txt.backup` of P8a-Fix after step 2 names the mag `checking`.

### G05 A second TUI sees the export (finding 4)
Two server TUIs as `magvault` in tmux, both on the Library on TestProject, the same warm mag
selected (one on no export yet). In the first, `e`, `P8a-Two`. In the second, touch no key:
within about 10 s of each change its Details shows `P8a-Two` and its state, through to
`done`. Capture both panes.

### G06 A mag's projects (finding 5)
FS7 Mag07, `c` into Unassigned, `y`. Details: `projects  TestProject (Mag07)`, then
`Unassigned (…)`. `magvault mags show <FS7 Mag07>`: `projects TestProject (…), Unassigned (…)`,
in that order. In Unassigned, `u`, `y`: back to TestProject only.

### G07 A search that finds nothing (finding 7)
`/`, a word nothing has, Enter: `no match for every word`; Details says `no mag selected`;
Clips is empty. Esc: the project's mags, Clips and Details as before the search.

### G08 End state
1. Recorded as in G00. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. P8a-Fix and P8a-Two stay; FS7 Mag07 is in TestProject only, as Mag07.
3. dmesg: no new SATA or amdgpu errors since G00. No ERROR in the log but those a step expected.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
