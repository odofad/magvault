# Area D: command line, zmags, root helper, test tooling

Audited at `4608680`, read only. Every finding was checked in the code. Line numbers are at that commit.

## Summary

The command files are small and tidy. Most render through pure `*_lines()` functions with unit tests. The root helper checks its arguments carefully. The weak points are elsewhere:

- one config write can wipe `magvault.conf` (D1);
- the CLI reaches into the TUI for read-models, the gate's wire words and log formats (D2);
- request pre-checks and glue are copied between the CLI and the TUI (D3);
- adding a command means editing about ten places by hand (D4);
- the e2e split planned in Wave 7 has not happened. The scripts grew. Suite time is dominated by serve's fixed 2 s poll (D10, D11);
- the compliance ratchet undercounts several of its own rules (D13).

## Findings

### D1 (high). `zmag::set_auto_backup` can wipe `magvault.conf`

- `src/zmag/mod.rs:91-95` reads `magvault.conf` with `unwrap_or_default()`, sets one key and writes the whole file back atomically. If the read fails for any reason other than a missing file (permissions, I/O), the new file holds only `zmag_auto_backup: on|off`. Every other setting is lost: debug, encoder, log retention, producer keys.
- The two other read-modify-write callers do this correctly and return the read error: `src/config/roots.rs:115`, `src/config/client.rs:251`.
- `auto_backup()` (`src/zmag/mod.rs:76-84`) also turns a read error into `Off` without a word. The zmag worker calls it on every tick (`src/zmag/copy.rs:101`). So auto-backup can stop with no log line.
- The same key also has a typed home in `config::Settings` (`src/config/settings.rs:21, 67, 86`). That gives two parsers for one setting, and they can disagree on a bad value.
- **Fix:** treat `NotFound` as empty and return every other error. Read auto-backup through `config::Settings`. Log a WARN in the worker when the read fails. Add a test with an unreadable file. Size S.

### D2 (high). The CLI depends on TUI modules for domain data, the gate's wire words and log formats

- `src/cli/zmags.rs:11` and `src/cli/zmags_root.rs:10` load their data from `tui::server::zmag::data`. That file (`src/tui/server/zmag/data.rs`) has no ratatui imports. It is a domain read-model kept under `tui/`.
- `src/cli/logging.rs:15` uses `tui::server::logging::{load, load_clips, ClipRow, MagRow}`. Phase 7 rewrites this screen as a ratatui workflow, so the CLI will break with it or hold it back.
- `src/cli/library.rs:91` takes the gate's argument words for export requests from `tui::client::library::gate_args` (`src/tui/client/library.rs:110-116`). That is a wire protocol living in UI code. Lines 224 and 240 also use `proxy_of`.
- `src/cli/projects.rs:305, 309` take a client log line (a contract, rulebook §9) from `tui::client::jobcard_log_line` (`src/tui/client/mod.rs:49`).
- `src/cli/bins.rs:53`, `logging.rs:105` and `zmags.rs:248` use `tui::widgets::cut` for text output.
- **Fix:** move these items out of `tui/`:
  - `tui/server/zmag/data.rs` → `zmag::view`;
  - `tui/server/logging/data.rs` → `cliplog::view`;
  - `gate_args` → `library::gate`, next to the parser on the gate side;
  - `jobcard_log_line` → `projects::jobcard`;
  - `cut` → `util`.

  After that, `cli/` imports nothing from `tui::` except the two `run` entry points. A compliance measure (`tui::` in `src/cli/`) would keep it that way. Size M.

### D3 (medium). Request pre-checks and send-and-log glue are copied between the CLI and the TUI

- **Zmag copy check.** `src/tui/server/zmag/mod.rs:437-452` and `src/cli/zmags.rs:126-145` hold the same three refusals with the same wording.
- **Evict check.** `src/tui/server/zmag/mod.rs:313-327` and `src/cli/zmags.rs:148-156` repeat each other. Serve has a third version with different words: "evicting needs two" against "evicting needs copies on two different zmags" (`src/zmag/apply.rs:109`).
- **Library requests.** `src/tui/client/run.rs:253-260` and `src/cli/library.rs:90-99` both send through the gate and log `"{action}: …"` / `"{action} not applied: …"`. Each copy builds the line itself.
- **The word for a mag's state** exists three times, and the copies already differ:
  - `src/cli/library.rs:184-191`;
  - `src/tui/library/view.rs:50-64`;
  - `src/tui/server/zmag/data.rs:109-116`, which says "" for an online mag where the Library says "warm".
