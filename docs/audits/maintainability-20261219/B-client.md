# B. Client side: maintainability audit

Scope: `src/tui/client/`, `src/client/`, `src/fieldset/`, `src/ingest/`, `discover.rs`, `cardinfo.rs`,
`probe.rs`, `camera_meta.rs`, `magcard.rs`, `mhl.rs`, `hash.rs`. Where a finding depends on the gate or
serve, the server lines are cited too. Main at `4608680`. Read only; nothing was built.

Severity: high = will cause bugs or block Phase 8; medium = slows change; low = tidy.
Size: S < 1 h, M < 1 day, L more.

## Findings

### B1 (high). An unreadable server list reaches the client as an empty list, and the client acts on it

The Phase 5 fix (8e5ec11) covered the Library verbs only. The gate's other list verbs still turn a
failed read into an empty answer with exit 0:
- `src/gate.rs:217` `projects`, `:222` `requirements`, `:234` `assignments`, `:245` `cameras`: `read_to_string(...).unwrap_or_default()`.
- `src/gate.rs:404-408` `is_producer`: an unreadable `producers.txt` answers "operator".

The client cannot tell this from a real empty list:
- `src/client/caches.rs:208-221`: `projects()` takes `Ok(empty)`, overwrites `projects.cache` with it, and
  returns only the local temps.
- `src/client/caches.rs:236-254` and `src/client/temps.rs:211-219`: with no known projects, `--project Night`
  (an existing real project) passes the name check and becomes a **new temp project named Night**.
  `src/serve.rs:530-560` creates it by design (no merge by name). The producer must merge it by hand.
- `src/client/caches.rs:171-181`: the producer role is cached as "operator" the same way.

