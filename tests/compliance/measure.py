#!/usr/bin/env python3
"""Count coding-rulebook breaches that can be counted (docs/coding-rulebook.md,
docs/compliance-rework-plan.md section 3).

Usage:
  measure.py                 one "<measure> <count>" line per measure
  measure.py --list <measure> the places behind one count (file:line: text)
  measure.py --explain        what each measure counts and which rule it belongs to

Production code only, unless a measure says otherwise: a Rust file is cut at its
`#[cfg(test)]` module (clippy keeps test modules last), and `tests.rs` files and the test-only
files in TEST_ONLY_FILES are skipped.
Comments are removed before matching, so a rule quoted in a comment does not count.
"""
import os
import re
import sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def rust_files():
    out = []
    for root, dirs, files in os.walk(os.path.join(REPO, "src")):
        dirs.sort()
        for f in sorted(files):
            if f.endswith(".rs"):
                out.append(os.path.relpath(os.path.join(root, f), REPO))
    out.append("build.rs")
    return out


def strip_comments(text):
    """Blank out // and /* */ comments, keep strings and line numbers."""
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("".join(ch if ch == "\n" else " " for ch in text[i:j]))
            i = j
        elif c == "r" and re.match(r'r#*"', text[i:i + 10]) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            hashes = re.match(r'r(#*)"', text[i:]).group(1)
            end = text.find('"' + hashes, i + len(hashes) + 2)
            end = n if end < 0 else end + 1 + len(hashes)
            out.append(text[i:end])
            i = end
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(text[i:j + 1])
            i = j + 1
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", text[i:i + 4]):
            m = re.match(r"'(\\.|[^\\'])'", text[i:i + 4])
            out.append(m.group(0))
            i += len(m.group(0))
        else:
            out.append(c)
            i += 1
    return "".join(out)


_cache = {}
# Files compiled only for tests: the fixture kit, and the TUI tests' helpers.
TEST_ONLY_FILES = ("src/testkit.rs", "src/tui/testing.rs")


def production(path):
    """(lines of production code with comments removed, raw lines) for a Rust file."""
    if path in _cache:
        return _cache[path]
    with open(os.path.join(REPO, path), encoding="utf-8") as f:
        raw = f.read()
    # Test-only files: `tests.rs`, and the fixture kit (compiled only for tests and the
    # `testkit` feature the integration tests turn on; never in a release build).
    if os.path.basename(path) == "tests.rs" or path in TEST_ONLY_FILES:
        code = ""
    else:
        # An inline test module (`#[cfg(test)] mod tests { … }`), not `mod tests;`.
        m = re.search(r"(?m)^\s*#\[cfg\(test\)\]\s*\n\s*(pub\s+)?mod\s+\w+\s*\{", raw)
        code = raw[: m.start()] if m else raw
    stripped = strip_comments(code).split("\n")
    _cache[path] = (stripped, raw.split("\n"))
    return _cache[path]


def blank_strings(line):
    return re.sub(r'"(\\.|[^"\\])*"', '""', line)


TEXT_ENUM_VARIANT = re.compile(r'^\s*[A-Z]\w* = "[^"]*",?\s*$')
ALLOWED = "§14 allowed:"
# The schema's CHECK lists and migrations define the stored words; tests tie each enum to them
# (db::schema typed_vocabulary_matches_the_schema_checks).
SCHEMA = ("src/db/schema/mod.rs", "src/db/schema/tables.rs")


def grep(rx, files=None, exclude=(), in_strings=False):
    """Matches in production code. Keywords (in_strings=False) are not looked for inside
    string literals; literal measures (in_strings=True) look only at what is written."""
    rx = re.compile(rx)
    hits = []
    for p in files or rust_files():
        if p in exclude or any(p.startswith(e) for e in exclude):
            continue
        code, raw = production(p)
        for i, line in enumerate(code):
            # A text_enum! definition (`Queued = "queued",`) is the one place a name is spelled.
            if in_strings and TEXT_ENUM_VARIANT.match(line):
                continue
            # A literal justified in place (rulebook §14): `// §14 allowed: <why>` on the same
            # or the previous line.
            if in_strings and (ALLOWED in raw[i] or (i > 0 and ALLOWED in raw[i - 1])):
                continue
            if not in_strings:
                line = blank_strings(line)
            for _ in rx.finditer(line):
                hits.append(f"{p}:{i + 1}: {raw[i].strip()}")
    return hits


