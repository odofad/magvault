# Magvault Testing Guidelines

These guidelines expand section 7 of the coding rulebook. They apply to all new and changed tests. The coding rulebook and PLAN.md take precedence if anything conflicts.

Sources: Microsoft Pragmatic Rust Guidelines 2026.6 (M-INTEGRATION-TESTS, M-TAUTOLOGICAL-TESTS, M-MOCKABLE-SYSCALLS, M-TEST-UTIL), Microsoft HVE Core Rust test instructions, and the Phase 0–2 audits.

## 1. What to test

Test observable behaviour and contracts, not implementation details.

- A test should fail when the behaviour a user, client, or later phase depends on changes.
- Prefer one focused test that would have caught a real bug over broad happy-path coverage.
- Do not write tautological tests that restate a constant or mirror the implementation’s own logic (Microsoft M-TAUTOLOGICAL-TESTS).
- Every bug found in a hardware test gets a regression test before the fix is considered done.

## 2. Layers

| Layer | Where | What it covers | When it runs |
|-------|-------|----------------|--------------|
| Unit | `#[cfg(test)]` next to the code | Pure logic, error kinds, parsers, state machines, database helpers | Fast suite, every commit |
| Integration | `tests/` (against the library, `src/lib.rs`) | Public API of domain modules, serve request application, copy-and-commit path | Fast suite or full suite |
| e2e | Shell scripts: `tests/e2e.sh` (server ingest) and `tests/e2e-server-client.sh` (server and client; one file per area in `tests/e2e/server-client/`, sourced in order), with the shared helpers in `tests/lib.sh`. Of the second, one run at a time on a computer: another waits for it | Full CLI flows, file formats, logs, exit codes, database schema | Full suite before push / end of wave |
| Hardware | the test server (server) / the test client (client), camera card images, USB disks and zmag drives | Card discovery, field sets, real rsync, sudo helper, multi-reader, ZFS | After touching ingest, serve, encoder, zmags or root helper |

Integration tests in `tests/*.rs` use the library directly; the e2e scripts cover the CLI. Do not invent a parallel integration layer.

## 3. Naming

Test names should read as a behaviour statement. Prefer:

- `given_<context>_when_<action>_then_<outcome>`, or
- a short snake_case description of the contract.

Examples:
- `given_smaller_slave_when_prepare_then_refused`
- `ingest_refuses_cross_filesystem_staging`
- `reconcile_reports_orphan_folder_and_exits_1`

## 4. Assertions

- Prefer `assert_eq!` / `assert_ne!` over bare `assert!` when the values matter.
- Include a short message that states the intent when the failure would otherwise be unclear.
- Prefer one assertion per test. Related assertions that check the same behaviour are fine.
- Never match errors by their message text. Match on `ErrorKind` (or the exit code for CLI tests).

## 5. Fixtures and helpers

- Test helpers must not hide important setup (paths, config, temporary directories, tool paths).
- Label test doubles as such (`FakeRsync`, `MockClock`, etc.).
- Prefer builder functions or small fixture helpers over repeating large inline setup.
- Do not share mutable state between tests. Each test sets up and tears down its own state.
- TUI tests share `src/tui/testing.rs`: `key`, `ch`, `ctrl`, `render` (a screen as text; `MAGVAULT_TUI_DUMP` writes each one to its own file) and `row_has`, which checks a row's words in order, so a column-width change does not break a test. Use `row_has` for text that is padded into columns.
- One fixture kit: `src/testkit.rs` (a server install under `target/tmp`, removed when the test ends; projects; mags), used by unit tests and, through the `testkit` feature, by `tests/*.rs`. `tests/common` adds only what the integration tests alone need. Never a second copy of a fixture.

## 6. External tools, I/O and time

- System calls and external tools that have side effects should be mockable for unit tests (Microsoft M-MOCKABLE-SYSCALLS). The shared external-tool runner from the compliance plan is the place to do this.
- Unit tests must not require a real rsync, ffprobe, or network. Use the stand-in or a labelled double.
- Poll instead of fixed sleeps. A fixed sleep is only acceptable when the test documents why polling cannot work.
- Long-running tools in tests get a timeout.

## 7. e2e and behaviour recording

