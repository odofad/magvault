# Magvault Coding Rulebook

This is the standing rulebook for Magvault code. It exists to keep the codebase readable, predictable, and easy to change later.

Priority: **readable, predictable, and easy to modify**. Behaviour and safety rules in PLAN.md take precedence over style preferences when they conflict.

## 1. Tooling & Enforcement

- Run `cargo fmt` and `cargo clippy --all-targets -- -D warnings` before every commit.
- CI (when present) must fail on formatting or Clippy warnings.
- Prefer `#[expect(...)]` with a short comment over `#[allow(...)]` when suppressing a lint.
- Keep a `rustfmt.toml` if project-specific settings are needed. Default style is acceptable.
- Document the edition and minimum supported Rust version (MSRV) in `Cargo.toml` and the README.

## 2. Project Structure

Prefer **vertical slices** (by domain) while the project is still evolving.

```
src/
  main.rs          # thin entry point only
  lib.rs           # re-exports + module declarations (add when useful for tests)
  error.rs         # shared error types
  config.rs        # path and config loading
  logging.rs       # logging helpers
  ingest/
  encoder/
  library/
  ...
```

- `main.rs` should stay short: parse arguments, set up logging, dispatch into library code.
- Domain logic lives in modules that can be tested without the TUI or CLI.
- TUI code is thin: it renders state and sends events. Business rules do not live in view functions.
- Extract a shared helper the **second** time it is needed, not the first.
- Do not create a multi-crate workspace until there is a clear reason (compilation time, ownership boundary, or reuse outside the binary).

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

| Layer | Approach | Rationale |
|-------|----------|-----------|
| Domain / library modules | `thiserror` enums | Callers and tests can match on specific failures |
| CLI / TUI / top-level | `anyhow` + `.context()` | Easy to add human-readable context for the operator and logs |
| Tests | `anyhow` or `unwrap`/`expect` | Fine |

Rules:
- Prefer `?` for propagation.
- Avoid `unwrap()` and `expect()` outside tests and true invariants.
- When using `expect`, the message must state the invariant.
- Add context at boundaries (file I/O, external commands, database) so logs are useful.
- Document error conditions on public functions (`# Errors` section).
- Never panic on operator error, missing files, permission problems, or external tool failures.

## 5. Ownership & Borrowing

- Take `&str`, `&Path`, `&[T]` when the function does not need to store the value.
- Take ownership when the value is stored or transferred.
- Do not add `.clone()` just to satisfy the borrow checker. Restructure first. If a clone is intentional, make it obvious.
- Prefer iterators over manual index loops when the intent is clearer.

## 6. Documentation

- Module-level docs (`//!`) for any non-trivial module: what it does, key invariants, and when not to use it.
- Public functions and types: first sentence roughly 15 words or fewer (becomes the summary).
- Include `# Errors` when the function returns `Result`.
- Document panics and safety requirements when they exist.
- Comments explain **why**, not what the code does. Especially useful for ordering constraints, lock files, hash-before-move rules, and “database wins” decisions.
- Prefer examples in docs for non-obvious public APIs. Use `?` in examples.

## 7. Testing

- Unit tests live next to the code (`#[cfg(test)]`).
- Integration tests live in `tests/`.
- Prefer testing invariants and contracts over implementation details.
- One focused test that would have caught a recent real bug is more valuable than broad coverage of happy paths.
- e2e tests are good for end-to-end flows; keep them from becoming the only safety net.
- Test helpers should not hide important setup (paths, config, temporary directories).

## 8. Change & Extensibility

- Prefer adding a new function or module over modifying a large existing one when the change is orthogonal.
- Keep the public surface of a module small. Internal details stay private.
- When behaviour documented in `PLAN.md` or phase docs changes, update the docs in the same change.
- Closed phases (Phase 0, Phase 1) are treated as stable contracts. Changes to their observable behaviour need an explicit note.
- Extract shared logic when a second caller appears, not before.
- Avoid deep trait hierarchies and heavy generics until there is a clear need. Concrete types are easier to read and change.

## 9. Logging & Observability

- Use structured logging (not raw `println!` in production paths).
- Log refusals, integrity problems, and operator-visible failures with enough context to diagnose later.
- Distinguish operator-facing messages from internal diagnostics.
- Temporary or debug logging should be easy to remove or gate.

## 10. Unsafe & External Commands

- Minimise `unsafe`. Every `unsafe` block needs a comment explaining the safety invariant.
- Prefer safe wrappers around external tools (rsync, ffprobe, zfs, etc.).
- Validate inputs before passing them to external commands.
- Treat filesystem and process output as untrusted.
- Run external tools with `LC_ALL=C` when their output is parsed.

## 11. Dependencies

- Add a dependency only when it earns its place.
- Prefer well-maintained crates with clear ownership.
- Pin versions in `Cargo.lock`.
- Review the features enabled for each dependency.

## 12. Checklist Before Merging

- [ ] `cargo fmt` and `cargo clippy` clean
- [ ] New public items have short docs and error notes where relevant
- [ ] No new `unwrap`/`expect` outside tests/invariants
- [ ] Domain logic is testable without the TUI
- [ ] Relevant `PLAN.md` or phase docs updated if behaviour changed
- [ ] Shared helpers extracted only when there is a second user

---

Sources: Official Rust API Guidelines, Rust Style Guide, Microsoft Pragmatic Rust Guidelines (2026), and community practice on error handling and application structure.