- Rulebook §2 and §13 ask for one copy. This is the drift that caused the Phase 2 popup bug.
- **Fix:**
  - `zmag::checks::{copy, evict, forget}(&ZData, …) -> Result<Request>`, used by both front ends;
  - `client::Transport::send_export(&Request, &Log)`, which sends and logs;
  - `MagStatus::word(on_server)` in `mag::store`.

  Size M.

### D4 (medium). Adding a command touches about ten places, including five hand-kept lists. One list has already drifted.

- **The places a new command touches:**
  1. `src/cli/mod.rs:6-26`: the `mod` list, plus the doc comment at lines 2-4.
  2. A match arm in `src/cli/server.rs:16-66` and/or `src/cli/client.rs:25-107`.
  3. The refusal list on the other side: `server.rs:63` and `client.rs:105`.
  4. `help.rs`: a line in `TOP`, the text constant, and an arm in `command()` (`:685-715`).
  5. The two lists in the `help.rs` tests (`:722-748`, `:759-786`).
  6. The refusal tests (`server.rs:165`, `client.rs:150`).
  7. New options in `FLAGS` / `VALUE_OPTIONS` (`src/cli/args.rs:17-71`).
  8. `tests/e2e-phase1.sh:95`.
  9. `docs/tui-cli-parity.md` and the entry-points table in `docs/architecture.md`.
- **Drift found:**
  - `client.rs:105` does not list `authorized-keys`. On a client it gets "unknown command" instead of "is a server command".
  - `FLAGS` lacks `--check`, `--context`, `--follow` and `-f`, which `status` and `logs` use. They work only because unknown options are kept. As a result, `--follow=x` is accepted.
  - The e2e help loop checks 12 of the 25 commands.
- Sub-actions have the same shape. Each group lists its actions twice: once in its match and again in a "wrong arguments" arm (`zmags.rs:65`, `library.rs:149`, `logging.rs:61`, `keys.rs`). `zmags_root.rs:16-31` adds a third list in `ACTIONS`.
- **Fix:** one table, `COMMANDS: &[Command { name, side: Server | Client | Both | NoConfig, summary, help, run }]`. It drives dispatch, the refusals, `TOP`, `command()` and the tests. Declare flags per command, and replace the global `FLAGS` with a test against that table. Size M.

### D5 (medium). The help text copies the TUI's key lists by hand and is already out of date

- `src/cli/help.rs:310` says the client dashboard has "s Settings (later phases)". The client Settings screen shipped in `241f22b` (2026-12-09). `src/tui/client/app.rs:369-376` already has the key table (`MENU`).
- The server part of `UI` (`help.rs:285-296`) repeats every screen's keys in prose.
- In the same vein, `src/init.rs:167` writes "served by the server in a later phase" into every new client `path.conf`. serve already publishes the cameras (`src/serve.rs:260`).
- Also stale: the assertion message in the `init.rs` test says "add new share/cameras/*.cam files to STARTER_CAMERAS", but `build.rs` generates that list.
- **Fix:** build the key lines of `magvault ui --help` from the `MENU` tables, or add a test that each `MENU` entry appears in `UI`. Fix the two stale texts. Size S.

### D6 (medium). The root helper's trust boundary is wider than it needs to be, and the docs misdescribe it

- **Every sudoer can run every verb.** `src/bin/magvault-helper/main.rs:362-366` dispatches USB and zmag verbs alike. The sudoers line grants the whole helper (`PLAN.md:547`, `docs/phase1.md:490`). So the client account can run `zmag-import`, `zmag-create` and `zmag-destroy`, and the server admin can run `usb-format`. Neither ever needs the other's verbs. Phase 9 packaging will freeze this.
- **One check fails open where its twin fails closed.** In `main.rs:215`, an unreadable `holders` folder counts as 0 holders, which allows the format. In `zmag.rs:85`, the same read counts as 1 holder (refuse), and `zmag.rs:82-84` treats an unreadable partition list as "has children" (refuse).
- **The docs undercount what the helper shares.** Rulebook §2 says the helper "shares its validation rules through one included file". It actually compiles in five files from the main tree (`main.rs:26-48`): `rules.rs`, `zmag_rules.rs`, `cmd.rs`, `error.rs` and `sys.rs`.
- **A comment is wrong.** `src/sys.rs:5-6` says the helper "keeps its single `geteuid` call", but the helper includes `sys.rs` whole. None of `cmd.rs`, `error.rs` or `sys.rs` says that it runs as root, so an edit there changes the root binary without warning.
- **Fix:**
  - gate the verbs by a root-owned role file (`/etc/magvault/role: server|client`), checked like `allow-loop-devices`, or split the sudoers rule by verb prefix;
  - make the USB holders check fail closed;
  - put a "compiled into the root helper" header on the three shared files;
  - correct rulebook §2 and the comment in `sys.rs`.

  Size S–M.

