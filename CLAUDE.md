# Working on Magvault

- Start with `PLAN.md` (requirements, design, decisions) and `docs/architecture.md`.
- Before writing code, read the **Owners table** in `docs/architecture.md` ("Owners: where each thing lives"). Go through each thing's owner; never around it. A change that adds or moves an owned thing updates its row in the same commit (coding rulebook §2).
- House style: `docs/coding-rulebook.md`, `docs/commit-rulebook.md`, `docs/testing-guidelines.md`. Plain, short sentences. One logical change per commit.
- Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `tests/run.sh fast` (unit tests, e2e, `tests/compliance.sh`). Before every push: `tests/run.sh full`.
- Install the pre-push hook once per clone: `git config core.hooksPath tests/hooks`.
- No compliance count may rise. When one goes down, lower the baseline in the same commit (`tests/compliance.sh --update`). A new measure is added to `tests/compliance-baseline.txt` by hand, with its row in the Owners table. A measure widened to count what it missed is recounted: set its baseline by hand to the new count in the same commit, naming the old and new counts (PLAN.md D47).
- Contract golden files change only with `tests/contract/run.sh --update`, and the commit names the behaviour change.
- Decisions go into `PLAN.md` with their date. Open points are the owner's to decide: ask, don't guess.
- No commits to `main` during an open hardware test (testing guidelines).