- The behaviour-recording script is the reference for CLI output, exit codes, log lines, file formats and database schema.
- Changing log wording, exit codes or file formats must update the reference copies and the docs in the same change.
- `tests/proxies.rs` encodes clips it makes with the shipped CPU profiles and checks them with `tests/proxy-check.py`, MagPlay's checker of its proxy sheet (PLAN.md D58). A change to an encode's command line keeps it green, and its hardware test runs the same script on a proxy of the GPU profile: `tests/proxy-check.py --source <the camera's file> <the proxy>`.
- e2e tests are good for end-to-end flows. They must not be the only safety net for logic that can be unit-tested.
- The e2e scripts are split by area (`tests/e2e/server-client/`).

## 8. Fast suite vs full suite

From the accepted compliance plan (Q3):

- **Fast suite** (~2 min): formatting, Clippy, unit tests, Phase 0 e2e, behaviour check. Runs before every commit.
- **Full suite**: everything above plus Phase 1 as root. Runs on a side branch before its code goes to `dev2`. For documents alone the fast suite is enough.

The fast suite must still fail on any change to log wording, exit codes, or file formats.

### On the test client

- The fast suite takes about 20 minutes there and the full one about 36. The full one needs over 3 GB of free disk.
- Its disk is slow to sync: mount a tmpfs on `target/tmp` first (`sudo mount -t tmpfs -o size=4G,mode=1777 tmpfs target/tmp`), or the unit tests seem to hang. The pre-push hook needs it too.
- Run the suite as root with `HOME=/root` and `CARGO_HOME` of the user. Unmount after, and give `target` back to the user (`chown`).
- Run it in the background. Change no source and compile nothing while it runs. Two contract recordings at once in one checkout break each other. The recording is the same under any account; the full suite needs root for its loop devices.
- Never check the repository out under `/tmp`: Magvault refuses staging there, and one unit test fails for that reason alone.
- A machine without rsync or ssh-keygen: put `tests/fake-bin` first in `PATH`. `tests/proxies.rs` needs ffmpeg, ffprobe and python3; without them it says SKIPPED and passes.
- The request format's reference file is written again with `MAGVAULT_WRITE_REQUEST_GOLDEN=1 cargo test --lib request_files_stay`. The test fails that once; the next run passes.
- After `scripts/publish-main.sh`, check that tree out in a folder of its own: it must build, and pass Clippy and `cargo test`, without `tests/`.

## 9. Hardware retests

A hardware retest on the test server (with the test client as the client) is required after touching:

- ingest
- serve / the gate
- the encoder
- the root helper
- the zmag manager or anything that runs `zpool`, `zfs` or `smartctl`
- any TUI screen (the screen tour, section 11, for the screens changed)

The retest covers the real paths named in `docs/test-checklist.md` and the phase docs. Machine-only tests are not a substitute.

### Where hardware tests run (from 20 December 2026, until the owner says otherwise)