### D7 (medium). The zmag helper call hijacks the global output sink. Operator output has three channels.

- `src/zmag/helper.rs:128-139` sets the process-wide `out::SINK` to collect the helper's lines, then sets it to `None`. It does not restore the previous sink. The client TUI keeps its own sink set while a job runs (`src/tui/client/run.rs:84-112`). A helper call made during that time would steal the job's lines and then cut the job pane off.
- The capture is not needed. `fieldset::run_helper` already holds the helper's stderr as one string and re-emits it line by line through `say!` (`src/fieldset/helper_call.rs:124-131`). `call()` then collects those lines back out of the sink.
- More broadly, operator output goes three ways: the `Ui` trait, the `out` sink with `say!`/`out!`, and `println!` in the CLI. `src/ui.rs:5-6` records that sync, serve, Prepare and Clean are still not on `Ui`.
- **Fix:** return `(stdout, stderr_lines)` from `run_helper` and drop the sink capture. Finish moving the remaining pipelines onto `Ui`. Size S, then M for the move.

### D8 (medium). One `Request` struct with overloaded fields (Phase 2 audit M2, still open)

- `src/projects/request.rs:146-184` now has 19 fields, against about 10 on 3 Dec.
- `name` means at least six things: a project name, a client label, a zmag id, `on`/`off` for auto-backup, an export name, and the serial of a failing drive (`src/zmag/helper.rs:216-217`).
- The drive-failing request also uses `notes`, which is documented as "`create`" only.
- The CLI builds requests by setting these fields by hand (`src/cli/zmags.rs:61-62, 141-142`; `logging.rs:94-98`). A wrong field compiles and fails only at serve.
- Phase 8 (claims, inbox requests v2) adds more actions to this struct.
- **Fix:** do the 3 Dec audit's step 3.3. Make the action a typed enum that carries its own fields, and keep the file format byte-compatible behind it. This finding belongs mainly to the `projects` area. It is listed here because the CLI and zmag code are its biggest callers. Size L.

### D9 (medium). Zmag `station` mixes sentinel words and real station names in one string column

- `src/zmag/store.rs:39-41` defines `LOCAL = "local"` and `FORGOTTEN = "forgotten"`. They are stored in the same column as remote station names.
- They are compared as strings in about eight places: `store.rs:58-62`, `tui/server/zmag/data.rs:43-53`, `tui/server/zmag/view.rs:197-200`.
- A remote station named `local` or `forgotten` would be taken for the sentinel.
- `Place::Away { station: String }` copies the same encoding into the read-model.
- **Fix:** `enum Station { Local, Forgotten, Remote(String) }`, parsed once in the row reader and used by `Place`. Size S.

### D10 (medium). The e2e scripts: the Wave 7 split was not done, and they are growing

- `tests/e2e-phase1.sh` was 1,226 lines in the 3 Dec audit (M8). It is now 1,396 lines in 29 sections that depend on each other's order. It has had 42 commits, 7 of them since 13 Dec.
- **The name no longer matches the content.** The script also tests Phases 2 to 5 (Encoder, keys).
- **Helpers are copied across three scripts:** `pass`, `fail`, `expect_fail`, `mkclip`, `ms`, `mc`, `gate`.
- **`gate()` is defined twice in the same script, with different arguments.** `e2e-phase1.sh:393` takes one argument and fixes `--client dit-a`. Line 747 takes the client as `$2`. `tests/contract/run.sh:212` has a third copy. If a section moves, it silently calls the wrong one.
- **The 3 Dec audit's polling helper was never written.** The seven `sleep 2.5` waits for serve's 2 s tick are still there (`:551, 605, 630, 654, 755, 785, 985`).
- **A late failure is expensive.** It costs a full rerun: `run.sh full` took 986–1000 s (`docs/tests/phase3-wave3-datalayer-f17053a-20261204.md:188`).
- **Areas that change often have no e2e.** zmags, Logging and the Library have none. They are covered only by the contract's mostly-error steps and by unit or integration tests.
- **Fix:** do Wave 7 step 1:
  - `tests/lib.sh` with the shared helpers and one `gate <client> <words>`;
  - one file per area, after a shared setup that can be cached;
  - `wait_log` / `wait_file` in place of the fixed sleeps;
  - rename the files after what they cover.

  Size M–L.

