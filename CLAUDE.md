# Working on Magvault

- **Work on `dev2`.** `main` is the public tree, made from `dev` by `scripts/publish-main.sh`; never commit to it by hand (PLAN.md D59). The README and the public documents (the list is in that script) name no machine, test report or decision number.
- **Read `STATUS.md` first:** where the work stands, what is next and what waits for the owner. Keep it to one page, and bring it up to date in the same push as the work.
- Start with `PLAN.md` (requirements, design, decisions) and `docs/architecture.md`.
- Before writing code, read the **Owners table** in `docs/architecture.md` ("Owners: where each thing lives"). Go through each thing's owner; never around it. A change that adds or moves an owned thing updates its row in the same commit (coding rulebook §2).
- House style: `docs/coding-rulebook.md`, `docs/commit-rulebook.md`, `docs/testing-guidelines.md`. Plain, short sentences. One logical change per commit.
- Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `tests/run.sh fast` (unit tests, e2e, `tests/compliance.sh`). `dev2` takes code only after `tests/run.sh full` as root passed on that very commit; for documents alone the fast one is enough. How to run them on the test client: testing guidelines §8.
- Install the pre-push hook once per clone: `git config core.hooksPath tests/hooks`.
- No compliance count may rise. When one goes down, lower the baseline in the same commit (`tests/compliance.sh --update`). A new measure is added to `tests/compliance-baseline.txt` by hand, with its row in the Owners table. A measure widened to count what it missed is recounted: set its baseline by hand to the new count in the same commit, naming the old and new counts (PLAN.md D47).
- Contract golden files change only with `tests/contract/run.sh --update`, and the commit names the behaviour change.
- One best way, few choices: a setting or a question only when the person's answer really matters (PLAN.md D62). The app never makes a user type a command it can run itself.
- Decisions go into `PLAN.md` with their date. Open points are the owner's to decide: ask, don't guess.
- No commits to the branch under test, and no publishing to `main`, during an open hardware test (testing guidelines).

## Bug reports and test results

- Bots report bugs as Forgejo issues labelled `bot` + `bug`, never as GitHub issues.
- Each failed test step becomes one Forgejo issue labelled `test-failure`, with the plan step id, commit and host, and a link to the evidence.
- Full test reports, screenshots and logs go to odofad/test-evidence, never into the code repo or the issue.
- Fixes reference the issue (`fixes #N`).
- Work goes to dev2, never directly to dev or main.

## Git

- A batch is one side branch cut from `dev2`: `build/<topic>` for the builder, `small/<topic>` for the assistant builder. It is pushed to Forgejo after the fast suite (PLAN.md D78).
- The assistant runs the full suite on that commit, the reviewer reads it, and the assistant pushes it to `dev2` as a plain fast-forward. When `dev2` moved, the branch is brought up to date and tested again. A side branch is deleted once it landed.
- Never to GitHub, never forced to `dev2`, and no other branch is deleted unless the owner asks.
- `dev` takes stable code only: one squashed commit without the test evidence, keeping `dev`'s `.gitignore`, through a pull request. The assistant builder merges it once the tests pass (PLAN.md D62, D78). Never during an open hardware test.
- `fixes #N` on `dev2` does not close an issue; close it on Forgejo. Forgejo has no runner: do the steps of `.github/workflows/junk-check.yml` by hand.
- No media files in the repository. Fixtures are made by script.
- `odofad/MagPlay` and `odofad/Vitalstatistix` are read only from here. MagPlay asks in its `docs/magvault-questions.md`; the answers go into `docs/magplay-answers.md`. MagStudio's `docs/server-layout.md` and `docs/event-folder.md` are locked: only the owner changes them.

## Hard limits (the owner's)

- A hardware test on the test server needs its plan first, but no yes of its own (owner, 26 December 2026; before, each test needed one). The bot on the test client runs all of it alone. The owner is told before a test that wipes a drive.
- **Machines are named by their role**, in every file and commit here; so are people. Which machine is which: `magvault/machines.md` in the `test-evidence` repository.
- **Tests run on the test client and the test server only,** with one exception (owner, 2 January 2027, D87): the alpha server. Nothing runs there before its setup with the owner, no practice install either; that setup follows a plan the owner has said yes to. After it, and until the staff sessions end, the assistant builder may run planned Magvault tests on its six data drives without asking each time: each has its own written plan first, as on the test server, the owner is still told before a test that wipes a drive, and nothing destructive runs on drives that hold real footage. Magvault's own installer sets it up and may erase those six drives; nothing is set up by hand, and the system drive is never erased or repartitioned. Its remote access and the services the owner keeps stay running. When the staff sessions end, the access is removed and the machine is out of bounds again. The test server was pulled offline on 2 January 2027, and tests are now based on the alpha server, within the limits of this exception; the rules here about the test server and its own system stay, for when it returns. Every other use of the alpha server is out of bounds, and so are test machine A, the production hosts and the test server's host OS. On the test server only `wildraid/magvault` was opened for tests, not the rest of that pool or its drives.
- **Only zmag-06 may be wiped on the test server,** by a full test, through its plan's drive check. No test points an erasing command at another drive, not even to see it refused. The six data drives of the alpha server are the one exception, in the runs that D87 allows.
- **No `zpool` command typed by hand,** not even one that reads. No `zfs destroy`, `zfs rollback` or `zfs receive -F` against a real pool. While developing, use file-backed pools or the doubles.
- **Never touch** the old pool `zmag`, the orphan mag folders, `/etc/multipath.conf`, the snapshots and backups named in the test plans, or a drive a plan does not name.
- Nobody changes `/etc/ssh` or `~magvaultclient/.ssh/authorized_keys` on the test server but its admin. The alpha server's sshd is not changed by hand; the files that Magvault's installer writes for its own accounts in the runs that D87 allows are the only change.
- **Passwords** go only into Magvault's popup or its own hidden prompt. Never into a file (one exception, for the test server's own test password: testing guidelines §9), a log, a command line, a report or a chat.
