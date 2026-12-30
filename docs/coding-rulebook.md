# Magvault Coding Rulebook

This is the standing rulebook for Magvault code. It exists to keep the codebase readable, predictable, and easy to change later.

Priority: **readable, predictable, and easy to modify**. Behaviour and safety rules in PLAN.md take precedence over style preferences when they conflict.

## 1. Tooling & Enforcement

- Run `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` before every commit.
- CI (when present) must fail on formatting or Clippy warnings.
- `tests/hooks/pre-push` runs the quick checks (formatting, Clippy, the unit tests, `tests/compliance.sh`) before every push. Install it once per clone: `git config core.hooksPath tests/hooks`.
- Prefer `#[expect(...)]` with a short comment over `#[allow(...)]` when suppressing a lint. `#[expect]` needs Rust 1.81.
- Use a `rustfmt.toml` with `max_width = 120` and `use_small_heuristics = "Max"` so existing long lines are not needlessly reflowed.
- Set `rust-version = "1.89"` in `Cargo.toml`: the code uses `File::lock` (stable in 1.89), and ratatui 0.30 itself needs 1.88. (Corrected in rework wave 0; an earlier draft said 1.82.) Clippy's `incompatible_msrv` lint checks it. Document the edition and MSRV in the README.

## 2. Project Structure

Prefer **vertical slices** (by domain) while the project is still evolving. Modules move to that layout gradually, as part of the audit steps, not all at once.

```
src/
  main.rs          # thin entry point only
  lib.rs           # re-exports + module declarations
  error.rs         # shared error types
  config.rs        # path and config loading
  log.rs           # logging helpers
  ingest/
  encoder/
  ...
```

- `main.rs` should stay short: parse arguments, set up logging, dispatch into library code.
- Domain logic lives in modules that can be tested without the TUI or CLI.
- TUI code is thin: it renders state and sends events. Business rules do not live in view functions.
- The command line does not use TUI code, other than starting a TUI. What both show (the zmag, Logging and Library reads, wire words, log lines) lives in the domain module (`zmag::view`, `cliplog::view`, `library::gate`, `projects::jobcard`), and both front ends import it from there. `cli_uses_tui` counts the exceptions, and stays at 0.
- When you would write the second copy of a helper, extract it instead. The server TUI already showed why copying is worse.
- Every thing with one owner is a row of the **Owners table** in `docs/architecture.md` ("Owners: where each thing lives"): the thing, the one module that owns it, what everyone else uses, and the check that fails when someone goes around the owner.
  - Read the table before adding code that touches one of its things. Go through the owner; never write a second way around it.
  - A change that adds such a thing (a table, a wire word, a shared screen part, a vocabulary) adds its row in the same commit, with a compliance measure or a test when one can be written, else "review only".
  - A change that moves an owner updates its row in the same commit.
  - A new compliance measure gets its row (or a place under "Checks with no single owner") in the same commit. `tests/compliance/owners.py`, run by `tests/compliance.sh`, fails when the table and the baseline do not name the same measures, or when the table names a test that no longer exists.
- Do not create a multi-crate workspace until there is a clear reason (compilation time, ownership boundary, or reuse outside the binary).
- The root helper is an exception. It stays standalone and does not depend on the library. It compiles five files of the main tree into itself (`#[path]`): the rules `shared/rules.rs` and `shared/zmag_rules.rs`, and `cmd.rs`, `error.rs` and `sys.rs`. Each of these says at its top that it runs as root too; a change there is a change to the root binary.

## 3. Naming & Style

Follow the official Rust Style Guide and API Guidelines:

- Types, traits, enums: `UpperCamelCase`
- Functions, methods, modules, variables: `snake_case`
- Constants: `SCREAMING_SNAKE_CASE`
- Conversion methods: `as_` (cheap borrow), `to_` (expensive/owned), `into_` (consumes self)
- Getters: no `get_` prefix
- Prefer methods over free functions when there is a clear receiver
- Use newtypes for domain distinctions that matter (`MagId`, `ProjectName`, `JobId`) when the distinction prevents bugs
- Avoid boolean parameters that are hard to read at the call site; prefer an enum or named struct