def grep_raw(rx, files):
    rx = re.compile(rx)
    hits = []
    for p in files:
        with open(os.path.join(REPO, p), encoding="utf-8") as f:
            for i, line in enumerate(f, 1):
                if rx.search(line):
                    hits.append(f"{p}:{i}: {line.strip()}")
    return hits


# History in a comment (rulebook §6): what happened when, not what the code does.
HISTORY = (r"(?i)//.*(hardware[- ]test|\bretest|\breview\b|\baudit\b|\bwave \d|\bslice \d|"
           r"\bphase \d+ (hardware|retest)|\(20\d\d-\d\d-\d\d)")
READS = re.compile(r"\b(read_to_string|read_dir|metadata|symlink_metadata|read_link|File::open|canonicalize)\(")
SWALLOWED = re.compile(r"\.(unwrap_or_default\(\)|unwrap_or\(|unwrap_or_else\(|ok\(\))")


def read_errors_as_defaults():
    """A file read whose error becomes a default value in the same statement: "cannot
    read" turned into "empty", "off" or "not there" (maintainability audit 2026-12-19).
    Statements are followed across lines, as rustfmt splits the chains."""
    hits = []
    for p in rust_files():
        code, raw = production(p)
        text = "\n".join(blank_strings(l) for l in code)
        for m in READS.finditer(text):
            end = text.find(";", m.end())
            stmt = text[m.end(): end if end != -1 else len(text)][:400]
            if SWALLOWED.search(stmt):
                line = text.count("\n", 0, m.start())
                hits.append(f"{p}:{line + 1}: {raw[line].strip()}")
    return hits


FN = re.compile(r"^(\s*)(pub(\([^)]*\))?\s+)?(const\s+)?(unsafe\s+)?(extern\s+\"C\"\s+)?fn\s+(\w+)")


def functions():
    """(path, start line, length in lines, name) of every production function."""
    out = []
    for p in rust_files():
        code, _ = production(p)
        i = 0
        while i < len(code):
            m = FN.match(code[i])
            if not m or code[i].rstrip().endswith(";"):
                i += 1
                continue
            depth, seen, j = 0, False, i
            while j < len(code):
                depth += code[j].count("{") - code[j].count("}")
                seen = seen or "{" in code[j]
                if seen and depth <= 0:
                    break
                j += 1
            out.append((p, i + 1, j - i + 1, m.group(7)))
            i = i + 1  # nested functions are measured too
    return out


def long_functions(limit):
    return [f"{p}:{line}: fn {name} ({n} lines)" for p, line, n, name in functions() if n > limit]


def long_files():
    files = [p for p in rust_files()]
    for root, _, fs in os.walk(os.path.join(REPO, "tests")):
        if "golden" in root:
            continue
        files += [os.path.relpath(os.path.join(root, f), REPO) for f in fs if f.endswith((".sh", ".py", ".rs"))]
    hits = []
    for p in sorted(files):
        with open(os.path.join(REPO, p), encoding="utf-8") as f:
            n = sum(1 for _ in f)
        if n > 800:
            hits.append(f"{p}: {n} lines")
    return hits


def no_module_doc():
    hits = []
    for p in rust_files():
        if os.path.basename(p) in ("tests.rs",) or p == "build.rs":
            continue
        with open(os.path.join(REPO, p), encoding="utf-8") as f:
            head = f.read(4)
        if not head.startswith("//!"):
            hits.append(f"{p}: no //! module doc")
    return hits


def no_unit_tests():
    """Production modules over 100 lines with no #[test] of their own."""
    hits = []
    for p in rust_files():
        if os.path.basename(p) == "tests.rs" or p == "build.rs":
            continue
        with open(os.path.join(REPO, p), encoding="utf-8") as f:
            raw = f.read()
        if raw.count("\n") > 100 and "#[test]" not in raw:
            hits.append(f"{p}: {raw.count(chr(10))} lines, no unit test")
    return hits


def e2e_sleeps():
    """A `sleep <n>` anywhere on a line of a test script (`tests/**/*.sh`), but not the
    poll inside a one-line loop (`…; sleep 0.1; done`)."""
    files = []
    for root, _, names in os.walk(os.path.join(REPO, "tests")):
        files += [os.path.relpath(os.path.join(root, n), REPO) for n in names if n.endswith(".sh")]
    return [h for h in grep_raw(r"(?<![\^'\"])\bsleep [0-9.]+", sorted(files)) if not re.search(r"\bdone\b", h.split(":", 2)[2])]


