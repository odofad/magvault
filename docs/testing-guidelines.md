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
| e2e | Existing shell scripts (`tests/e2e.sh`, `tests/e2e-phase1.sh`) | Full CLI flows, file formats, logs, exit codes, database schema | Full suite before push / end of wave |
| Hardware | elever (server) / rafiki (client), real cards, USB disks and zmag drives | Card discovery, field sets, real rsync, sudo helper, multi-reader, ZFS | After touching ingest, serve, encoder, zmags or root helper |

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

## 6. External tools, I/O and time

- System calls and external tools that have side effects should be mockable for unit tests (Microsoft M-MOCKABLE-SYSCALLS). The shared external-tool runner from the compliance plan is the place to do this.
- Unit tests must not require a real rsync, ffprobe, or network. Use the stand-in or a labelled double.
- Poll instead of fixed sleeps. A fixed sleep is only acceptable when the test documents why polling cannot work.
- Long-running tools in tests get a timeout.

## 7. e2e and behaviour recording

- The behaviour-recording script (Wave 0 of the compliance plan) is the reference for CLI output, exit codes, log lines, file formats and database schema.
- Changing log wording, exit codes or file formats must update the reference copies and the docs in the same change.
- e2e tests are good for end-to-end flows. They must not be the only safety net for logic that can be unit-tested.
- Split the e2e scripts by area when the compliance plan reaches Wave 7. Until then, keep them as they are.

## 8. Fast suite vs full suite

From the accepted compliance plan (Q3):

- **Fast suite** (~2 min): formatting, Clippy, unit tests, Phase 0 e2e, behaviour check. Runs before every commit.
- **Full suite**: everything above plus Phase 1 as root. Runs before every push and at the end of each wave.

The fast suite must still fail on any change to log wording, exit codes, or file formats.

## 9. Hardware retests

A hardware retest on elever (and rafiki when client paths are involved) is required after touching:

- ingest
- serve / the gate
- the encoder
- the root helper

The retest covers the real paths named in `docs/test-checklist.md` and the phase docs. Machine-only tests are not a substitute.

## 10. Test functions and files

- Test functions are exempt from the 60/100-line function length limit in the rulebook (accepted Q6).
- Test files still split at about 800 lines.

## 11. What not to do

- Do not add `thiserror` or `anyhow` just to make tests easier. Use the `ErrorKind` from the rulebook.
- Do not cache a failure in a test double that production code would re-check (the cached “ffmpeg not found” defect).
- Do not write tests that only pass because they copy a value from the implementation under test.
- Do not leave a hardware bug without a regression test.

## 12. Checklist for a new or changed test

- [ ] Tests a contract or observable behaviour, not an implementation detail
- [ ] Named so the failure explains the contract
- [ ] Uses `ErrorKind` (or exit code) rather than message text
- [ ] Setup is visible; doubles are labelled
- [ ] Polls instead of sleeping, or documents why not
- [ ] Runs in the fast suite if it is a unit test
- [ ] Regression test exists if this is a hardware-bug fix
- [ ] Log / format / exit-code changes are reflected in the behaviour reference and docs