## 4. Error Handling

Use the standard library. Do not add `thiserror` or `anyhow` (§11).

- Add an `ErrorKind` enum to the existing `error.rs`. Keep its `.ctx()` for human context.
- Callers match on the kind, not the message text.
- Prefer `?` for propagation.
- Avoid `unwrap()` and `expect()` outside tests and true invariants. When using `expect`, the message must state the invariant.
- Add context at boundaries (file I/O, external commands, database) so logs are useful.
- Document error conditions (`# Errors`) on the domain modules' public API, or on what `lib.rs` exports. `pub` mostly means visible to other modules; do not require docs on every `pub` item.
- Never panic on operator error, missing files, permission problems, or external tool failures.
- Never match errors by their message text.
- Never decide by our own words either: a status line, a refusal, a title or a progress label is for people. What the code needs to know travels as a type (an enum, an id, a field). `text_decisions` counts the comparisons that remain, and may only go down.
- A read that fails is never an answer. Only a missing file (`NotFound`) may mean "empty", "off" or "not there"; any other error is passed on or said, never turned into a default with `unwrap_or_default()`, `unwrap_or(…)` or `.ok()`. The 2026-12-19 audit found about twenty of these, three of which changed data. `read_errors_as_defaults` counts the reads whose error becomes a default in the same statement, and the count may only go down. A deliberate default (a root check that fails closed, a best-effort label) keeps a comment saying why.
- A file that is read and written back whole is changed with `textfile::rewrite` (locked; never written over when it cannot be read, or is in a newer version).

## 5. Ownership & Borrowing

- Take `&str`, `&Path`, `&[T]` when the function does not need to store the value.
- Take ownership when the value is stored or transferred.
- Do not add `.clone()` just to satisfy the borrow checker. Restructure first. If a clone is intentional, make it obvious.
- Prefer iterators over manual index loops when the intent is clearer.

## 6. Documentation

- Module-level docs (`//!`) for any non-trivial module: what it does, key invariants, and when not to use it.
- Public functions and types on the domain API: first sentence roughly 15 words or fewer (becomes the summary).
- Include `# Errors` when the function returns `Result` and is part of the domain public API (see §4).
- Document panics and safety requirements when they exist.
- Comments explain **why**, not what the code does, and not history. No hardware-test dates in comments. Especially useful for ordering constraints, lock files, hash-before-move rules, and “database wins” decisions.
- Prefer examples in docs for non-obvious public APIs. Use `?` in examples.

## 7. Testing

- Unit tests live next to the code (`#[cfg(test)]`).
- Integration tests live in `tests/` and use the library; the e2e scripts cover the command line.
- Prefer testing invariants and contracts over implementation details.
- One focused test that would have caught a recent real bug is more valuable than broad coverage of happy paths.
- A regression test for every bug found in a hardware test.
- e2e tests are good for end-to-end flows; keep them from becoming the only safety net.
- Poll instead of fixed sleeps.
- Test doubles are labelled as such.
- Test helpers should not hide important setup (paths, config, temporary directories).
- The fast suite (`tests/run.sh fast`) runs before each commit, the full suite (`tests/run.sh full`, as root) on a side branch before its code goes to `dev2`.
- A hardware retest after touching ingest, serve, the encoder or the root helper.

## 8. Change & Extensibility

- Prefer adding a new function or module over modifying a large existing one when the change is orthogonal.
- Keep the public surface of a module small. Internal details stay private.
- When behaviour documented in `PLAN.md` or phase docs changes, update the docs in the same change.
- Closed phases (Phase 0, Phase 1) are stable contracts for observable behaviour: CLI output, log lines, file formats, the database schema and exit codes. A refactor that changes none of these needs no special note. Refactoring is allowed.
- When you would write the second copy of a helper, extract it instead.
- Avoid deep trait hierarchies and heavy generics until there is a clear need. Concrete types are easier to read and change.
- Keep formatting, refactoring and feature changes in separate commits.

## 9. Logging & Observability

