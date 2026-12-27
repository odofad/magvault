# Test plan: Phase 8a's first part on the test server (the basic Library and its exports)

The hardware test of PLAN.md D35's build steps 0–5 (step 6): whole-mag exports copied into
the bins and checked, the Library screen (browse, details, `e` / `E`, `/`, `m` / `c` / `u`
/ `z`), the client's Library gone and its queue closed, Export bins with an export being
built, and `magvault bins grant`. Built in `1041616`…`8b955bb`.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `8b955bb`). **Before:** the build on the test server now (the sudo test's).
- **Report:** `docs/tests/phase8a-library-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-library-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase5-close-fixes-serval-20261222.md`, "Out of bounds", all of it.
No `zpool` command of any kind, no `zfs` command typed by hand. Leave zmag-02 imported and
ONLINE, with no snapshot added.

**Deleting:** nothing is deleted on the test server but what this plan names: files and folders
under the bins folder that this test's exports made (L06, L07). The old clip-list export
folders in the bins (from before schema 11) are recorded and left; the owner clears them.

**Groups and packages:** L10 makes the group `magvault-bins` with `sudo groupadd` as
The test server, and only that. Install no package (if `setfacl` is missing, record it). Samba is
not set up in this test.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## Steps

### L00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build, the
schema version, `magvault projects --all`, `magvault mags`, `magvault exports`,
`magvault bins`, `ls -la <bins>` (the old clip-list exports: their names), `magvault zmags`,
`magvault zmags mags`, the events folder's last files, `ls -l /etc/sudoers.d/`,
`getent group magvault-bins`, `which setfacl getfacl`, the bins folder's filesystem
(`stat -f`, `findmnt -T <bins>`), dmesg's SATA and amdgpu lines.

### L01 Build, install, the schema upgrade
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build on both. Restart serve. Record the sha256s (and `/proc/<serve pid>/exe`).
2. The log has the upgrade `schema … → 11` once, and the start of the export worker's queue (no ERROR). `magvault exports` is empty (the clip-list exports' rows went with the upgrade). The old folders in the bins are still there, untouched.
3. `magvault bins`: the old folders are listed with their problem (a card the database does not know, or `/1` not read). Record the lines; nothing is changed.

### L02 The Library: browse and details
Server TUI as `magvault`, Library (`l`), at 150x42, then each state again at 120x36.
1. Projects: Unassigned first, then the open projects, then the closed ones.
2. A project with several mags (TestProject): each mag in two lines: name and state, then `<rates> fps · <logged>/<clips> logged`. A cold mag says `cold` (or `hot & cold`).
3. The Details pane for a warm mag and a cold one: state, camera, shoot day, location, kind, fps, clips (logged), size and files, `exports none`, the mag folder whole. Size and file count match the `# manifest` lines of the mag's `magcard.txt` (their count and the sum of their sizes). `d` adds the mag's id.
4. Clips are listed read-only; no Player and no export list pane remain.
5. As `magvault-producer` (the producer TUI), Library: browsing works; `e`, `E`, `m`, `c`, `u`, `z` each say they are the admin's and send nothing.

### L03 Search
1. `/`, type `serengeti` (or a location of a mag on the test server), Enter: the Mags pane is `2 Search`, the mags found, each with its project and `<n>/<m> clips`. Enter on one opens it in its project.
2. A logged word (a tag or description a clip on the test server has: find one with `magvault logging show <mag>`) together with a camera word (`fx6`, `a7iii`): only mags matching both. A word nothing has: `nothing logged matches every word`.
3. `magvault mags search <the same words>` prints the same mags and counts. On the test client, `magvault mags search x`: refused, the search runs on the server.

### L04 Export one warm mag (`e`)
1. TestProject, a warm mag of a few GB at most, `e`: the name popup offers the mag's name. Type `P8a-One`, Enter. serve answers; the Details pane lists `P8a-One` with `queued`, then `copying`, then `done`.
2. While it copies (if it is long enough to see): `ls -la <bins>` shows `.exporting-P8a-One/` and no `P8a-One/`; Export bins lists it dim with `(hidden: being built)`; `magvault bins` says `hidden until every mag is in`.
3. When done: `<bins>/P8a-One/<mag folder>/` exists, `.exporting-P8a-One` is gone. Every file is there (not `.magvault/`), and `sha256sum` of three media files matches `magvault mags show`'s source files (or the mag's ASC MHL). `stat`: files 0640, folders 0770, owner `magvault`; the files' times are the source's.
4. The log: `copying <folder> into P8a-One`, `… copied and checked (<n> file(s), <bytes> bytes)`, `P8a-One is complete: 1 mag(s), every file checked`. The events folder: `export-started` then `export-done` (with `mags: 1`).
5. Note the time the copy took and the mag's size. If `bins` and `mags` are on the same ZFS pool, record `df` of the pool before and after (a block clone takes almost no space); say which it was.

