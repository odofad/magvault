# Test plan: the event folder on the test server (D42, step 1)

The test server moves from the hidden request and answer folders under `mags/.incoming/` to the event
folder, as an older server does (`docs/sop/event-folder.md`). Commit `492fbe7`. One check is
left from the last test: the ACL of a newly copied export file (`b26e15e`).

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `492fbe7`). **Before:** `d0e4037`.
- **Report:** `docs/tests/phase8a-eventfolder-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-eventfolder-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase8a-library-serval-20261223.md`, "Out of bounds", all of it. No
`zpool` command of any kind, no `zfs` command typed by hand. Leave zmag-02 imported and
ONLINE, with no snapshot added.

**sshd stays as it is.** Do not change `sshd_config` or `~magvaultclient/.ssh/authorized_keys`.
That the old key line keeps working is part of the test.

**Deleting:** nothing by hand. **Groups and packages:** none made, none installed.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc (or
give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## If the move goes wrong

If serve does not start after E03, or clients cannot reach it, stop there. Do not repair it by
hand. Record the log, `path.conf` and `ls -laR` of both places, and report.

## Steps

### E00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record: the build, the
schema version (12), `path.conf`, serve's groups (`id magvault`), `magvault exports`. For
`mags/.incoming/`, each hidden folder in it, each `.clients/<label>`, `.results/<label>` and
the `events:` folder: `stat -c '%a %U:%G %n'` and `getfacl`. The number of files in
`.results/<label>/`, `.producer-results/` and the events folder. The gate line in
`authorized_keys` with the key itself left out. dmesg's SATA and amdgpu lines.

### E01 The upgrade alone changes nothing
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build on both. Restart serve. Record the sha256s (and `/proc/<serve pid>/exe`).
2. The log has no `moved to` line. The folders of E00 are unchanged and in use: `serve.alive` in `.results` is fresh.
3. `magvault settings` on the test server: `event_folder` is `not set: requests and answers stay under incoming`. The Settings screen at 120x36 and 150x42: nine roots, `event_folder` `· not set`, and Save is not blocked by it. `F1` help fits both sizes.
4. The test client: `magvault status` reaches the server; `magvault mags` lists mags.

### E02 Set the event folder
1. Settings as `magvault`: `event_folder`, `/srv/magvault/event_folder` (or beside the other roots, where `mags:` and `bins:` are; record it), `Ctrl+S`. The check says `+ will be created` first. serve's answer names the change and asks for a restart.
2. Before the restart, the test client still works as in E01.4.
3. `path.conf` has the line; every other line and comment is as before.
4. Close every Magvault screen on the test server.

### E03 The move
1. Stop serve. As `magvault-producer`, put one request that waits into the old folder. Write it as `<uuid>.tmp` in `.producer/`, then rename it to `<uuid>.req`: `format: magvault-request/1`, `request_id: <uuid>`, `action: location-add`, `name: P8a-Waits`.
2. Start serve. The log: `1 request(s) left in the old request folders applied`; one `… moved to …` line each for `.results`, `.producer-results`, `.admin`, `.producer` and the events folder; the line saying `events:` is not used. No `not moved whole`, no `cannot give … the group`.
3. The waiting request's answer is in `answers/producer/<uuid>.result` with `status: ok`, and `magvault locations` lists P8a-Waits. Retire it (`magvault locations retire P8a-Waits`).
4. Modes and groups as the table in `docs/sop/event-folder.md`: `stat -c '%a %U:%G %n'` of `event_folder` and everything two levels down. `inbox/<label>/` exists for each `.clients/<label>`.
5. The file counts of E00 are the same in the new places (plus what was written since). `.results` and the old events folder are links; `.admin`, `.producer`, `.producer-results` are gone. `.clients/<label>/` still has its other contents (the old forged file in `.clients/test-client/library/` stays, unread).

### E04 A client with the old key line
On the test client, nothing changed there:
1. `magvault status`, `magvault mags`, `magvault projects`, `magvault locations`: answered.
2. Ingest one small test card and sync: uploaded, verified, committed; the client marks it synced. The commit result is in `answers/<label>/`.
3. `magvault jobcard`: the role. If the key is a producer key, change the test project's frame rate and change it back: both applied; the requests went through `inbox/<label>/` (the answers are `answers/<label>/<uuid>.result`, not `jobcard-…`). If it is not, the change is refused and the WARN is in the server log.
4. The client TUI: header `server running`, sync screen, Job card. Captures.

### E05 The producer account
As `magvault-producer`: `magvault ui` opens with the header `server running`. Create project
`P8a-Inbox`, then close it. Both are answered. The answers are in `answers/producer/`.

### E06 The admin, and who may do what
1. As `magvault`, one request that changes nothing lasting: pause the encoder, then resume it. Answered in `answers/admin/`.
2. Each of these is refused with `Permission denied` (use `touch` and `mv`, on names that do no harm if one succeeds; if one succeeds, record it, undo it, and mark the step FAIL):
   - as `magvault-producer`: a file in `inbox/admin/`; renaming `inbox/admin` to `inbox/admin-x`; a new folder in `inbox/`;
   - as `magvaultclient`, only if the bot may run commands as that account without a password: a file in `inbox/admin/`, in `inbox/producer/` and in `answers/`. Else SKIPPED.

### E07 Events
The ingest of E04 made `mag-committed` and `proxies-done` in `event_folder/events/`, seen
through the old path too. Their `seq` goes on from the last one before the move.

### E08 The Key module's lines
As `magvault`: `magvault authorized-keys magvaultclient` prints each key with `--results
<event_folder>/answers` and no other new option. Print it with the keys left out of the report.
Nothing is changed in sshd.

### E09 A second restart
Restart serve once more: no `moved to` line, no `left in the old request folders`. E04.1 again.

### E10 A newly copied export file (`b26e15e`)
Library, one warm mag, `e`, a new export `P8a-Ace`. When it is `done`: `getfacl` and `stat` of
one media file in it. Its own entry is `group:magvault-bins:r--`, no `x` for anyone, mode 640.

### E11 End state
1. Recorded as in E00, in the new places. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. The test server stays on the event folder.
3. dmesg: no new SATA or amdgpu errors since E00. No ERROR in the log but those a step expected.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
