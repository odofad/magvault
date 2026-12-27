# Test plan: the pre-sudo run's fixes on the test server

A second short run before Wednesday's sudo test (`docs/tests/plans/sudo-serval-20261223.md`).
It checks the fixes of the pre-sudo run's findings 1, 2, 3 and 5 and its question 1
(`docs/tests/presudo-serval-a42ac86-20261222.md`, on its branch), built in
`0c70852`…`d32c893`, so that the sudo test runs on a build already seen on the test server.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `d32c893`). **Before:** `a42ac86`.
- **Report:** `docs/tests/presudo2-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/presudo2-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase5-close-fixes-serval-20261222.md`, "Out of bounds", all of it.
No `zpool` command of any kind, no `zfs` command typed by hand. Nothing is deleted on
The test server by hand: only magvault's own clean-up of H04 removes files. Leave zmag-02 imported
and ONLINE, with no snapshot added: the sudo test starts from it.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## Steps

### H00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build,
mags, projects, `magvault zmags`, `magvault zmags status zmag-02`, the encoder queue,
`ls -la` of the test server's config folder and of the client's config folder on the test client (the
`.people.cache.141369.8d611e7b.tmp` left there before), `ls -l /etc/sudoers.d/`, dmesg's
SATA and amdgpu lines.

### H01 Build, install, restarts (finding 3)
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build on both. Record the sha256s (and `/proc/<serve pid>/exe`).
2. `systemctl restart magvault-serve` three times, 20 s apart. Each stop logs no `zmags not read: … (killed)` line and no `needs zfsutils-linux` hint. Record the log lines of each stop and start.

### H02 Left-over temp files (finding 5)
1. On the test client, start the client TUI once (then quit), and run `magvault sync`. The old `.people.cache.141369.8d611e7b.tmp` is gone, and the client log has INFO `left-over temp file removed: .people.cache.141369.8d611e7b.tmp`, once.
2. The client's config folder has `.locations.cache.lock` and `.people.cache.lock` beside the three from before, empty.
3. serve's start (H01) logged any `left-over temp file removed:` line for the test server's config folder: record it, or that there was none.

### H03 The custom job's answer and status line (finding 1)
Encoder, `n`: a custom job of one clip of a mag with a long location (`Olduvai-Gorge` or
`Ngorongoro-Crater`), profile default-320p.
1. The confirm popup at 120x36: the destination path wraps after a `/`, `_` or `-`, never inside `default-320p` (finding 2). Capture it, and at 150x42.
2. After `y`, the status line at 120x36 keeps `custom job <id> for`, `queued: 1 clip(s) to` and `custom_encode/…/default-320p/ (not a proxy)` whole; the folder may be cut at its start. The same at 150x42. The answer no longer says `profile default-320p,`.
3. The log's `job-new by …` line has the same wording. Let the job finish.

### H04 The new-job list's line (question 1)
Encoder, `n`: under the mag list, `Online mags with clips, of real projects: a temp project's
mags wait for approval.` Esc without making a job. At 120x36 and 150x42.

### H05 End state
1. Recorded as in H00. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. The H03 job stays.
3. dmesg: no new SATA or amdgpu errors since H00.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
