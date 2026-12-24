# Handover: Magvault, 24 December 2026, evening

For the next Claude session (Opus 5.6, on Duet). It says where the work stands, what waits for what, and what the owner has decided about how to work. The rules themselves are in `CLAUDE.md` and `docs/`; where this file and those differ, those win. Delete this file, or write it anew, once it is out of date.

**The owner** is Wium (GitHub `odofad`), in South Africa (UTC+2). He decides; you build, push, write the test plans and the prompts for the test bots.

## 1. Where it stands

| | |
|---|---|
| `dev` | Everything. All work goes here. The full suite passed at `29d9e80`; after that only reports and documents were added |
| `main` (`aca7d76`) | Still the old full tree. **A hardware test may be running from it: do not push to it yet** (§2) |
| `main-preview` (`a97a313`) | What `main` will become: 294 files, no tests, no plan. Made by `scripts/publish-main.sh` |

Built today, all on `dev`:
- fixes of the sshd test on serval (`b995a0a`);
- the new proxies, by MagPlay's proxy sheet (`5e172ef`, PLAN D54 and D58);
- every 320p proxy encoded again with one key or command (`6b1fd06`, D53);
- the public tree and its README (`ef1ebb9`, `c355abd`, `29d9e80`, D59);
- every test report brought onto `dev` (`b3e3c04`).

Phases 0 to 5 and 7 are closed. Phase 8a (the plumbing) is built but for the leftovers in §4. PLAN.md, "Decisions at a glance", has every decision and where it stands.

## 2. What everything waits for

**The hardware test of the new proxies on serval.** Plan: `docs/tests/plans/proxies-serval-20261224.md`. It tests the head of `main` (`aca7d76`), which has `6b1fd06`.

- **Not known:** whether it has started. At 21:18 on 24 December there was no report branch. The owner was asked and has not said. Look for `origin/claude/proxies-serval-…`, then ask him.
- **Why it matters:** the graphics card's ffmpeg line has never run. The CPU's line is checked with FFmpeg 6.1.1 and 9.0.2; serval's own FFmpeg 8 is not. The step most likely to fail is full-range colour on the card (S03.3): `scale_vaapi=…:out_range=tv` depends on the driver.
- **If the card's line fails,** a clip falls back to the CPU profile with a WARN, so no proxy is lost.

**When the report comes:**
1. Read it, fix the findings on `dev`, and bring the report and its evidence into `dev`.
2. Run `scripts/publish-main.sh main-preview "<message>"`, check the result (§5), and push it to `main` as one normal commit. **The owner has said yes to this** (24 December), once the test is finished. No history is rewritten, no force push.
3. Tell MagPlay that the proxies can be relied on: `docs/magplay-answers.md`, section I, says "do not count on them" until this test has passed.
4. Mark D58 in PLAN.md as tested.

**If the owner says that the test has not started,** `main` can be switched first. Then the plan and the prompts must name `dev` and its commit in place of `main`, as the plan is not on the public tree.

The two prompts he was given, to give again if he asks:

```
[Courage] Prepare serval for the Magvault proxy test. Plan: docs/tests/plans/proxies-serval-20261224.md on main in odofad/magvault, section "What Courage makes ready".
1. Check that the account mvtestask still exists: system account, no home, /usr/sbin/nologin, in no group but its own. Make it again if it is gone.
2. Load magvault's sudo password into the tmux server "pw" on claude_vm, buffer "mvpw". Never put it in a file, a log, a command line or a chat.
3. Leave /etc/ssh as it is: the magvaultreader block stays. Change nothing else, and run no zpool command.
Report what you checked and what you changed.
```

```
[Claude bot on claude_vm] Run the Magvault hardware test in docs/tests/plans/proxies-serval-20261224.md (odofad/magvault, main). Read these first: /home/ubuntu/MAGVAULT_SERVAL_BRIEF.md, docs/testing-guidelines.md §9–§11, and the whole plan. Where they differ, the plan wins.
- Test the head of main and record the commit. It must include 6b1fd06.
- Run and check every step yourself, S00 to S07, in order. Obey "Allowed, and not" and "Stop at once if" to the letter. No zpool command at all, and no zfs command that writes.
- The password goes only into Magvault's popup or its own hidden prompt, from the tmux buffer mvpw. If the buffer or the account mvtestask is missing, stop and say so.
- S02 (the card's ffmpeg line) and S03.3 (full-range colour) matter most: give the evidence in full.
- No code changes and no commits to main. Put the report on its own branch, as the plan says, and commit no media files.
At the end give me the status line, the PASS/FAIL/SKIPPED counts, the findings and the branch name.
```

## 3. Open with the owner

- **serval's sshd and failed logins.** A program that keeps trying a revoked key can shut out every login from its machine for a while. Asked on 24 December: leave sshd as strict as it is? The advice given was yes. It holds nothing up.
- **A cold mag keeps its old proxies** when every proxy is encoded again; its job is re-queued by hand when the mag is back. He was told, and has not asked for more.
- **Later, his to start:** a private git server, where work and tests move to. `dev` and the report branches then leave GitHub. Until then **everything in this repository is public**, `dev` and its history too. The reports show LAN addresses, drive serials and how serval is set up.
- **elever:** the upgrade is his to do. Back up first. Rename a client key labelled `admin` or `producer`. Set `audio_bitrate: 48k` in both 320p profiles, as a server keeps its own profile files. Add `RestartPreventExitStatus=78` to serve's unit (`docs/formats.md`). Then `U` on the Encoder screen. The sshd block for reader keys goes in only when a program on another machine is ready to use it.
- **MagPlay's Q22** (a licence question) waits for a legal adviser.

## 4. What comes next

After the test, in this order unless he says otherwise. Ask before starting a new phase.

1. **Leftovers of Phase 8a:** the marks in the Library (D7), the states of an export that people removed or changed (D38), client lists taken from the catalogue (D42).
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

**How the owner likes it**
- Short answers in plain words, the result first. Put the questions together, numbered, each with a recommendation. He answers by number.
- He relays the test reports; read the report branch yourself. For each hardware test he wants a plan in `docs/tests/plans/` and two prompts ready to copy: one for Courage (root on serval) and one for the Claude bot on claude_vm.
- Open points are his: ask, don't guess. A decision goes into PLAN.md with its date.
- The app never makes a user type a command that the app can run itself.

## 6. Hard limits

These are the owner's, and still hold:

- **No commit to the branch under test, and nothing published to `main`, during an open hardware test.**
- **Tests run on claude_vm and serval only.** elever, dora and the production hosts are out of bounds, and so is serval's host OS. On serval only `wildraid/magvault` was opened for tests, not the rest of that pool or its drives. zmag-02 is used through Magvault only.
- **No `zpool` command typed by hand,** not even one that reads. No `zfs destroy`, `zfs rollback` or `zfs receive -F` against a real pool. While developing, use file-backed pools or the doubles.
- **Never touch** the old pool `zmag`, the orphan mag folders, `/etc/multipath.conf`, the snapshots and backups named in the test plans, or a drive a plan does not name.
- **sshd:** serval has the `Match User magvaultreader` block, put in by Courage. Nobody else changes `/etc/ssh` or `~magvaultclient/.ssh/authorized_keys`. elever's sshd is not changed.
- **Passwords** go only into Magvault's popup or its own hidden prompt. Never into a file, a log, a command line, a report or a chat. A private key made by the Key module is not kept once its screen is left.
- **No media files in the repository.** Fixtures are made by script.
- **No force push** to `dev` or `main`, and no branch deleted, unless he asks.
