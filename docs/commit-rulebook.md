# Magvault Commit Rulebook

Rules for commits to the Magvault repo. The coding rulebook and PLAN.md take precedence if behaviour is involved.

## 1. One change per commit

- A commit does one thing: a feature slice, a set of related fixes, a docs update, or a test-report addition.
- Formatting, refactoring and feature changes stay in separate commits (coding rulebook §8).
- Do not mix a behaviour change with an unrelated cleanup.

## 2. Subject line

- Imperative mood, present tense: "Add …", "Fix …", "Update …", "Move …".
- Roughly 50–72 characters. Hard limit 72.
- No trailing period.
- Lowercase after the colon if a scope is used; capitalise the first word otherwise.
- Scope is optional. Use it when it helps: `docs:`, `tests:`, `ingest:`, `encoder:`.

Examples:
- `Add testing guidelines based on Microsoft Rust guidance`
- `Fix encoder TUI cursor jumping after priority change`
- `docs: Phase 2 code audit at 694404b`
- `Slice 4 Encoder fixes from hardware test`

## 3. Body

- Required when the subject alone does not say why, or when the change is non-trivial.
- Blank line between subject and body.
- Wrap at ~72 characters.
- Explain why and what the operator or later phase sees, not a line-by-line diff.
- Bullet lists are fine for related fixes in one commit.
- Reference the audit item, defect or PLAN section when the change closes one (D1, E3, P5, Q3, etc.).
- For hardware-test fixes, name the commit that was tested and the machine.

## 4. What belongs in the same commit

- Code and the docs that describe its observable behaviour (phase notes, PLAN.md, test checklist).
- A log-wording or exit-code change and the tests and behaviour-reference copies that check it.
- A schema change, its migration and the docs update.
- A test-report file on its own is fine when no code changed.

## 5. What does not belong

- Secrets, keys, tokens, or local path.conf values that identify a real machine beyond the documented test hosts.
- Generated files that are already ignored (target/, large binary test data).
- A drive-by reformat of unrelated files.
- Comments that record history or hardware-test dates (coding rulebook §6).

## 6. Co-authors and trailers

- Human commits: no trailer required.
- When an agent wrote the change, add `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (or the agent that did the work) on its own line at the end.
- Do not invent other trailers unless a later tool requires them.

## 7. Before the commit

- Fast suite passes (unit tests, Phase 0 e2e, behaviour check) — coding rulebook §7 and testing guidelines §8.
- `cargo fmt` and `cargo clippy --all-targets -- -D warnings` are clean once the formatting-only commit has landed.
- No new string literals for states, kinds or actions.
- Relevant PLAN.md or phase docs updated if observable behaviour changed.

## 8. Push

- Push to `dev2` only when the full suite has passed (Phase 1 as root included) or the change is docs-only.
- Do not force-push `dev2`, `dev` or `main`. `main` is made from `dev` by `scripts/publish-main.sh` (PLAN.md D59).
- A hardware retest is required before the next feature slice when the commit touched ingest, serve, the encoder or the root helper.

## 9. Message examples

Feature:
```
Phase 2 Slice 4: Encoder

- serve runs one encoder job at a time
- 320p proxies land in proxies/db/<mag>/
- GPU falls back to CPU on failure
- Admin-only queue actions through serve

docs/phase2.md and the Phase 1 e2e cover the new path.
```

Fix from hardware test:
```
Slice 4 Encoder fixes from hardware test (5d6f535)

1. Cursor stays on the selected job after + / -
2. Encoder refusals are logged on every route
3. Ad-hoc picker lists real-project mags only

e2e covers each fix. docs/phase2.md lists them.
```

Docs only:
```
docs: add testing guidelines

Expands coding-rulebook section 7 with Microsoft Rust guidance
and the fast/full suite split from the compliance plan.
```
