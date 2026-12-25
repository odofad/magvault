# Handover: Magvault, 25 December 2026

For the next Claude session. It says where the work stands, what waits for what, and what the owner has decided about how to work. The rules themselves are in `CLAUDE.md` and `docs/`; where this file and those differ, those win. Delete this file, or write it anew, once it is out of date.

**The owner** is Wium (GitHub `odofad`), in South Africa (UTC+2). He decides; you build, push, write the test plans and the prompts for the test bots.

## 1. Where it stands

| | |
|---|---|
| `dev2` | Everything. All work goes here (`CLAUDE.md`), with the report of the proxy test and the fixes of its findings |
| `dev` | The clean tree: the owner squashes `dev2` into it. The test evidence is not on it, but in `odofad/test-evidence` |
| `main` (`aca7d76` on GitHub, `ec16264` on Forgejo) | Still the old full tree. It becomes the public one now that the short retest has passed (§2). The owner does that push or merge |
| `main-preview` | What `main` will become: 294 files, no tests, no plan. Made by `scripts/publish-main.sh` |

Built on 24 December:
- fixes of the sshd test on serval (`b995a0a`);
- the new proxies, by MagPlay's proxy sheet (`5e172ef`, PLAN D54 and D58);
- every 320p proxy encoded again with one key or command (`6b1fd06`, D53);
- the public tree and its README (`ef1ebb9`, `c355abd`, `29d9e80`, D59);
- every test report brought onto `dev` (`b3e3c04`).

Phases 0 to 5 and 7 are closed. Phase 8a (the plumbing) is built but for the leftovers in §4. PLAN.md, "Decisions at a glance", has every decision and where it stands.

## 2. What everything waits for

**The hardware test of the new proxies has run** (serval, `aca7d76`, 24 December): PASS with findings, 33 PASS, 1 FAIL, 2 SKIPPED. Report: `docs/tests/proxies-serval-aca7d76-20261224.md`. The card's ffmpeg line and full-range colour passed.

- **The FAIL (S03.4)** is fixed on `dev2`: a gap is filled by the `fps` filter (PLAN D58).
- **The findings:** 1, 2, 3, 9, 10, 11, 12, 13 and 16 are fixed. 4, 7 and 8 were the plan's mistakes; testing-guidelines §10 has them now. 15 was there already (`readers remove --yes`). 5 and 14 need nothing. 6 is left as it is: one failed try of 1 to 2 seconds for each new format after a restart of serve.
- **Skipped (S05.1, S05.5):** a cold mag needs copies on two zmags, and serval has one that counts.

**The short retest of the gap fix has passed** (serval, `d90502e`, 25 December): 17 PASS, 0 FAIL. Report: `proxies-gap-serval-d90502e-20261225` in `odofad/test-evidence`, branch `dev2`. `dev2` is open for commits again.

MagPlay is told in `docs/magplay-answers.md`, section I. What is left: `scripts/publish-main.sh main-preview "<message>"`, checked (§5), goes to the owner, **who does the push or merge to `main`** (decided 24 December). No history is rewritten, no force push. The script starts from Forgejo's `main`.

**Changed 25 December: nothing goes to `main` for now.** The work stays on `dev2`. `dev` is protected and holds no test evidence: when the owner wants the work there, it goes as one squashed commit without the evidence, keeping `dev`'s `.gitignore`.

**The full test has run** (serval, `f55a069`, 25 December), by the bot alone: 30 PASS, 2 FAIL, 2 SKIPPED, no footage lost. Report: `full-serval-f55a069-20261225` in `odofad/test-evidence`. zmag-02 was wiped; its two drives are zmag-06 now. The FAILs (issues 3 and 4) and the small findings (issue 5) are fixed.

**The retest of those fixes has passed** (serval, `12342db`, 25 December): 14 steps, 14 PASS, no drive wiped. Report: `fixes-serval-12342db-20261225` in `odofad/test-evidence`. A small thing it showed: a zmag copy stands at 97 % while its hashes are checked, without saying so.

## 3. Open with the owner

- **serval's sshd stays as strict as it is** (decided 24 December). A program that keeps trying a revoked key can shut out every login from its machine for a while.
- **A cold mag keeps its old proxies** when every proxy is encoded again; its job is re-queued by hand when the mag is back. He was told, and has not asked for more.
- **The move to the private git server (Forgejo) is under way.** Work is pushed there only; he updates GitHub himself. `dev` and the report branches are still on GitHub, so **everything pushed there before is public**, its history too. The reports show LAN addresses, drive serials and how serval is set up.
- **elever:** the upgrade is his to do. Back up first. Rename a client key labelled `admin` or `producer`. Set `audio_bitrate: 48k` in both 320p profiles, as a server keeps its own profile files. Add `RestartPreventExitStatus=78` to serve's unit (`docs/formats.md`). Then `U` on the Encoder screen. The sshd block for reader keys goes in only when a program on another machine is ready to use it.
- **MagPlay's Q22** (a licence question) waits for a legal adviser.