This is the same class of bug as Phase 5 finding 3 (the gate's account missing a read permission).

Fix: the gate refuses (exit 1, "cannot read …: why") on any error except NotFound, as the Library verbs
now do; the client never overwrites a cache with a list it got from a refusal. Add a gate test with a
0000 file. Size S.

### B2 (high). Client state files: a failed read or a newer format reads as empty, and the next write destroys the data

Every client state file is read-modify-write, and the read swallows errors:
- `src/client/temps.rs:139-166` `load`: any read error (not only NotFound) falls into the Phase 1
  migration path and returns nothing. `create` (`:224-237`), `remember` (`:282-295`) and `mark_mag`
  (`:300-308`) then `save` a file holding only the new temp. Local temps are lost.
- `src/client/temps.rs:98-99`, `staging.rs:63-65`, `staging.rs:220-221`: a file in another format version
  "reads as empty" (the test at `temps.rs:405` asserts it). The next `save` writes v1 over it. A newer
  client's file is wiped by an older one (D43: alpha keeps its data; formats will be bumped in Phase 8).
- `src/client/staging.rs:91-95` `mark_synced` and `:98-103` `remove` rewrite `synced` from `synced()`,
  which uses `unwrap_or_default` (`:64`) and `mags()` (`:40-48`, `read_dir` errors → empty).
- `src/client/staging.rs:214-216, 265-277`: the dump ledger is rebuilt from an empty read, so a failed read
  drops every dump record. The "already dumped" guard (`client_ingest.rs:69-106`) then stays silent.
- No lock spans these files. A TUI sync and a CLI `magvault sync` (or ingest) run the same
  read-modify-write cycles at once (no `flock` anywhere in `src/client`, `src/fieldset`, `src/tui/client`).

Fix: one `ClientState` module that owns every client file path (see B12), reads with
`NotFound → empty, other error → Err`, refuses to write over a file in an unknown version, and takes one
`flock` for each change. Size M.

### B3 (high, Phase 8). Client writes go through hand-coded gate verbs. There is no outbox.

A client request is turned into words, then parsed back into a request on the server:
- `src/tui/client/library.rs:110-116` `gate_args` (Request → words), `src/client/transport.rs:361-367`
  `export_request`, `src/library/gate.rs:80-105` `request_verb` (words → Request), which waits up to 30 s
  for serve (`ANSWER_WAIT`, `:30`).
- The Job card follows the same pattern: `transport.rs:203-211`, `gate.rs:229`, `gate.rs:309-347`.
- `cmd.split_whitespace()` (`gate.rs:180`) means no value may contain a space. Today `check_name`
  (`library/mod.rs:53`) happens to forbid spaces, so it works.

D41/D42 need offline writes held in an outbox, `magvault-request/2` with several `item:` lines and lists,
and free text (`note-add text:`, descriptions). None of that fits this design. Each new action also needs
three new pieces of code (client words, Transport method, gate parser). The `Request` struct is still one
struct with a field for every action (`src/projects/request.rs:146-184`; the last audit's M2).

Fix: before Phase 8, the client writes `Request::render()` files into an outbox and uploads them with the
existing `rrsync -wo`. The gate only moves them into `inbox/<label>/`. Answers come back as files. Retire
`gate_args` and `request_verb`. Size L (plan it as a Phase 8a item).

### B4 (high, Phase 8). The read path is abstracted in the CLI only, and the CLI reaches into the TUIs for domain code

- `src/cli/library.rs:20-33` has the right abstraction: a `Lib` trait implemented by `Server` (database) and
  `Client` (gate). It is private to the CLI.
- Each TUI has its own loader: `src/tui/client/library.rs:72-95` (5 gate calls), and the server one in
  `tui/server/library/data.rs`. The shared screen branches on `Side` (`tui/library/mod.rs:163`, `view.rs:148,159,217,230`).
- The CLI imports domain logic from the TUIs: `cli/library.rs:91` (`gate_args`), `:224, :240` (`proxy_of`,
  `ClipProxy`), `cli/projects.rs:305,309` (`tui::client::jobcard_log_line`), `cli/logging.rs:15`
  (`tui::server::logging::load`).
- The Logging data loader is bound to the server database: `tui/server/logging/data.rs:11-21`
  (`Db::open_readonly(&cfg.paths.db_file())`, server `Config`).

D41 makes the client read Library and Logging from a catalogue copy. With today's layout that means a
third loader per screen, plus a `Side` branch in each view.

Fix: move `Lib` out of `cli/` into a domain module (`library::source` or a `catalogue` module) and add the
Logging reads to it. Both TUIs and the CLI use it; Phase 8 adds a `CatalogueCopy` implementation. Move
`gate_args`, `proxy_of`, `ClipProxy` and `jobcard_log_line` out of `tui::`. Size M (the move), then
Phase 8 work.

### B5 (medium, a real freeze). The UI thread runs a full gather after Prepare master

`src/tui/client/run.rs:154` calls `data::gather` on the screen loop. `gather` (`tui/client/data.rs:135-192`)
does all of this:
- pings the gate (`GATE_TIMEOUT` 120 s, `transport.rs:51`), then fetches projects, requirements and the
  role (one ssh connection each);
- runs lsblk;
- walks every file of every mounted card (`discover.rs:354-380`, `probe::probe` plus a fingerprint).

With the server offline or a large card mounted, the TUI stops drawing and reading keys. Ctrl-C is not
read either. Every other call site runs `gather` on a thread (`run.rs:26-32`).

Fix: send `Bg::Snapshot` with a "then select the slave step for <label>" marker, and call
`master_prepared` when it arrives. Size S.

### B6 (medium). Three ways to talk to the operator; the TUI copies every pipeline question

- The `Ui` trait (`src/ui.rs:12-28`) cannot ask during a TUI step (`src/tui/ui.rs:46-51` refuses). So the
  TUI asks each question again, earlier, with its own logic and wording:
  - "already dumped": `client_ingest.rs:69-106` against `tui/client/app.rs:582-591` and
    `popups/confirm.rs:8-25`;
  - "mixed cameras": `ingest/check.rs:126-149` against `popups/confirm.rs:27-57`.
  - The two can disagree. The TUI uses the earlier preview; the step probes again. Then the step fails
    with CLI advice ("pass --force", "pass --mixed-ok") shown in the TUI.
- Code not on `Ui` uses the global sink and `out::confirm`: `fieldset/usb.rs:166,229,358`, and sync
  (`sync.rs:135,191` pass `&crate::out::Out`; `ui.rs:5-6` says so).
- `fieldset/usb.rs:86-99` reads stdin and uses `eprint!` itself (the `prints_in_core` count).
- `yes: bool` doubles as "the TUI already asked" (`usb.rs:152,200,334`).

Phase 7's ratatui Logging workflow will need a fourth question path unless this is settled.

Fix: split each pipeline into `plan(…) -> Plan { questions: Vec<Question> }` and `run(plan, answers)`.
The CLI asks on the terminal and the TUI shows popups, both from the same `Question` values. Move sync and
usb onto `Ui`. Size M.

### B7 (medium). Protocols are strings and are matched by text. The compliance measure misses these.

`errors_matched_by_text` is 1 (`helper_call.rs:96`). Its regex only sees `.msg().contains(` and
`stderr.contains(`. These were missed:
- **serve state**: the gate builds `"serve alive"`, `"serve down: …"` and `STATE_UNKNOWN` (`gate.rs:96-123`). It
  compares the text again at `gate.rs:338` and `library/gate.rs:95`. The client parses it back by prefix
  (`client/transport.rs:460-471`). Only `STATE_UNKNOWN` is a shared constant.
- **gate refusals**: the client wraps stderr in "server gate refused `verb`: …" (`transport.rs:439-443`),
  then strips its own prefix and "error: " again (`:206-209`, `:362-365`). The Job card path drops the
  error kind (`Error::new`, `:208`).
- **commit status**: `status()` returns `(String, ServerStatus)` (`transport.rs:267-272`), and the caller checks
  `st.starts_with("error")` (`:288`).
- **pipeline stages**: the TUI finds the current stage by substring of the progress label
  (`tui/client/view/ingest.rs:526-530`: "hashing", "copying", "verifying", "server"). Those labels come
  from ingest and `transport.rs:324` (`format!("server {st}")`). If a label is reworded, the stage
  display breaks and nothing fails.
- **field sets**: `fieldset/usb.rs:33-37` finds an unmounted slave by matching the text of a
  `Candidate.disk` error (`disks.rs:62-65` is `Result<Disk, String>`; the text is built at `disks.rs:158`).
  `SetStatus::Incomplete(String)` carries the reason as free text (`set.rs:151, 262-268`).
- `d.shoot_src == "given"` (`ingest/check.rs:214`).

Fix: a `ServeState` enum with `render`/`parse` in `gate.rs`. A structured `GateRefusal { verb, reason }`
error. A `Stage` enum in `Ui::progress`. `Candidate.disk` as an enum with a `SetMember { set, role, mounted }`
variant. Widen the measure's regex to cover `.starts_with(`, `== "`, and `.contains(` on error strings.
Size M.

### B8 (medium). The server's published lists have no single owner

- `magvault-projects/1` has four writers and readers: serve renders it (`serve.rs:322-327`), the client renders
  its cache (`client/caches.rs:195-199`), the client parses it (`:24-36`), and the gate parses it by hand
  (`gate.rs:314-320`).
- Requirements are rendered in `serve.rs:333-336` and `caches.rs:140-144`. Cameras have two near-identical
  renderers (`caches.rs:49-55` and `:58-64`).
- Serve and the gate import the format constants from `crate::client` (`serve.rs:325,334`, `gate.rs:317`).
- There are two protocols for the same project list: `projects` (`(String, String, Kind)` tuples) and
  `library-projects` (`Project`, `library/gate.rs:107-125`).

Phase 8's catalogue replaces both. Until then, each format change has to touch every copy.

Fix: one `published` module (or one per list) that owns each format: a typed row, one `render`, one
`parse`, and a round-trip test. The client cache uses the same `render`. Size S–M.

### B9 (medium). Project choice is written twice, and `ProjectChoice` is built four ways

- The client copies the server's rule: `client/caches.rs:236-286` against `ingest/project.rs:23-90`. The same
  "already exists with requirements" message appears at `caches.rs:277` and `project.rs:76`. The two
  differ on letter case (`temps::check` compares without case; `pick_project` does not).
- `ProjectChoice::Existing` is built by hand at `ingest/project.rs:35, :116`, `client/caches.rs:246` and
  `serve.rs:536`. Its `status` is a `String` (`ingest/mod.rs:111`, `"open".into()`) although
  `ProjectStatus` exists (`project.rs:36` converts it to text).
- Projects have five client-side shapes: `(String, String, Kind)`, `temps::Known`, `temps::Temp`,
  `ingest::Known`, and `projects::store::Project`.

Fix: `impl From<&store::Project> for ProjectChoice`. Make `status: ProjectStatus`. Have one
`choose_project(known: &[Known], args)` used by server and client, each passing its own list. Size M.

### B10 (medium). TUI and CLI write the same log line separately, and the copies have drifted

Rulebook §9 makes log lines a contract and §13 says the TUI and CLI run the same code. Yet the logging
happens in the front ends:
- A temp project edit: the TUI writes "temp project X edited (requires …)" (`tui/client/run.rs:293`). The
  CLI writes "temp project X edited: name Y, requires …" (`cli/projects.rs:67`).
- Library: `run.rs:142-143, 258-259` and `cli/library.rs:94-95, 108-109`.
- Settings: `run.rs:186` and `cli/settings.rs:105`.

Fix: log inside `temps::create/edit/delete`, `config::save_settings`, `Transport::export_request` and
`pull_proxies`, not in the callers. Add one test per line. Size S.

### B11 (medium). The TUI toolkit is copied again, and a security rule drifted with it

- Word wrap exists three times with three rules: `tui/widgets.rs:98`, `tui/client/view/mod.rs:197`
  (`wrap_indent`), and `tui/server/profiles/view.rs:178`.
- Log lines are parsed three times: `logview.rs:45-145`, `tui/client/data.rs:201-248` (its own day-file and
  entry rules, with level names as literals), and `tui/client/view/dashboard.rs:17-37`.
- The sudo password popup exists twice. The server's typed text is a `Pw`, masked in `Debug` and wiped on
  drop (`tui/server/zmag/mod.rs:50-68`). The client's is a plain `String` in
  `Popup::Password { text }` (`tui/client/app.rs:162-165`) on a `#[derive(Debug)]` enum. It is wrapped in
  `Secret` only on Enter (`popups/password.rs:31`). After Esc it is not wiped, and a debug print shows it.
- Set state is rendered three times: `FieldSet::line` (`fieldset/set.rs:186-201`), `set_state`
  (`tui/client/app.rs:713-727`), and `usb::status` (`fieldset/usb.rs:40-52`).
- The route description exists twice: `client_ingest.rs:251-258` and `tui/client/view/ingest.rs:374-388`.

Fix: put `wrap`, the password field (typing into a `Secret`) and the log-entry parser into `tui/widgets` and
`logview`. Make `fieldset::Secret` the only secret type. Size S–M.

### B12 (medium, Phase 8). Client state is scattered across the config folder

Each module builds its own path in `cc.dir`:
- `projects.cache`, `requirements.cache`, `cameras.cache`, `role.cache` (`client/caches.rs:111,147,172,202`);
- `temp-projects.txt` (`temps.rs:90`);
- `dumps.txt` (`staging.rs:211`);
- `issues.pending` (`issues.rs:17`);
- the pull-back cache (`projects/pullback.rs:63`);
- `<staging>/.magvault/synced` (`staging.rs:53-55`).

`ClientConfig` also carries a live queue (`config/client.rs:75`). D41 moves client files into MagStudio's
XDG layout and adds a catalogue copy, an outbox and claim state.

Fix: one `ClientState { dir }` with a named path per file, the lock from B2, and a single move step for
the XDG layout. Size S (it belongs with B2).

### B13 (medium). Every gate call opens a new SSH connection, and the ssh command is built three times

- `transport.rs:74-82` (`ssh_base`), `:240-247` (upload `-e`), `:387-394` (pull `-e`). The two `-e` copies join
  `-i <key>` into one string, so a key path with a space breaks rsync. `ssh_base` does not have this bug.
- A TUI refresh is up to 5 handshakes: ping, issue flush, projects, requirements, role
  (`tui/client/data.rs:139-148`, `issues.rs:91-118`). A Library read is 5 more
  (`tui/client/library.rs:72-95`).
- D43 plans alpha over a long WAN link, and D41 refreshes the catalogue every few minutes.

Fix: one `ssh_command()` used everywhere, with `ControlMaster=auto`, `ControlPath` in the client state
folder and `ControlPersist=60`. Size S.

### B14 (medium). The client pipelines are tested only by the long e2e script

- No Rust test runs `client_ingest::run`, `sync::run`, `Transport::wait_ready` or `wait_committed`.
  The only references are the front ends (`cli/client.rs:36,129`, `tui/client/run.rs:305,317`).
- The local test transport already runs the real gate (`transport.rs:93-107`), and `testkit::server` exists
  (`transport.rs:491`).
- These paths are covered only by `tests/e2e-phase1.sh`. It is 1,396 lines. The last audit (M8) asked for it
  to be split when it was 1,226; it has grown since.

Fix: add `tests/client_sync.rs`. Use the local transport against a testkit server to cover: committer down
then back, a refused camera, an interrupted upload staying pending, and B1's empty list. Size M.

### B15 (medium, Phase 7/8). The client `App` holds every screen's state

`tui/client/app.rs:328-366`: the Ingest state is flat on `App` (`pane`, `card_sel`, `source`, `preview`,
`probing`, `project_sel`, `project`, `details`, `detail_sel`, `target_sel`, `use_staging`, `use_server`,
`use_set`, `prepare_stash`), next to the Job card's `jc_sel` and `jc_sending`. `Popup` (`:145-198`) mixes
the popups of every screen. Library and Settings already have their own structs.

`docs/architecture.md:202` describes a folder per screen (state, view and data), which the server TUI
follows. The client TUI gets a Logging screen in Phase 8.

Fix: move the Ingest state into `IngestScreen` and the Job card state into `JobCardScreen`, as `ClientLib`
already does. Do this before adding Logging. Size M.

### B16 (low). Comments that no longer match the code; the `ignored_results` measure accepts any comment

- `client/issues.rs:107` and `:115` both say "Already sent; a leftover file is sent again next time". `:115`
  is on the failure path. A leftover `issues.sending` is never sent: the next flush renames the queue onto
  it (`:101`), and its lines are lost.
- `tui/client/app.rs:168-171`: the doc comment of `Log` ("l: the whole ingest log") sits above `About`.
- `ui.rs:5-6` says sync is "not on a Ui yet", but `sync::send` takes one (`sync.rs:27`).
- `temps.rs:160-163`: the same justification is written twice.

Fix: correct them. For the measure, list the `let _ =` comments and check them in review. Size S.

### B17 (low). The helper's stdout is trusted as a path

`fieldset/usb.rs:175` and `:238`: `PathBuf::from(mount.lines().last().unwrap_or(""))`, then
`b.save(&root)`. If the helper prints nothing, `magvault-backup.txt` is written to the current directory.
Rulebook §10 says to treat process output as untrusted.

Fix: the helper prints `mount: <path>`. The caller requires an absolute directory that exists. Size S.

### B18 (low). Names that mislead a newcomer

- There are two `guess_camera` functions: `probe.rs:420` (scoring, `Option`) and `discover.rs:322` (scoring plus a
  vendor fallback, `Result`).
- `ingest::Kind` is the project kind, re-exported (`ingest/mod.rs:104`) and used by the client
  (`client/caches.rs:10`, `temps.rs:23`, `tui/client/view/ingest.rs:285`).
- `discover` (a foundation module) depends on `client::staging` for the fingerprint (`discover.rs:376`).
- Tuples: `cardinfo::summarize_stored(&[(Option<String>, Option<i64>, Option<i64>)])` (`cardinfo.rs:211`) and
  `staging::fingerprint(&[(String, u64, i64)])` (`staging.rs:184`).

Fix: rename them to `probe::score_camera` and `discover::guess_camera`. Use `projects::Kind` directly. Move
`fingerprint` to `probe` or `hash`. Size S.

## Done well (keep)

- **The client TUI's state is pure.** `App::on_key` returns `Action`s, and `Session::perform` runs them
  (`tui/client/run.rs:167-214`). That is why 34 key-script tests run without a terminal, drives or sudo.
- **The `Ui` trait and its `Recorder` double** (`src/ui.rs`). The ingest stages are testable and the CLI's
  output is not mixed into the domain code. B6 asks to extend this, not replace it.
- **Typed answers where they were added.** `CommitAnswer`, the gate's refusal exit status
  (`REFUSED_EXIT`, `transport.rs:439-443`) and `ErrorKind::CommitterDown` (`sync.rs:123`) replaced the
  text matching the last audit found.
- **Field-set rules are shared with the root helper** (`shared::rules`, used at `fieldset/set.rs:68,93`), so the
  helper never refuses what the program offers. `clean_rule` and `prepare_allowed` are pure and tested.
- **In-house SHA-256, C4 and ASC MHL** (`hash.rs`, `mhl.rs`). They are small and tested, the first read of the
  card is hashed once, and every copy is checked against those hashes.
