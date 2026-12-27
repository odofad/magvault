# Test plan: the Phase 5 closing run's fixes on the test server

A short run that checks the fixes of the 17 findings of the Phase 5 closing run
(`docs/tests/phase5-close-serval-827ecb7-20261221.md`, on its branch). The findings are
fixed in `18c6c54`…`5f715e4`. The sudo steps of Phase 5 (P21.3–6, P22.1–2, P24) are not
here: they are Wednesday's.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `5f715e4`). **Before:** `827ecb7`.
- **Report:** `docs/tests/phase5-fixes-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase5-fixes-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

As in `docs/tests/plans/phase5-close-serval-20261222.md`, "Out of bounds", all of it:
wildraid and its drives, the old pool `zmag`, the OS disks, orphan mag folders, the mag
folders on zmag-02 from before the wipe; sshd, `authorized_keys`, WireGuard;
`/etc/multipath.conf`, mpatha, sdm, sdo, mpathb; the alpha server, test machine A, production hosts;
`/etc/sudoers.d/` (record, change nothing). No `zpool` command of any kind, no `zfs`
command typed by hand. Card images read-only. Nothing is deleted on the test server, except the
test key F02 makes and revokes. The empty folder `/home/magvault/config/""` from the last
run stays: record it.

## Sudo

No step needs the `magvault` sudo password. If a popup or prompt asks for it, press Esc
(or give an empty stdin) and record it.

## Both programs together

This build changes the gate's `library-clips` answer (`magvault-library-clips/2`). Install
the same build on the test server and the test client before the client is used.

## Steps

### F00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database
(`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`. Record the build,
schema (10), mags, projects, `magvault keys`, `magvault zmags`, the encoder queue,
`ls -l /etc/sudoers.d/`, the drop-in of `magvault-serve`, path.conf's sha256, dmesg's
SATA and amdgpu lines, and the clips stored with `12.5i`
(`magvault logging show <the CX350 mag>` or the Project manager).

### F01 Build, install, first start (finding 6)
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client. Record the sha256s (and `/proc/<serve pid>/exe`).
2. Restart serve. The log has, once per mag that had them, INFO `frame rate read again in <folder>: <clip> 12.5i → 25i; …`. Record every such line, and any WARN `… clip(s) keep a half frame rate …`.
3. Restart serve again: no `frame rate read again` line this time.
4. `magvault mags show <the CX350 mag>` has a `rate` line with no `12.5i`. The Project manager's row for that mag has no `12.5i`. The client's Library on the test client still lists that mag's clips (the new answer is read).

### F02 keys generate to a closed reader (finding 2, the plan corrected)
`magvault keys generate p5-fix-test | true` as the admin on the test server. The private key is
discarded, the public key revoked, and the log says so. `magvault keys` is as in F00.

### F03 settings set (findings 3, 4)
1. As the admin, `magvault settings set bins '""'` with the two quote characters reaching magvault (run it from a script file on the test server, not through `sudo -i "…"`, and record exactly what was run). Refused: `bins: has a quote character: give the path without quotes; nothing was sent`. path.conf's sha256 is unchanged; no new folder in the config folder.
2. As `magvault-producer`, `magvault settings set bins /home/magvault/bins` (any value): refused with `Settings are the admin's (the account serve runs as); this account cannot change path.conf`, not a file-permission error. path.conf unchanged.

### F04 Zmag manager (findings 1, 8, 9, 15)
At 150x42 and 120x36.
1. **Names:** all projects: names 22 wide (cut as D2 says, the day first). `f` to TestProject: every mag reads `<day> <camera> <MagNN>` (`2026_11_27 A7III Mag13`), whole. Contents pane names 22 wide.
2. **Order:** the mag list is in display-name order. `magvault zmags mags` too.
3. **The copy's footer:** `c` copies one of today's mags that zmag-02 does not hold yet (not Mag13, not P-Close's Mag01). Press no key until it ends: the bottom status line changes by itself from `… queued …` to `copy of … to zmag-02 done`. Capture both.
4. **Drives:** `p` opens pool health: each of zmag-02's drives shows its serial. `magvault zmags status zmag-02`: each drive's row ends with `serial · wwn`; the scan row reads `none yet` or the last scrub, never empty.

### F05 Library d (finding 5)
Server Library, TestProject, `d`, at 120x36 and 150x42: a mag with a long location
(`Ngorongoro-Crater`, `Olduvai-Gorge`) shows its folder without the UUID in the list, cut at
its end; the Player pane shows the selected mag's whole folder name under "mag folder",
broken after its underscores, UUID included.

### F06 Logging order (finding 9)
The Logging screen's mag list and `magvault logging` are in display-name order. Record
how long names are cut on the Logging screen (it lists every project's mags, so the day
goes first: D2).

### F07 Project manager (finding 10)
P-Close (T), which holds 1 mag: `c` shows at once `P-Close (T) holds 1 mag(s); a temp with
mags is merged (m) or approved (a), not closed.` and no confirm question; nothing is sent.
Esc. Do not merge or approve it.

### F08 Server dashboard keys (finding 14)
Ctrl+L on the server dashboard opens nothing (the dashboard stays); `l` opens the Library.

### F09 Status line (finding 17)
In the Encoder, `n` a custom job of one clip of a mag with a long location, profile
default-320p (as in the last run's C13). The bottom status line shows the folder's UUID as
its first 8 characters and `…`, and ends with `(not a proxy)` at 150x42 and 120x36.
Let the job finish.

### F10 Client dashboard (findings 11, 12)
1. The client dashboard's menu says `g h: later phases`.
2. Stop serve on the test server. Within about a minute, with no key pressed, the client dashboard shows the server as down (record what it says). Start serve. Within about a minute, with no key pressed, it shows the server up again. Record the times.

### F11 Sync reads the caches after its own commit (finding 7, the plan corrected)
In the client TUI, make a local temp project `P-Fix` (25 fps). Pull one card image into it
with the **server turned off as a target**, so nothing is committed during the pull. Then
`magvault sync`: it commits that mag. Record the time of the commit line, then
`projects.cache`'s time: it is later, and the cache lists P-Fix as on the server.

### F12 Docs (findings 13, 16)
1. As `magvault-producer`, Settings from the dashboard: a notice that Settings are the admin's, as `docs/screen-tour.md` now says. Capture it.
2. `docs/formats.md` "Health file" says the file goes at once when serve stops; F10.2's stop shows it: `magvault status --check` says `serve not running` straight away.

### F13 End state
1. Recorded as in F00. The test key revoked. path.conf as in F00.
2. zmag-02 imported, ONLINE, auto-backup off, one copy more than in F00.
3. P-Fix, its mag, the F04 copy and the F09 job stay.
4. dmesg: no new SATA or amdgpu errors since F00.
5. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.