Decided, built and tested on hardware on 25 December (`aaf9e22`, all PASS; report `zmag-check-serval-aaf9e22-20261225` in `odofad/test-evidence`): the copies on a zmag are checked again when the admin asks (`zmags check`, `v` and `V`; schema 14), and `exports add --all` is one request.

## 4. What comes next

After the test, in this order unless he says otherwise. Ask before starting a new phase.

1. **Leftovers of Phase 8a:** built 25 December: the marks in the Library (D7), and the states of an export that people removed or changed (D38; schema 13). Both passed the full test on serval (§2). The client lists from the catalogue (D42) moved to Phase 8.
2. **Phase 8, Logging:** D39 with D8, D9, D10, D25, D31, D41 and D56, and the soft lock. It needs the Logging mockup first, `magvault-request/2` (D42), and MagPlay as the player.
3. Then 8b (photos), 9 (install, packaging, ZFS on the server), 10 (one system user per key).

## 5. How to work here

**Reading order:** `CLAUDE.md`, this file, PLAN.md from "Decisions at a glance", the Owners table in `docs/architecture.md`, then the three rulebooks in `docs/`.

**Checks**
- Before a commit: `tests/run.sh fast` (3 to 4 minutes). Before a push of code: `tests/run.sh full` as root (about 11 minutes). A push of documents alone needs the fast suite. The pre-push hook takes 1 to 2 minutes more.
- A machine without rsync or ssh-keygen: put `tests/fake-bin` first in `PATH`. It holds test doubles.
- **Never check the repository out under `/tmp`:** Magvault refuses staging there, and one unit test fails for that reason alone.
- After `scripts/publish-main.sh`: check that tree out in a folder of its own, then `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. They must pass without `tests/`.
- `tests/proxies.rs` needs ffmpeg, ffprobe and python3; without them it says SKIPPED and passes. To try another FFmpeg, the Python package `imageio-ffmpeg` carries a static one.
- The request format's reference file: `MAGVAULT_WRITE_REQUEST_GOLDEN=1 cargo test --lib version_1_files`. It is rewritten and the test fails once; the next run passes.

**What trips the compliance script most:** `let _ =` without a comment of its own just before it; a `bool` parameter; a date in a code comment; a module over 100 lines without a unit test; a file over 800 lines. Close to 800 now: `src/encoder/queue.rs`, `src/serve.rs`, `src/mag/store/mod.rs`, `src/cli/help.rs`. New functions go into a submodule.

**Other repositories**
- `odofad/MagPlay` and `odofad/Vitalstatistix`: read only. MagPlay asks in its `docs/magvault-questions.md`; the answers go into our `docs/magplay-answers.md`. Its sessions read our `main`, so tell the owner that they must read `dev` once `main` is switched.
- `odofad/MagStudio`: shared rules. `docs/server-layout.md` and `docs/event-folder.md` are locked: only the owner changes them. A commit there says which programs it touches.
- Other sessions push here too. Fetch before each commit and push.
- **Push to Forgejo only, never to GitHub.** Each tested batch of work goes to `dev2` with a normal push (decided 25 December). Pull request 2 into `dev` stays unmerged: it would bring the test evidence back.

**How the owner likes it**
- Short answers in plain words, the result first. Put the questions together, numbered, each with a recommendation. He answers by number.
- He relays the test reports; read the report branch yourself. For each hardware test he wants a plan in `docs/tests/plans/` and two prompts ready to copy: one for Courage (root on serval) and one for the Claude bot on claude_vm.
- Open points are his: ask, don't guess. A decision goes into PLAN.md with its date.
- The app never makes a user type a command that the app can run itself.

## 6. Hard limits

These are the owner's, and still hold:

- **No commit to the branch under test, and nothing published to `main`, during an open hardware test.**
- **Tests run on claude_vm and serval only.** elever, dora and the production hosts are out of bounds, and so is serval's host OS. On serval only `wildraid/magvault` was opened for tests, not the rest of that pool or its drives. zmag-06 (zmag-02's two drives) is used through Magvault only, but a full test may wipe it (decided 25 December), by its plan's drive check. No test points an erasing command at another drive, not even to see it refused. The system drives and wildraid's are never touched.
- **No `zpool` command typed by hand,** not even one that reads. No `zfs destroy`, `zfs rollback` or `zfs receive -F` against a real pool. While developing, use file-backed pools or the doubles.
- **Never touch** the old pool `zmag`, the orphan mag folders, `/etc/multipath.conf`, the snapshots and backups named in the test plans, or a drive a plan does not name.
- **sshd:** serval has the `Match User magvaultreader` block, put in by Courage. Nobody else changes `/etc/ssh` or `~magvaultclient/.ssh/authorized_keys`. elever's sshd is not changed.
- **Passwords** go only into Magvault's popup or its own hidden prompt. Never into a file (one exception, for serval's own test password: testing-guidelines §9), a log, a command line, a report or a chat. A private key made by the Key module is not kept once its screen is left.
- **No media files in the repository.** Fixtures are made by script.
- **No force push** to `dev2`, `dev` or `main`, and no branch deleted, unless he asks.