### D11 (medium). Most suite time goes on serve's fixed 2-second poll

- serve sleeps 20 × 100 ms between passes (`src/serve.rs:279-284`). Nothing wakes it early, and tests cannot shorten the interval.
- Every request sent with `projects::run` waits up to 2 s, about 1 s on average.
- `e2e-phase1.sh` sends about 57 requests and `contract/run.sh` about 54. That is roughly a minute of waiting in each, before the fixed sleeps.
- The contract also calls `tick() { sleep 1.1; }` six times (`contract/run.sh:66`). That is needed because jobs are listed by creation time in whole seconds.
- The same delay hits operators: each TUI action waits up to 2 s.
- Each of the three shell suites also runs its own `cargo build --release`, on top of the debug test build and clippy.
- **Fix:**
  - poll the request spools every 100–200 ms (a cheap `readdir`) and run the full pass every 2 s, or wake on inotify through `sys.rs`;
  - order jobs by a sequence number, not by whole-second `created_at`, so `tick` can go.

  Size M.

### D12 (medium). The contract golden depends on the machine for zmags and needs a rule for each new ID format

- `zmag::tool` finds `zpool` and `zfs` only in fixed system folders (`src/zmag/mod.rs:114-120`). Test doubles on `PATH` cannot stand in for them, as they do for rsync, ffmpeg and lsblk.
- The golden records `WARNING: pools not read: zpool not found` in 11 places (`tests/contract/golden/transcript.txt:1887, 1962, 1970, …`).
- On a machine with zfsutils (the test server, the alpha server), the contract differs from the golden or records real pools. That contradicts the header of `run.sh`: "Deterministic on any machine".
- The warning is printed even for pure argument errors (`zmags smart sda1`). Every zmags command loads all data before checking its arguments (`cli/zmags_root.rs:51`, `cli/zmags.rs:30`).
- `normalize.py:24-26` has short-ID rules tied to particular commands. Any new output that prints a job ID needs a new rule.
- **Fix:**
  - in the main program only, look tools up through a path list that tests can set (the helper keeps its fixed folders), and add a `zpool`/`zfs` double to `contract/fake-bin`;
  - check arguments before calling `data::load`;
  - normalise any 8-hex-digit token that follows a known job-ID prefix in one rule.

  Size S–M.

### D13 (medium). The compliance measures undercount; the ratchet gives false comfort

- **`bool_parameters`** matches one-line signatures only. rustfmt splits long ones, so 4 are missed: `src/reconcile.rs:241`, `src/fieldset/usb.rs:273`, `src/cli/args.rs:220`, `src/ingest/commit.rs:151`.
- **`e2e_fixed_sleeps`** counts only lines that begin with `sleep` in `tests/e2e*.sh`. It misses:
  - `…; sleep 0.5` at `e2e.sh:303, 313, 323`;
  - `sleep 3` inside `sh -c` at `e2e-phase1.sh:1001`;
  - the whole of `tests/contract/run.sh`, including `tick`.
- **`errors_matched_by_text`** only sees `.0.contains`, `.msg().contains` and `stderr.contains`. It misses three cases:
  - `src/zmag/helper.rs:87-90`: the helper's refusal is parsed for `FAILING` and `"(serial "`. This is a text protocol between the root helper and the program.
  - `src/cli/zmags_root.rs:73`;
  - `src/tui/server/zmag/mod.rs:547`.