- **A test on the test server needs no yes of its own** (owner, 26 December 2026). Its plan is written first, and names every drive it touches.
- **A Claude bot on the test client runs every step itself** and checks it directly. The goofy LLM runner is not used, and a test plan has no step that converts it for the runner.
- **The test client is the client**, in place of the magvault-client VM on test machine A; test machine A is out of the test path. **The test server is the server** (offline since 2 January 2027; until it returns, tests are based on the alpha server within the limits in `CLAUDE.md`, D87), reached with `ssh` (passwordless sudo for its login user). Its setup, disks and reset rules are in the test server's brief, in the tester's home on the test client: a plan points there rather than repeating them, and the bot reads it first.
- **Only the test client and the test server.** The alpha server (but for the runs on it that `CLAUDE.md` allows, D87), wildraid, test machine A and the production hosts are out of bounds. A plan may open the test server's own `wildraid/magvault` for a destructive test when the owner says so (first: 23 December 2026).
- **Real camera cards.** Every step that ingests or reads a card uses the SD card images in `/home/ubuntu` on the test client, picked for the layout the step needs: `Panasonic-AG-CX350.img`, `Sony-FDR-AX3.img`, `Sony-FX6-ACAE-E116.img`, `Sony-FX6-PMHOME.img`, `Sony-ILCE-7M3.img`, `Sony-NEX-VG20.img`, `Sony-PXW-FS5.img`, `Sony-PXW-FS7.img`. They are opened read-only (`losetup -r`, `mount -o ro`) and never written. Made-up folders only where no image has the layout. The card set is kept in `/srv/camtest` on the alpha server's system disk, and the assistant builder's disk images hold the same files (8 images and the 141 files in the card folders, matched by sha256 on 2 January 2027); testers do not touch the set, and the owner copies over anything else needed.
- The rules of section 10 hold as written; where a password is not needed (passwordless sudo on the test server), none is typed, and a password magvault's own popup asks for is entered only there.
- **The Claude bot answers Magvault's password prompts itself** (owner, 25 December 2026; until then such steps waited for a sudo test of their own). The test server's `magvault` account has a random password for this, in one file on the test client that only the tester's account and root can read. That file is the one exception to "never into a file" below. From there it goes through a tmux buffer (`tmux load-buffer`, `paste-buffer`, `delete-buffer` at the end) into Magvault's popup or hidden prompt, and nowhere else. `/etc/sudoers.d/` holds no rule that lets `magvault` skip the password: a run that needs it checks this first and stops if one is there.
- **zmags on the test server may be wiped for a full test, its system drives never** (owner, 25 December 2026). A plan that erases a drive says how the drive is proved to be a zmag's, and erases only through a script that checks it: `docs/tests/plans/full-serval-erase-drives.sh`. Resetting the test server, its sshd and the rest of its system stay with the owner.

## 10. How a hardware test is run

These rules apply to every hardware test, whoever runs it (a person or a bot). The test prompt names the steps; these rules hold whether or not the prompt repeats them.

**Before**
- Write the plan in `odofad/test-evidence`, under `magvault/plans/` (PLAN.md D62). Nothing is installed before the plan is there. The owner is told before a test that wipes a drive.
- Back up the binaries, the config, `/etc/magvault` and the database (`sqlite3 .backup`, never a file copy of a live database) into `/home/magvault/backup-<date>-pre<commit>/`, and take a ZFS snapshot of the database dataset (`db@pre-<commit>`).
- Build from the named commit, install, restart serve, and record the sha256 of every installed binary (and of `/proc/<serve pid>/exe`).
- Record the starting state the test depends on (pools, drives by serial, mags and their status).
- Keep the evidence and the scratch files in a folder of the run in the tester's home from the first step, never in `/tmp`: a restart empties it. Run one ffmpeg at a time on the test client (run aca7d76: out of memory, the first evidence lost).
- What a plan must have right: `debug` is changed in `magvault.conf` itself, with a restart of serve; an ad-hoc job needs a mag of an approved project, not a temp one; a mag is evicted only with whole copies on two different zmags.

**During**
- Drive the TUI in tmux, at 150x42 unless a step says otherwise.
- Never point an erasing command (`zmags new`, `zmags replace`) at a drive the plan protects, not even to see it refused. Such a refusal is tested with loop files or a double.
- A script that deletes starts with `set -euo pipefail` and names what it deletes by its whole path.
- Pick drives by serial and WWN, never by sdX name alone; check the serial again just before anything that writes to a drive.
- Never type a command the app is meant to run (`zpool import`, `zfs destroy`, …) unless the step says so; never touch what the prompt lists as out of bounds.
- Passwords go into the TUI's password popup only, never into a file, a command line, the report or a capture.
- When a script must give sudo a password (setup steps outside the TUI): keep it in one variable whose name nothing else in the script uses (`MV_SUDO_PW`, never `P` or `PW`), check it once with `sudo -k -S true` before the first real call, and stop after two failures. sudo then reads stdin, so never pipe data into that same command (`printf … | sudo -S tee -a file` writes nothing): write files with `sudo -S sh -c 'printf … >> file'` or `sudo -S install`. (the test server runs 7e19732 and 5a74744: two empty or unchanged files and four failed sudo logins came from these.)
- Encoder speed: the decode route is shown by the ffmpeg arguments of each clip (`ps -o args`: `-hwaccel vaapi` is GPU decoding, `-vaapi_device` with `hwupload` is CPU decoding). Sample the card's video engines, not `gpu_busy_percent` (it counts the graphics engine only and stays near 0 during VAAPI work): `amdgpu_top --json`, or radeontop's UVD/VCE columns.
- Pace logins that are meant to fail: one, then at least 30 seconds, and from another machine than the one that runs the test where there is one. sshd's `PerSourcePenalties` counts them by address and then refuses that machine's every login, the tester's own too (run 61c51dd, S03.4). Keep one SSH session open from the start to the end.
- A step that compares a time with the time before a change takes that first measure before the change is made, also when somebody else makes the change.
- Stop at the first blocking FAIL. Make no code changes. A non-blocking FAIL (display only, no risk to data) is recorded and the run goes on.
- A slip (a command run by mistake, a file created in the wrong place) is recorded in the report with what was done about it.