def bool_params():
    """Functions with a `bool` parameter, also when rustfmt splits the signature over lines."""
    hits = []
    for p in rust_files():
        code, raw = production(p)
        text = "\n".join(blank_strings(line) for line in code)
        for m in re.finditer(r"\bfn \w+(<[^>]*>)?\(([^)]*)\)", text):
            if re.search(r":\s*bool\b", m.group(2)):
                line = text.count("\n", 0, m.start())
                hits.append(f"{p}:{line + 1}: {raw[line].strip()}")
    return hits


def uncommented_ignores():
    """`let _ =` is allowed for best-effort cleanup with a comment (rulebook §15)."""
    hits = []
    for h in grep(r"\blet _ ="):
        path, line, _ = h.split(":", 2)
        raw = production(path)[1]
        i = int(line) - 1
        here, above = raw[i], raw[i - 1].strip() if i > 0 else ""
        if "//" in here.split("let _ =", 1)[1] or above.startswith("//"):
            continue
        hits.append(h)
    return hits


CORE_PRINT_OK = ("src/main.rs", "src/out.rs", "src/cli/", "src/bin/", "build.rs")
# The TUI files under src/tui/ (the Owners table in docs/architecture.md names their owners).
def tui_files(prefix="src/tui/"):
    return [f for f in rust_files() if f.startswith(prefix)]


# Words that a file, a command or the code keeps, and no screen shows (Forgejo issue 81).
STORED_WORDS = re.compile(r"\b([Ll]ocations?|Unassigned|Project manager)\b")


def stored_words_on_screens():
    """A string of a screen that says a stored word; `{location}` in one is a value."""
    hits = []
    for p in tui_files():
        if p == "src/tui/words.rs":
            continue
        code, raw = production(p)
        for i, line in enumerate(code):
            for text in re.findall(r'"((?:[^"\\]|\\.)*)"', line):
                if STORED_WORDS.search(re.sub(r"\{[^}]*\}", "", text)):
                    hits.append(f"{p}:{i + 1}: {raw[i].strip()}")
    return hits


# What a project made in the field was called (Forgejo issue 100). `(T)` after a word is a
# tuple variant of the code.
OLD_PROJECT_WORDS = re.compile(r"(?<![\w>])\(T\)|\b[Tt]emp projects?\b|\b(an?|the|as|one) temp\b|\b[Rr]eal projects?\b")
LOG_CALL = re.compile(r"\.(info|warn|error|debug)\(")


def old_project_words():
    """A text a person can see that says temp, (T) or real project: a string, or a line of a
    help text. A line of the log file keeps its words, and so does what a file begins with."""
    hits = []
    for p in rust_files():
        if p.startswith(SCHEMA):
            continue
        code, raw = production(p)
        for i, line in enumerate(code):
            said = OLD_PROJECT_WORDS.search(line) and not line.lstrip().startswith("//")
            logged = LOG_CALL.search("".join(code[max(0, i - 1):i + 1]))
            if said and not logged and "# magvault temp projects" not in line:
                hits.append(f"{p}:{i + 1}: {raw[i].strip()}")
    return hits


# Our own words (a status line, a refusal, a title) compared to decide something.
TEXT_DECISION = (r"\b(why|said|title|message|status|note|msg|summary|label|answer)\b[\w.()&]*?"
                 r"(\.(starts_with|ends_with|contains|strip_prefix|strip_suffix)\(|\s*[!=]=\s*\")")

