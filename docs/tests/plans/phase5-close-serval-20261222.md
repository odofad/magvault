# Test plan: closing Phases 5 and 7 on the test server

One run on the test server that closes two phases:

- **Phase 5:** the steps its first run could not reach. `docs/tests/phase5-serval-caa16e6-20261219.md` closed at P17 when test machine A's RAM failed: P18–P27b were not run and P05.4 was inconclusive. It also checks what was built since `caa16e6` and never ran on hardware.
- **Phase 7:** the 13 findings of the step 7 fixes retest (`docs/tests/phase7-step7-fixes-serval-d183c52-20261221.md`), fixed in `e0b6631`…`e76cda6`.

Steps that need the `magvault` sudo password are **sudo: Wednesday**: they are listed, not run, and go to Wednesday's test with the Grok bot.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client (it takes the earlier test client's place in the Phase 5 plan). Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself. No LLM runner.
- **Commit under test:** the head of `main` (record it; it must include `1051e5a`). **Before:** `d183c52`.
- **Report:** `docs/tests/phase5-close-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11). Commit it to its own branch, `claude/phase5-close-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **The Phase 5 plan** is `docs/tests/plans/phase5-serval-20261216.md`. Steps C05–C14 below run its P18–P27 with the changes said here; where they differ, this plan wins.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## Out of bounds

- wildraid and its drives (YGJ84SWA, YGK4DNBA), the old pool `zmag`, the OS disks, orphan mag folders. The Phase 5 plan's scrub of wildraid (P27.6) is **not** run.
- sshd configuration, `~magvaultclient/.ssh/authorized_keys`, WireGuard.
- `/etc/multipath.conf`; do not flush mpatha; sdm, sdo, the failing Seagate Z1Z91EMK (mpathb).
- The alpha server, test machine A and the production hosts. Work on the test client and the test server only.
- `/etc/sudoers.d/`: record what is there, change nothing.
- No `zpool` command of any kind, read-only ones included. No `zfs` command typed by hand: the Phase 5 plan's `sudo zfs snapshot` (P24.1) is sudo: Wednesday with the rest of P24.
- zmag-02 holds mag folders from before the test server's wipe on 21 December. Do not touch them. If a screen lists them, record what it says.
- The card images in `/home/ubuntu` are opened read-only (`losetup -r`, `mount -o ro`).
- Nothing is deleted on the test server, except the test key C03.5 makes and revokes.

## Sudo

No step here needs the `magvault` account's sudo password. If a magvault popup or prompt asks for it, press Esc (or give an empty stdin) and mark the step **sudo: Wednesday**. Setup commands use the test server's passwordless `sudo` as the brief says.

## Steps

### C00 Backup and start state
Back up the binaries, the config folder, `/etc/magvault` and the database file into `/home/magvault/backup-<date>-pre<commit>/`. Record the build, `schema_version` (10), the mags and projects, the lists, `magvault keys`, `magvault zmags`, the encoder queue, `ls -l /etc/sudoers.d/`, and dmesg's SATA and amdgpu lines.