### L05 Export a project (`E`) with a cold mag
1. A project with a warm mag and a cold one (one on zmag-02; P-Close or the one the Zmag manager shows), `E`: the popup offers the project's name; accept it (or `P8a-Project`).
2. The warm mag is copied; the cold one is `pulling`; the Zmag manager's operations strip shows the cold pull for this export. The export stays hidden.
3. Let the Zmag manager pull it back (zmag-02 is imported: the pull runs on its own). Once the mag is online, the worker copies it; when both are `done` the export is shown (`<bins>/<name>/`, both mags inside) and `export-done` says `mags: 2`.
4. If the pull cannot run (zmag-02 not mounted, no room), record why and SKIP 3.

### L06 Exported again after a deletion
1. Delete one media file from `<bins>/P8a-One/<mag folder>/` (as `magvault`, the export's owner).
2. Library, the same mag, `e`, type `P8a-One` (its name adds to it): `added again`; the worker copies the mag again into `.exporting-<mag folder>` beside it, then replaces the old folder. The file is back, checked. `export-done` again.
3. `e` once more with nothing changed: `already there and checked` in the log, nothing copied (the time it took is seconds).

### L07 Sorting: `m`, `c`, `u`, `z`
On a test mag only (a mag of TestProject that is on no export of L04–L06).
1. `c`: the project popup lists open real projects and Unassigned, not TestProject, not the closed ones, not temps. Type to filter. Copy it to Unassigned: the question; `y`. Details and `magvault mags show` show it in both; its `magcard.txt` `# projects` lists both (a backup of the card before is in `.magvault/`).
2. `u` in Unassigned: the question says how many of Unassigned's exports it is on (0); `y`: it is only in TestProject again; the card follows.
3. `m` to another open project (P-Sync, or one made for the test), then `m` back to TestProject: it gets its old number back in TestProject (the display name is the one it had).
4. `magvault mags copy <mag> --into <a closed project>`: refused, `a closed project takes no mags`. `magvault mags remove <mag> --project TestProject` (its only project): `back in Unassigned`. `magvault mags remove <mag> --project Unassigned`: refused, `a mag always has a project`. Then `magvault mags move <mag> --project Unassigned --into TestProject`: its old number back.
5. `z` on TestProject: the Project manager's zmag popup opens (Esc without copying).

### L08 The client's Library queue is closed
On the test client, as the client key.
1. `magvault exports`: refused (the server admin's). `magvault mags`, `mags show <mag>`: work, read-only, through the gate.
2. On the test client, write a request file by hand: the text of an `export-create` request (`format: magvault-request/1`, `request_id: <a new UUID>`, `action: export-create`, `export: <another new UUID>`, `name: P8a-Stolen`, `project: <TestProject's UUID>`), in a file named `<request_id>.req`. Upload it into the key's spool through the gate, as the client's own rsync does: `rsync -e "ssh -i <the client key>" <file> magvaultclient@<test-server>:library/` (the gate's `rrsync -wo` puts it in `.clients/<label>/library/`). If the gate refuses the upload, record its answer: that is a PASS too.
3. On the test server: `magvault exports` has no `P8a-Stolen`; the bins have no `P8a-Stolen`; the log has no `export-create` from the key. The file stays in `.clients/<label>/library/`, unread. Record its path; leave it.

### L09 Export bins
1. Export bins at 150x42 and 120x36: P8a-One and the project export `done`; an export being built (if L05 left one hidden) dim with its card titled `(hidden: being built)`; the old clip-list folders with their problem.
2. Enter on P8a-One: its mags with `done`, the On disk pane with the mag folder and its files. `e` / `l`: the Library on its project.
3. `magvault bins`, `bins show P8a-One`: the same.

### L10 `magvault bins grant`
1. As `magvault`, before the group exists: `magvault bins grant` says to run `sudo groupadd magvault-bins`; nothing changes (`getfacl <bins>` if there is one, `ls -ld <bins>`).
2. As the test server: `sudo groupadd magvault-bins`. As `magvault`: `magvault bins grant` again. Record its line. If `setfacl` is missing it says so (record; SKIP 3–4). If the filesystem has no ACLs it says why.
3. With the ACL set: `getfacl <bins>` has `group:magvault-bins:rwx` and `default:group:magvault-bins:rwx`.
4. Export one more small mag (`e`, `P8a-Acl`): `getfacl` of its export folder, its mag folder and one file: the group entry inherited; on the file, its effective right is `r--` (mask from 0640); on the folders `rwx`.
5. Run `magvault bins grant` once more: the same line, nothing else changed.

### L11 End state
1. Recorded as in L00. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. The exports P8a-One, the project export and P8a-Acl stay, with their folders; the test mag of L07 is back in TestProject only, with its old number; the group `magvault-bins` stays.
3. dmesg: no new SATA or amdgpu errors since L00. No ERROR in the log but those a step expected.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
