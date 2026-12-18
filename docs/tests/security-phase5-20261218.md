# Security review of the Phase 5 code (18 December 2026)

**Status:** done on the code, alongside the Phase 5 hardware test (`docs/tests/plans/phase5-serval-20261216.md`). 7 findings fixed, 4 noted. No hardware was used.

**Code reviewed:** main up to `4734745` (the fixes). That is the Phase 5 code since the serval close-out at `9b5eca9`, and the health file built the same day:
- `magvault keys` and the key handover (`src/cli/keys.rs`, `src/keys/`);
- the zmag root actions and the sudo password on the terminal or stdin (`src/cli/zmags_root.rs`, `src/zmag/helper.rs`);
- the Profile Editor and `magvault profiles` (`src/profile_edit.rs`, `src/cli/profiles.rs`, `src/tui/server/profiles/`);
- `magvault logging`, `mags`, `exports`, `bins`, `logs` and `settings`, on the server and on a client through the gate (`src/cli/`);
- the health file, `status --check` and the gate's `health` (`src/health.rs`, `src/gate.rs`).

**How:** each path that takes outside input was read: arguments, stdin, files read back, the gate's commands, a client's settings. Each was checked against PLAN.md "Threat model" and the earlier reviews (2026-12-12, `zmag-security-78837b2-20261213.md`).

## Fixed

| # | Where | Finding | Fix |
|---|---|---|---|
| P5-S1 | `keys generate` | The private key was printed with `print!`. A pipe whose reader went away (`… \| ssh client 'cat > key'` that could not connect) ended Magvault after serve had added the public key: the key stayed added, neither handed over nor revoked. (Magvault sets SIGPIPE to its default at start, so the write killed it without a word; this review first said it panicked.) | Written as bytes with `write_all`, with SIGPIPE ignored for that write, so a closed pipe is an error (EPIPE) that takes the "discarded, its public key is revoked" path. Tests: a closed writer (unit); a pipe whose reader has gone (e2e phase 1). |
| P5-S2 | key generation | ssh-keygen's files were made in `/dev/shm`, or in the temp folder (on disk) when there was no `/dev/shm`. | `/dev/shm` only; without it no key is made. |
| P5-S3 | `magvault authorized-keys` | The key lines for sshd took the stored type and data without checking them again, so a hand-edited `client-keys.txt` could put any text into a key line. The file is the admin's (0640), so it was not reachable by others. | Only lines that parse as public keys Magvault accepts are printed. Test: a planted `restrict,command=…` line is left out. |
| P5-S4 | `magvault profiles show/set/copy/delete <id>` | The id was used as a file name unchecked. `../x` reached `.cam` and `.enc` files outside the profile folders, as far as the admin's own rights go. The screen lists files, so it was not affected. | The id is checked (`profiles::valid_id`) first. Test: `../…`, `a/b` and an empty id are refused. |
| P5-S5 | `magvault logging`, `bins`, `zmags` | Lines were printed without escaping control characters, unlike the other commands. Card file names and logging values are already clean (ingest refuses control characters, `check_card_field`). But names under `bins` will come from people once Samba users can drop files there (D38). | Printed through `util::esc`, as everywhere else. |
| P5-S6 | zmag root actions, password on stdin | The line read from stdin was copied into a `Secret` (wiped on drop), but the line itself was not wiped. | Read straight into a `Secret`. |
| P5-S7 | the gate's `health` (built 18 December) | The path came from `MAGVAULT_HEALTH_FILE`, which an SSH client can set where sshd's `AcceptEnv` allows it. The gate would then read and return any file that began like a health file. | The gate reads only `/run/magvault/health` (`cbaab57`). |

## Noted, not fixed

| # | Where | Finding | Suggested |
|---|---|---|---|
| P5-N1 | `keys generate` on a terminal | Ctrl+C at "Is it saved on the client?" ends the program with the public key added. Its private key was only ever on the screen (not kept on the server), so nobody else has it, but the key is not revoked. Low. | On a terminal, add the public key only after the admin confirms, so an interrupted run has added nothing. It changes what the admin sees after `n` (P08 step 4 of the serval plan), so it should come after the Phase 5 run. |
| P5-N2 | Logging and export requests | Accepted from the producer spool as well as the admin's (by design: the producer logs and exports). | Nothing now. D41 adds claims, which serve enforces for clip logging (D42). |
| P5-N3 | `magvault keys` generated on the server | The private key passes through ssh-keygen's files in `/dev/shm` for the moment it takes, then lives only in memory. | Accepted (PLAN "Key module"). Phase 10 (D32) reviews key handling again. |
| P5-N4 | `magvault settings set` (client) | Not a finding: the client's `server_host` and `server_user` are already checked (no leading `-`, only host and user characters), so they cannot become ssh options. | — |

Already as the threat model says, checked again:
- admin-only actions (keys, settings, zmags, encoder) are taken only from the admin's 0700 spool, whoever writes the request (S2);
- request files are read without following links (one link, not a symlink);
- the sudo password never goes into a file, a log or a command line;
- `--out` refuses an existing file and writes 0600 with `create_new`;
- the gate's refusals are logged.

## Tests

Fast suite, contract and full suite pass with the fixes. New unit tests: `cli::keys::a_key_that_cannot_be_written_out_is_an_error_not_a_panic`, `keys::sshd_gets_each_key_…` (the planted line), and `cli::profiles` (bad ids).
