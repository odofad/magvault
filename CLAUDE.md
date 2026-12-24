# Working on Magvault

- **Work on `dev2`.** `main` is the public tree, made from `dev` by `scripts/publish-main.sh`; never commit to it by hand (PLAN.md D59). The README and the public documents (the list is in that script) name no machine, test report or decision number.
- Taking over from another session? `HANDOVER.md` says where the work stands and what waits for what.
- Start with `PLAN.md` (requirements, design, decisions) and `docs/architecture.md`.
- Before writing code, read the **Owners table** in `docs/architecture.md` ("Owners: where each thing lives"). Go through each thing's owner; never around it. A change that adds or moves an owned thing updates its row in the same commit (coding rulebook §2).
- House style: `docs/coding-rulebook.md`, `docs/commit-rulebook.md`, `docs/testing-guidelines.md`. Plain, short sentences. One logical change per commit.
- Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `tests/run.sh fast` (unit tests, e2e, `tests/compliance.sh`). Before every push: `tests/run.sh full`.
- Install the pre-push hook once per clone: `git config core.hooksPath tests/hooks`.
- No compliance count may rise. When one goes down, lower the baseline in the same commit (`tests/compliance.sh --update`). A new measure is added to `tests/compliance-baseline.txt` by hand, with its row in the Owners table. A measure widened to count what it missed is recounted: set its baseline by hand to the new count in the same commit, naming the old and new counts (PLAN.md D47).
- Contract golden files change only with `tests/contract/run.sh --update`, and the commit names the behaviour change.
- Decisions go into `PLAN.md` with their date. Open points are the owner's to decide: ask, don't guess.
- No commits to the branch under test, and no publishing to `main`, during an open hardware test (testing guidelines).

## Bug reports and test results

- Bots report bugs as Forgejo issues labelled `bot` + `bug`, never as GitHub issues.
- Each failed test step becomes one Forgejo issue labelled `test-failure`, with the plan step id, commit and host, and a link to the evidence.
- Full test reports, screenshots and logs go to odofad/test-evidence, never into the code repo or the issue.
- Fixes reference the issue (`fixes #N`).
- Work happens on dev2, never directly on dev or main.