**After**
- Put the machine back as the prompt says, and record the end state the same way as the starting state.
- Write the report as `<area>-<what>-<commit>-<YYYYMMDD>`, with its captures beside it, outside this repository.
- The report has: the status line; the rules kept (and any broken); a PASS / FAIL / SKIPPED table, one row per step; each step's evidence (log lines with timestamps, command output before / during / after); the screen review (section 11); numbered findings, each with a suggested fix; the sha256s; the backup location.
- The report and its evidence go to `odofad/test-evidence` on Forgejo, never into this repository. Each failed step becomes a Forgejo issue here, labelled `test-failure` (`CLAUDE.md`).
- Before committing, search the report and every capture for the password (`grep -F -f` against a file holding it, outside the repository). Say in the report that it was done.

## 11. Screen captures and the screen tour

Screens are checked by reading them, not only by stepping through keys. A cut-off warning, a wrong colour or a key shown that does nothing passes a PASS / FAIL step but is still a defect.

**What to capture**
- Every screen state a step passes through, at the size the step names.
- At each phase gate, and after any change to a screen, the screen tour in `docs/screen-tour.md` for the screens involved: each listed state at 150x42 and at 120x36.

**How**
- Text first: `tmux capture-pane -p` into `cap-<step>-<what>-<size>.txt`. Text is what is reviewed, searched and compared between builds.
- Add a PNG (or `-e` ANSI capture) only where colour carries the meaning: amber or red warnings, green ONLINE, the selected row.
- Each run's captures get an `index.md` beside them: one line per capture with the screen, the state, the size and the file name. A state in the tour with no capture is listed as not captured, with why.

**The screen review**
Every capture is read, not only those of failed steps. The report has a "Screen review" section listing, per capture where something is wrong:
- text cut off where the whole text matters (warnings, `[!]` lines, refusals, prompts, key lines),
- text overlapping a border or another pane,
- a colour that does not match its meaning,
- wording that differs from the docs or the mockup,
- a key on the key line that does nothing, or a key that works but is not shown,
- a selection or cursor where the user would not expect it (a preselected destructive choice).

**In the test suite**
Screen tests draw at both sizes (150x42 and 120x36). A screen test for a warning, `[!]` line or refusal asserts the whole text shows at both sizes, not only its start.

## 12. Test functions and files

- Test functions are exempt from the 60/100-line function length limit in the rulebook (accepted Q6).
- Test files still split at about 800 lines.

## 13. What not to do

- Do not add `thiserror` or `anyhow` just to make tests easier. Use the `ErrorKind` from the rulebook.
- Do not cache a failure in a test double that production code would re-check (the cached “ffmpeg not found” defect).
- Do not write tests that only pass because they copy a value from the implementation under test.
- Do not leave a hardware bug without a regression test.

## 14. Checklist for a new or changed test

- [ ] Tests a contract or observable behaviour, not an implementation detail
- [ ] Named so the failure explains the contract
- [ ] Uses `ErrorKind` (or exit code) rather than message text
- [ ] Setup is visible; doubles are labelled
- [ ] Polls instead of sleeping, or documents why not
- [ ] Runs in the fast suite if it is a unit test
- [ ] Regression test exists if this is a hardware-bug fix
- [ ] Log / format / exit-code changes are reflected in the behaviour reference and docs
- [ ] A screen test for a warning or refusal checks the whole text at 150x42 and 120x36
- [ ] A changed screen has its states in `docs/screen-tour.md`