- All logging goes through `log.rs`: level, module, message.
- Log lines are a contract. Changing their wording means updating the docs and tests in the same change.
- Operator output uses `say!` / `out!`, never `println!` in core code.
- Log refusals, integrity problems, and operator-visible failures with enough context to diagnose later.
- Distinguish operator-facing messages from internal diagnostics.
- Temporary or debug logging should be easy to remove or gate.

## 10. Unsafe & External Commands

- Minimise `unsafe`. Every `unsafe` block needs a comment explaining the safety invariant.
- Prefer safe wrappers around external tools (rsync, ffprobe, zfs, etc.).
- Validate inputs before passing them to external commands.
- Treat filesystem and process output as untrusted.
- No shell. Stop child processes as a group. Give long-running tools a timeout.
- Run external tools with `LC_ALL=C` when their output is parsed.

## 11. Dependencies

- Add a dependency only when it earns its place. There are three on purpose: `ratatui`, and for the photos in Logging `ratatui-image` (draws a picture in the terminal) and `image` (reads the JPEG previews; its `jpeg` feature only). `tests/third-party.sh` lists what they bring.
- Prefer well-maintained crates with clear ownership.
- Pin versions in `Cargo.lock`.
- Review the features enabled for each dependency.

## 12. Data Integrity

- Write to a temp file, then rename.
- Stage on the same filesystem as the mags.
- Hash before moving, verify before deleting.
- Reconcile reports problems and never fixes them.
- The database wins over the mag card.

## 13. One Write Path

- Every server write is a request that serve applies and logs, and serve checks who is allowed.
- The TUI and the CLI run the same code.

## 14. Typed Vocabulary

- No string literals for states, kinds, actions or meta keys.
- SQL gets them from an enum's `as_str()`.

## 15. Database

- Each table has one owning module.
- No SQL in the TUI or CLI.
- Transactions go through one helper.
- Rows are read into named types, not by column position.
- A schema change means a version bump, a migration and a docs update.
- Don't ignore errors: `let _ =` only for best-effort cleanup, with a comment, and never on database state writes.

## 16. Trust Boundaries

- The gate, the root helper and spool requests validate every input.
- Never log secrets.

## 17. File Formats

- A version line at the top.
- A round-trip test.
- Control characters escaped on screen and in the log.

## 18. Size Limits

- Aim for functions under about 60 lines.
- Split anything over 100 (or explain why not).
- Split files over about 800 lines.

## 19. Global State

- Only the documented globals (output sink, log, tool paths).
- Never cache a failure: the cached “ffmpeg not found” is the audit's defect D1.

## 20. TUI

- One shared set of widgets.
- Popups sized from wrapped lines.
- Every TUI action has a CLI equivalent.
- A list moves through `tui::nav`, so every list takes the same keys (`list_moves_by_hand`).
- The shared keys (F1, `?`, `d`) are handled once, in the shared key layer, never in a screen (`shared_keys_in_screens`, 0).
- The server TUI sends requests to serve only through its tracker; a key that would send while a batch waits is refused with the one message (`requests_outside_tracker`, 0).
- A help text has no closing line of its own; the popup adds it.

## 21. Checklist Before Merging

- [ ] `tests/run.sh fast` passed for every commit; `tests/run.sh full` before the code goes to `dev2`
- [ ] `cargo fmt` and `cargo clippy` clean
- [ ] No new string literals for states, kinds or actions
- [ ] Log or format wording changes are reflected in the docs and tests
- [ ] New domain public items have short docs and error notes where relevant
- [ ] No new `unwrap`/`expect` outside tests/invariants
- [ ] Domain logic is testable without the TUI
- [ ] Relevant `PLAN.md` or phase docs updated if observable behaviour changed
- [ ] When a second copy of a helper would be written, it was extracted instead
- [ ] `tests/compliance.sh` passes (no count rose; a lowered count is lowered in the baseline; a widened measure is recounted by hand, PLAN.md D47)
- [ ] Nothing goes around an owner in the Owners table; a new owned thing, or a moved one, has its row

---

Sources: Official Rust API Guidelines, Rust Style Guide, Microsoft Pragmatic Rust Guidelines (2026.6), and the Phase 0–2 audits.