- **`dated_comments`** counts 14. 69 production comments cite reviews, retests, waves or slices (for example `src/util.rs:166`, `src/probe.rs:111`, `src/events.rs:173`). Rulebook §6 says comments should not carry history.
- **No measure counts read errors turned into default values,** the pattern behind D1.
- **Fix:**
  - match signatures across lines;
  - scan `tests/**/*.sh` for `sleep` anywhere on a line;
  - add `read_to_string|metadata|read_dir(...)…unwrap_or_default|unwrap_or(` as a measure;
  - widen the history-comment pattern;
  - give the helper a machine-readable `failing-serial: X` line, like `STEP`.

  Size S.

### D14 (low). Two fixture kits and copied test builders

- `src/lib.rs:56-120` (`testkit`, `cfg(test)` only) and `tests/common/mod.rs` both define `server`, `project`, `folder`, `mag`, `clip_id` and `log_text`.
- They differ in two ways:
  - `testkit::scratch` uses the system temp folder (`lib.rs:67-73`), but `common` says "never /tmp" and uses `CARGO_TARGET_TMPDIR`;
  - only `common` cleans up on `Drop`, so unit tests remove their folders by hand (`cli/server.rs:177`, `cli/client.rs:150, 163`).
- Three separate builders make zmag `Tab` fixtures: `tui/server/zmag/fixtures.rs:43`, `cli/zmags.rs:305`, `cli/zmags_root.rs:328`.
- **Fix:** one fixture module behind `#[cfg(any(test, feature = "testkit"))]`, used by unit and integration tests. Give it `Drop` cleanup. Use the zmag mockup fixture for the CLI tests too. Size S–M.

### D15 (low). `use crate::*;` in all 20 CLI files, with module names that shadow crate modules

- Every file in `src/cli/` glob-imports the crate root.
- `cli` has its own `client`, `init`, `keys`, `library`, `logging`, `profiles`, `projects`, `settings`, `ui` and `usb` modules. Most of these names are also crate modules.
- So in `cli/zmags.rs`, `projects::run` means `crate::projects`. In `cli/mod.rs`, the same name means `cli::projects`. That is why dispatch must write `self::init::run` and `self::client::client_command` (`cli/mod.rs:52, 73, 90`).
- This is a trap for a new developer, and it hides where things live.
- **Fix:** explicit imports. If the clash still confuses, give the CLI modules a `cmd_` prefix or similar. Size S.

### D16 (low). Small CLI helpers are copied, and one copy lost its escaping

- **The admin check appears four times:** `cli/keys.rs:28`, `cli/profiles.rs:19`, `cli/zmags_root.rs:43`, `tui/server/run.rs:10`. Each turns an unknown uid into `u32::MAX`, which then reads as "not the admin".
- **Small helpers are repeated across files:** `print`, `send`, `mag` (folder or UUID, trailing `/`) and `mag_request` in `cli/zmags.rs`, `cli/logging.rs` and `cli/keys.rs`.
- **One copy dropped the escaping.** `zmags_root.rs:87-91` prints without `util::esc`, unlike `zmags.rs:87-91`. `status_lines` (`:252-268`) prints `zpool status` free text (state, errors, scan, drive names) unescaped. Rulebook §17 says control characters are escaped on screen.
- `init.rs` repeats the path setup and pointer write in `run` and `run_client` (`:112-124` vs `:186-197`; `:146-154` vs `:213-221`).
- **Fix:** a small `cli/common.rs` with `require_admin(cfg, why)`, `print_lines` (always escaped), `send_all` and `find_mag`. Factor the shared init steps into one function. Size S.

## Done well (keep)

1. **One set of rules for the root helper and the program.** The rule files are compiled into both binaries (`shared/rules.rs`, `shared/zmag_rules.rs`). A test ties every `Op` verb to the helper's verb strings (`zmag/helper.rs`, `include_str!` of the helper).
2. **One logged path for root actions.** `zmag::helper::run_logged` is used by both the CLI and the TUI, so the log reads the same either way.
3. **`cmd.rs` is the one way to run a tool.** No shell, argument lists, timeouts and process groups. stdin is wiped after use and redacted in debug prints, and tests check the Debug output.
4. **The CLI keeps rendering apart from I/O.** Command files render through pure `*_lines()` functions that are unit-tested on fixtures. The I/O stays at the edges.
5. **The parser is careful.** Unknown options never swallow the next argument. A source-scanning test keeps `VALUE_OPTIONS` complete. The behaviour contract and the ratchet run in every fast suite.
