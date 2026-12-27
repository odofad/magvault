# Test plan: the catalogue and sealed mags on the test server (D36, steps 1 and 2)

serve publishes a catalogue for other programs, and closes every mag folder to the upload
account. Its first start seals the mags already on the test server. The fixes of the event folder test
(`docs/tests/phase8a-eventfolder-serval-1c9fc63-20261223.md`, on its branch) are checked where
The test server still can: it is on the event folder already, so the move itself is not run again.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `e46e12f`). **Before:** `1c9fc63`.
- **Report:** `docs/tests/phase8a-readaccess1-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-readaccess1-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase8a-library-serval-20261223.md`, "Out of bounds", all of it. No
`zpool` command of any kind, no `zfs` command typed by hand. Leave zmag-02 imported and
ONLINE, with no snapshot added. The orphan mag folders are not touched.

**sshd stays as it is.** Do not change `sshd_config`, `sshd_config.d/` or
`~magvaultclient/.ssh/authorized_keys`.

**Mags:** no file in `mags/` is changed by hand. The writes of R03.4 must be refused. Each uses
a harmless form that changes no content if it is not.

**Deleting:** only the files a step made itself, where it says so. **Groups and packages:** none
made, none installed. The one change of a group is R01.3.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc (or give
an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## If sealing goes wrong

If a mag cannot be read after R02, or serve does not start, stop there. Do not repair or move
anything by hand: a folder `mags/.sealing-…` may hold a mag, and serve's next start finishes it.
Record the log and `sudo ls -la` of `mags/`, and report.

## Steps

### R00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record the build, the schema version (12), `path.conf`, `id` of `magvault`, `magvaultclient` and `magvault-producer`, `magvault mags`, `magvault projects --all`, `magvault exports`, the free space of `mags/`.
3. For every folder in `mags/`, hidden and orphan ones too: `stat -c '%a %U:%G %i %n'`. For every file below each: `find … -printf '%i %s %T@ %u:%g %m %P\n'`, sorted, into one file per mag. R02 compares with these.
4. `magvault reconcile --all`: record its output and exit code (the orphan folders are known).
5. Modes and groups two levels below `event_folder`. dmesg's SATA and amdgpu lines.

### R01 Build, install, the events' group
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build on both. Do not start the new serve yet. Record the sha256s.
2. Close every Magvault screen on the test server, then stop serve.
3. The repair the last test left open, as root: `chgrp -R magvault-scripts /srv/magvault/event_folder/events`. If the owner has done it already, only record it. Then `ls -ld` of the folder and two files; the folder is still setgid (2750). `llmtest` can read an event file.

### R02 The first start seals the mags
1. Start serve; record how long it takes until `serve.alive` is fresh. The log: one line `N mag folder(s) sealed: the upload account cannot reach them any more`. No `is not sealed`, no `has a second name`. N is the number of committed mags on the test server whose folder was not serve's own at R00.
2. Every committed mag folder: `750 magvault:magvault`. No `mags/.sealing-…` is left. The orphan folders have the owner, group, mode and inode of R00.
3. The files of every mag, compared with R00.3: the same inodes, sizes, times, owners and modes (nothing was copied or written). A `magcard.txt` that serve rewrote may differ; say which.
4. `magvault reconcile --all --verify-hashes`: the same findings as R00.4, no new one. (Record how long it takes.)
5. Restart serve: no `sealed` line, nothing changes.

### R03 The upload account is locked out
Pick one mag uploaded from the test client. `sudo -n -u magvaultclient` is allowed without a password on the test server; if it is not, SKIPPED.
1. As `magvaultclient`: `ls` of the mag folder, `stat` of a media file in it by its full path, reading that file (`head -c 1 … >/dev/null`): all `Permission denied`.
2. `stat` of the mag folder itself works (the gate asks whether a mag is there).
3. The test client: `magvault status`, `magvault mags`, `magvault mags show <that mag>`, `magvault projects`: answered as before.
4. As `magvaultclient`, each refused: `touch -c -a` on a media file; `chmod u+r` on it; `ln` of it into `.incoming/.clients/test-client/`; `mv` of the mag folder to a new name beside it. If one works, record it, undo it, and mark the step FAIL.
5. As `magvault-producer`: `magvault ui` and `magvault projects --all` work as before.

### R04 A new upload
1. Ingest one small test card on the test client (`--force` if it was ingested before) and sync: uploaded, verified, committed; the client marks it synced.
2. While it commits, or right after: the mag folder is `750 magvault:magvault`; the files in it belong to `magvaultclient`; the upload folder in `.clients/test-client/` is gone; no `.sealing-…` is left.
3. Its 320p proxies are made, and `mag-committed` and `proxies-done` appear in `events/` with the group `magvault-scripts`, readable by `llmtest`.
4. `magvault reconcile <the new mag> --verify-hashes` is clean.

### R05 An upload with a second name is refused
1. Ingest another small card on the test client with `--no-sync`. Do not sync it. On the test server, as `magvaultclient` (umask 007), copy that staged mag folder into `.incoming/.clients/test-client/` by hand (through `scp` to a temporary folder of the tester's, then `cp -r`), folders 2770 and files 0660. Make one hard link from a media file in it to `.incoming/.clients/test-client/second-name`. Then make `.incoming/.clients/test-client/.<folder>.ready` (an empty file).
2. serve refuses it: `answers/test-client/<folder>.result` says `has a second name (a hard link)`, the log has the ERROR, nothing is in `mags/`, no `.sealing-…` is left, the upload folder is gone.
3. Remove `second-name` and the temporary folder. Sync from the test client: the same mag is now committed as usual.

### R06 The export and a zmag copy of a sealed mag
1. Library, the mag of R03, `e`, a new export `P8a-Sealed`: `done`, every file checked.
2. Push the mag of R04 to zmag-02 (`z` in the Library, or `magvault zmags`), if that needs no sudo password: `complete`, verified. Else SKIPPED.
3. If a mag is cold with its copy on zmag-02 and no folder on the test server, ask for its pull (add it to `P8a-Sealed`): it comes back `750 magvault:magvault`. If there is none, SKIPPED: do not clear a mag to make one.

### R07 The catalogue
1. `event_folder/readers/` and `library/`: 2750, with `catalogue-1.sqlite` and `share.txt`, both 0640. `/run/magvault/share.txt` is there, 0644, and names the general catalogue. Each path in it exists.
2. Open both as another program does, with `python3`: `sqlite3.connect("file:<path>?mode=ro&immutable=1", uri=True)`. `meta` has `format` `magvault-catalogue/1`. Compare with the live database, read-only: the number of mags (without failed or arriving ones), projects (without merged ones), clips, files, exports, copies and locations. The display names are those of `magvault mags`. Every `proxies` row with `done` names a file that is there. `state` of each mag is what the Library shows.
3. The general one has no table `people`, `camera_operator` is empty in every row, and `grep -c` finds no name of `people.txt` in the file, except one that a clip's description holds (say which). The fuller one has the people.
4. **Following changes:** note `generation`. Add the location `P8a-Cat` (`magvault locations add P8a-Cat`): within 10 s `generation` is one higher in both files, the inode is new, and the location is listed. Retire it (`magvault locations retire P8a-Cat --yes`): once more, with `retired` 1. Change nothing for 60 s: `generation` and the inode stay.
5. **An open reader:** open the general one, make a change as in 4 (`magvault locations add P8a-Cat2`, later retired), and read again on the same connection: still the old content. Opened again: the new.
6. While an encode runs (R04), `generation` does not grow with its progress: at most a few steps, each with a real change. Record the numbers and times.
7. serve's log has no `readers` WARN. `/run/magvault/health` says nothing of the catalogue. As `magvaultclient` and as `llmtest`, both catalogues are `Permission denied`.

### R08 The event folder's fixes
1. `answers/admin/` is `700`. As `magvault-producer`, listing it is `Permission denied`; `magvault encoder pause` and `resume` as `magvault` are answered.
2. **Clients during a restart:** stop serve. On the test client `magvault status` says the committer is down, and `magvault projects` still lists the server's projects from its cache. Start serve.
3. Settings at 120x36 and 150x42: Enter on `event_folder`, type `x` at the end: the check changes while typing (`+ will be created`). Esc: the old value and `✓ exists`. The right pane's key hint is whole. Do not save.
4. Client TUI at both sizes: Local media is whole; in the Job card, the wrapped line keeps its indent, and `e change` is not on the key line (the test client's key is an operator key).

### R09 End state
1. Recorded as in R00.2 and R00.5. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. dmesg: no new SATA or amdgpu errors since R00. No ERROR in the log but those a step expected (R05).
3. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so. Leave the names of people out of the report.