### C01 Build, install, unit setting
1. Build the commit; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client. Record the sha256s (both binaries, `/proc/<serve pid>/exe`, the client's).
2. Setup: add `RestartPreventExitStatus=78` to serve's unit with `sudo systemctl edit magvault-serve`, beside the `RuntimeDirectory=` lines (docs/formats.md, "Health file"). `systemctl daemon-reload`, restart serve.

### C02 The step 7 fixes (Phase 7)
At 150x42 and 120x36 where a screen is named.
1. **serve without a database exits 78** (finding 7): stop serve; rename the database to `<name>.aside` (setup); start serve. It exits with status 78 (`systemctl status`), logs one ERROR `no database at …: run magvault init`, and systemd leaves it stopped (no second ERROR within 30 s). Rename the file back; start serve.
2. **Project manager** (findings 1, 2): TestProject at both sizes. The log shows 2 lines at 120x36 and up to 4 when the pane is wide; "… N older line(s): magvault projects show TestProject --all" counts all of the project's lines (compare with `magvault projects show TestProject --all`); "Mags (N)" is on screen, and a list too long for the pane ends "… N more". `magvault projects show TestProject` ends with the same "older" count.
3. **Library** (findings 3, 10): TestProject at 120x36: every mag reads `<day> <camera> <MagNN>` whole. With `d`, folder names keep their day and location. The mags are in display-name order, as `magvault mags --project TestProject`.
4. **PMHOME** (finding 4): start the client TUI with `MAGVAULT_SCAN_ROOTS` on the image folder: the FX6 PMHOME image is offered in Targets neither as a card nor as a drive.
5. **Sync refreshes the caches after its commits** (finding 5): create a local temp `P-Close` in the client TUI, pull one image into it with the server as a target, then `magvault sync`. Right after that sync, the client's `projects.cache` already lists P-Close (it was read after the commit).
6. **The CX350** (finding 6): `magvault mags show <a CX350 mag>` and the client's card preview of the CX350 image show `25i`, not `12.5i`. A CX350 card checked against a project requiring 25 fps meets it.
7. **Offline picker footer** (finding 8): with the server unreachable for the client, the Location picker's footer says "this client's list, synced <time>…", not "the server's list only".
8. **`magvault mags show`** (finding 9): a clip path longer than 48 characters keeps two spaces before its state.

### C03 Built since caa16e6 (Phase 5)
1. **Server dashboard:** ↑↓ move through the menu and Enter opens the item; the letters still work (`1b54395`).
2. **Health file:** `/run/magvault/health` exists, is rewritten about every 60 s and starts `format: app-health/1`. `magvault status --check` prints `ok` and exits 0. Stop serve: after 5 minutes `status --check` says `serve not running` and exits 1; start serve. The gate's `health` answers in the same format (run it from the test client through the client's key, as the brief says).
3. **The commit in `--version`, and About:** `magvault --version` names the commit; F2 opens About in the server and the client TUI, from any help.
4. **Archive sharing check (D38):** the health file says when a root dataset is shared over Samba or NFS (`<root> dataset shared over …`); record whether the test server's has such a line, and why.
5. **keys generate to a closed reader:** `magvault keys generate p5-close-test | head -c 1 >/dev/null` (run as the admin on the test server). The private key is discarded, the public key is revoked, and the log says so. `magvault keys` is as in C00.
6. **P05.4, the footer after a copy:** in the Zmag manager, `c` copies one of the new mags to zmag-02. When it ends, the bottom status line says `copy of … to zmag-02 done`. Capture it. (zmag-02 is used for this copy and C07 only.)

### C04 Phase 5's own state since its first run
Record what changed on the test server since 19 December that the Phase 5 plan assumes: the client is the test client, not the earlier test client; the test server was wiped on 21 December (the P5-cuts export, the logging changes of P15 and P16 and the `p5-*` profiles are gone). Where a Phase 5 step names them, use today's data and say so.

### C05 P18 Logging and Library screens
Logging and the Library with today's data: TestProject's mags and clips, an export if one exists (start one named `P5-close` with two clips if none does). Capture both at both sizes.

### C06 P19 bins, logs, settings
As the Phase 5 plan's P19, with the test client for the earlier test client. `settings set` only with the current value and with an empty value, both refused; no other value.

### C07 P20 zmags: views and requests
As P20. Copy only one of today's mags (P20.3); the evict refusal (P20.4); auto on, then off (P20.5).

### C08 P21 zmags root actions
1. P21.1 `zmags status zmag-02` and P21.2 `zmags drives` (no password): run.
2. P21.3–P21.6 (SMART, self-test, scrub, the wrong password): **sudo: Wednesday**.

### C09 P22 eject and import
1. P22.3 `magvault zmags eject zmag-02 </dev/null` is refused before sudo: `needs the sudo password …; nothing was run`. Run it.
2. P22.1–P22.2 (eject and import with the password on stdin): **sudo: Wednesday**.

### C10 P23 zmags new: refusals only
As P23. Nothing is erased; name no wildraid drive.

### C11 P24 snapshots
**sudo: Wednesday**, all of it (P24.1 is a typed `zfs` command).

### C12 P25 Producer
As P25, as `magvault-producer`. Add: `l` in the Project manager opens the lists popup; Ctrl+L in Settings is refused (Settings is the admin's).

### C13 P26 Screen tour
The whole of `docs/screen-tour.md` at 150x42 and 120x36, plus the screens of C02 and C03. Write `index.md` with one line per capture and list every state not captured, with why. Read every capture and write the screen review (§11).

### C14 P27 End state
1. Recorded as in C00.
2. zmag-02 imported, ONLINE, auto-backup off.
3. `magvault keys` as in C00 (the C03.5 key revoked).
4. No `p5-*` profile files. The `P5-close` export, P-Close and the new mags stay.
5. dmesg has no new SATA or amdgpu errors since C00. No wildraid scrub.
6. The unit's `RestartPreventExitStatus=78` stays.
7. Write the report (§10): status line, rules kept, the PASS / FAIL / SKIPPED / sudo: Wednesday table per step, evidence, the screen review, numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for secrets and `PRIVATE KEY` before committing, and say so.

## For Wednesday

The sudo steps this plan leaves (C08.2, C09.2, C11: P21.3–6, P22.1–2, P24) go into Wednesday's plan for the Grok bot, with the rest of the sudo tests.
