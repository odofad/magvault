# Test plan: the fixes retest's fixes on the test server, before the sudo test

A short run before Wednesday's sudo test (`docs/tests/plans/sudo-serval-20261223.md`). It
checks the fixes of the fixes retest's findings 1–6
(`docs/tests/phase5-fixes-serval-b965c55-20261222.md`, on its branch), built in
`5c27b32`…`69cc639`, so that the sudo test runs on a build already seen on the test server.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `68eee1c`). **Before:** `b965c55`.
- **Report:** `docs/tests/presudo-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/presudo-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase5-close-fixes-serval-20261222.md`, "Out of bounds", all of it.
No `zpool` command of any kind, no `zfs` command typed by hand. Nothing is deleted on
The test server. Leave zmag-02 imported and ONLINE, with no snapshot added: the sudo test starts
from it.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it. Leave `/etc/sudoers.d/` as it is: record it only.

## Steps

### G00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build,
mags, projects, `magvault keys`, `magvault zmags`, `magvault zmags status zmag-02`, the
encoder queue, `ls -l /etc/sudoers.d/`, dmesg's SATA and amdgpu lines.

### G01 Build and install
Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the
same build on both. Restart serve. Record the sha256s (and `/proc/<serve pid>/exe`) and
any `frame rate read again` line at the start (none is expected: the run before fixed
them).

### G02 Sync and the project list (finding 1)
1. Start two client TUIs on the test client in tmux and leave them on the dashboard for the whole step (their 30 s reads run).
2. In a third pane, a client TUI: a new local temp project `P-Sync` (25 fps); pull one card image into it with the server turned **off** as a target. Leave that TUI.
3. `magvault sync`: it commits the mag. At once (within a second), and again every 10 s for one minute, record `projects.cache`'s time and whether it lists P-Sync. Every reading lists it.
4. The client's config folder has `.projects.cache.lock`, `.requirements.cache.lock` and `.cameras.cache.lock`, empty. Record them.

### G03 Zmag manager contents (finding 2)
Zmag manager, zmag-02, the Contents pane at 150x42 and 120x36: its mags are in
display-name order (`2011_05_01 … P-Close …` before `2026_11_27 … TestProject …`).

### G04 Encoder new-job list (finding 3)
Encoder, `n`: the mag list is in display-name order, the oldest shoot day first and the
newest last; `↓` stops at the last. Esc without making a job.

### G05 Library d (finding 4)
Server Library, TestProject, `d`, a mag with a long location (`Ngorongoro-Crater` or
`Olduvai-Gorge`) selected, at 120x36: every row of "mag folder" in the Player pane has the
one-space margin; the UUID is on its own rows, broken after a hyphen. At 150x42 it fits on
one row.

### G06 Encoder status line (finding 5)
Encoder, `n`: a custom job of one clip of a mag with a long location, profile
default-320p. At 120x36 the status line keeps `custom job <id> for`, `queued: 1 clip(s)` and
`(not a proxy)` whole; the path reads `custom_encode/…/default-320p/`. The same at 150x42
(where it may fit whole). Let the job finish.

### G07 mags show rate (finding 6)
`magvault mags show <the CX350 mag>`: `rate     25i/50 fps` (or the rates it has, with
`fps`). A mag of one rate: `rate     25 fps`, for example.

### G08 End state
1. Recorded as in G00. zmag-02 imported, ONLINE, mounted, auto-backup off, no snapshot added.
2. P-Sync, its mag and the G06 job stay.
3. dmesg: no new SATA or amdgpu errors since G00.
4. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