MEASURES = {
    # name: (rule, explanation, function returning the list of places)
    "rework_markers": ("§1", "#[expect] markers left for the rework (`rework: wave N`)",
                       lambda: grep_raw(r"rework: wave \d", rust_files())),
    "functions_over_100_lines": ("§18", "production functions longer than 100 lines (brace to brace)",
                                 lambda: long_functions(100)),
    "functions_over_60_lines": ("§18", "production functions longer than 60 lines (aim)",
                                lambda: long_functions(60)),
    "files_over_800_lines": ("§18", "source, test and script files over 800 lines", long_files),
    "state_literals": ("§14", "job / clip / proxy states as string literals",
                       lambda: grep(r"""['"](queued|running|done|failed|cancelled|pending|ready)['"]""", exclude=SCHEMA, in_strings=True)),
    "kind_literals": ("§14", "project kinds as string literals",
                      lambda: grep(r"""['"](real|temp)['"]""", exclude=SCHEMA, in_strings=True)),
    "colours_outside_look": ("§2", "a colour or a reversed cell named outside tui/look.rs",
                             lambda: grep(r"\bColor::|\bREVERSED\b", exclude=("src/tui/look.rs", "src/tui/widgets.rs"))),
    "marks_outside_look": ("§2", "a state's mark on a screen that is not one of tui/look.rs's",
                           lambda: grep(r"[⚠✗✘✔◉☑☒★☆◐]|(?<!\} )▶", files=[p for p in rust_files() if p.startswith("src/tui/") and p not in ("src/tui/look.rs", "src/tui/widgets.rs")], in_strings=True)),
    "inner_words_on_screens": ("§14", "a word of Magvault's inside in a screen's text (Forgejo issue 77)",
                               lambda: [h for h in grep(r'''"[^"]*\b(sudo|serve|SSH|path\.conf|magvault\.conf|datasets?|SHA-256|committer|spool)\b[^"]*"''', files=tui_files(), in_strings=True) if not h.startswith("src/tui/server/plain.rs")]),
    "stored_words_on_screens": ("§14", "a screen says location, Unassigned or Project manager, which only files and commands keep",
                                stored_words_on_screens),
    "old_project_words": ("§14", "a text a person can see says temp project, (T) or real project (Forgejo issue 100)",
                          old_project_words),
    "action_literals": ("§14", "request actions as string literals",
                        # A column read by name (`text("requirements")`) is not an action, nor is a
                        # word of the player's own protocol (`close`).
                        lambda: grep(r'(?<!text\()(?<!opt_text\()"(create|merge|approve|rename|requirements|close|reopen|encoder-[a-z]+|job-[a-z]+)"',
                                     exclude=("src/player/",), in_strings=True)),
    "meta_key_literals": ("§14", "meta keys spelled outside src/db.rs",
                          lambda: grep(r"""['"](schema_version|encoder_paused|encoder_backend|encoder_ffmpeg|encoder_settings)['"]""",
                                       exclude=("src/db/",), in_strings=True)),
    "positional_row_reads": ("§15", "database rows read by column position (`r[0].s()`)",
                             lambda: grep(r"\b\w+\[\d+\]\.(s|int|text)\(\)")),
    "sql_in_tui_or_cli": ("§15", "SQL in the TUI or the CLI",
                          lambda: grep(r'"\s*(SELECT|INSERT|UPDATE|DELETE)\b', exclude=tuple(p for p in rust_files() if not (p.startswith("src/tui/") or p in ("src/main.rs", "src/cli.rs") or p.startswith("src/cli/"))), in_strings=True)),
    "hand_written_transactions": ("§15", "transactions opened by hand outside src/db.rs (`.begin()`)",
                                  lambda: grep(r"\.begin\(\)", exclude=("src/db/",))),
    "ignored_results": ("§15/§4", "`let _ =` without a comment saying why (same or previous line)", lambda: uncommented_ignores()),
    "ignored_db_writes": ("§15", "`let _ =` on a database call", lambda: grep(r"\blet _ = (self\.)?db\.")),
    "unwrap_calls": ("§4", "`.unwrap()` in production code", lambda: grep(r"\.unwrap\(\)")),
    "cli_uses_tui": ("§2", "the command line using TUI code (other than starting a TUI)",
                     lambda: grep(r"\btui::(?!(server|client|setup)::run\(|password::ask\()", files=[f for f in rust_files() if f.startswith("src/cli/")])),
    "read_errors_as_defaults": ("§4", "a file read whose error becomes a default (empty, off, not there)",
                                read_errors_as_defaults),
    "errors_matched_by_text": ("§4", "errors or tool output matched or parsed by their wording",
                               lambda: grep(r"\.(0|msg\(\))\.(contains|starts_with|ends_with)\("
                                            r"|\b(stderr|msg|err|why)\.(contains|starts_with|ends_with|split_once)\("
                                            r"|\.msg\.(contains|starts_with|ends_with)\(")),
    "prints_in_core": ("§9", "println!/print!/eprintln!/eprint! outside the CLI, help and output modules",
                       lambda: grep(r"\b(e?println|e?print)!\(", exclude=CORE_PRINT_OK)),
    # build.rs runs git at build time to name the commit; it is compiled on its own and
    # cannot reach src/cmd.rs, and nothing it starts runs in Magvault itself.
    "commands_outside_cmd": ("§10", "external programs started outside src/cmd.rs (`Command::new`)",
                             lambda: grep(r"\bCommand::new\(", exclude=("src/cmd.rs", "build.rs"))),
    "unsafe_outside_sys_db": ("§10", "`unsafe` outside src/sys.rs and src/db.rs",
                              lambda: grep(r"\bunsafe\b", exclude=("src/sys.rs", "src/db/"))),
    "extern_c_outside_sys_db": ("§10", "libc declarations outside src/sys.rs and src/db.rs",
                                lambda: grep(r'extern "C" \{', exclude=("src/sys.rs", "src/db/"), in_strings=True)),
    "global_statics": ("§19", "`static` items (allowed: output sink, log, tool paths, signal flag)",
                       lambda: grep(r"^\s*(pub(\([^)]*\))?\s+)?static\s")),
    "dated_comments": ("§6", "comments that carry history: a hardware test, retest, review, audit, wave or slice",
                       lambda: [h for h in grep_raw(HISTORY, rust_files()) if "//" in h.split(":", 2)[2]]),
    "modules_without_doc": ("§6", "Rust modules without a //! module doc", no_module_doc),
    "modules_without_unit_tests": ("§7", "production modules over 100 lines with no #[test]", no_unit_tests),
    "e2e_fixed_sleeps": ("§7", "fixed `sleep` lines in the e2e scripts (poll instead)", e2e_sleeps),
    "serve_words_outside_gate": ("§14", "serve's state words (`serve alive`, `serve down: `) outside src/gate.rs (use ServeState)",
                                 lambda: grep(r'"serve (alive|down|state unknown)', exclude=("src/gate.rs",), in_strings=True)),
    "shared_keys_in_screens": ("§20", "F1 handled in a screen, not in the shared key layer (tui/server/keys.rs, tui/client/keys.rs)",
                               lambda: grep(r"KeyCode::F\(1\)", files=tui_files("src/tui/server/") + tui_files("src/tui/client/"),
                                            exclude=("src/tui/server/keys.rs", "src/tui/client/keys.rs"))),
    "list_moves_by_hand": ("§20", "↑ and ↓ read outside src/tui/nav.rs, so PgUp, PgDn, Home and End do not work there (use nav::moves)",
                           lambda: grep(r"KeyCode::(Up|Down)\b", files=tui_files("src/tui/"), exclude=("src/tui/nav.rs",))),
    "requests_outside_tracker": ("§20", "server TUI requests sent to serve outside the loop's tracker (tui/server/run.rs)",
                                 lambda: grep(r"\bprojects::submit\(", files=tui_files("src/tui/server/"), exclude=("src/tui/server/run.rs",))),
    "requests_built_by_hand": ("§3", "requests made with Request::new outside src/projects/ (use its typed constructor)",
                               lambda: grep(r"\bRequest::new\(", exclude=("src/projects/",))),
    "text_decisions": ("§4", "our own words (status, refusal, title) compared to decide something",
                       lambda: grep(TEXT_DECISION, in_strings=True)),
    "server_folder_by_name": ("§2", "a new server's folder (`/srv/magvault`) written outside its owner (ask the settings; D68)",
                              lambda: grep(r"/srv/(exports/)?magvault", exclude=("src/shared/setup_rules.rs",), in_strings=True)),
    "gate_opens_the_database": ("§2", "the live database opened by a gate (it answers from the published catalogue and lists)",
                                lambda: grep(r"\bopen_readonly\(|\bdb_file\(", files=[f for f in rust_files() if f.endswith("gate.rs")])),
    "bool_parameters": ("§3", "functions taking a `bool` parameter (review: enum where unclear)", bool_params),
}


def main():
    args = sys.argv[1:]
    if args[:1] == ["--list"]:
        name = args[1]
        for hit in MEASURES[name][2]():
            print(hit)
        return
    if args[:1] == ["--explain"]:
        for name, (rule, text, _) in MEASURES.items():
            print(f"{name:28} {rule:7} {text}")
        return
    for name, (_, _, fn) in MEASURES.items():
        print(f"{name} {len(fn())}")


if __name__ == "__main__":
    main()
