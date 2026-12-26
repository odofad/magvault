# Shared helpers for the shell test scripts (tests/e2e.sh, tests/e2e-server-client.sh and its
# parts, tests/contract/run.sh). Sourced, never run. The caller sets REPO; `gate` also needs
# MV and SRV (the server's data root).

# The release build the scripts run (a no-op when it is current).
build_release() {
  cargo build --release --offline --quiet --manifest-path "$REPO/Cargo.toml" 2>/dev/null \
    || cargo build --release --quiet --manifest-path "$REPO/Cargo.toml"
}

# The real rsync when installed, else the test double tests/fake-bin/rsync on PATH.
rsync_or_double() {
  if ! command -v rsync >/dev/null || [ "${MAGVAULT_E2E_FAKE_RSYNC:-}" = 1 ]; then
    echo "NOTICE: real rsync not used; tests/fake-bin/rsync (test double) is on PATH"
    export PATH="$REPO/tests/fake-bin:$PATH"
  fi
}

# `<command> | has <grep options and pattern>`: a `grep -q` that reads to the end. grep itself
# leaves at the first match, the command then dies of SIGPIPE, and `pipefail` fails the check.
has() { local t; t=$(cat); grep -q "$@" <<<"$t"; }

pass() { printf '  ok  %s\n' "$*"; }
fail() { printf '  FAIL %s\n' "$*"; exit 1; }

# expect_fail <description> <text the output must contain> <command…>: the command fails and
# says so.
expect_fail() {
  local what="$1" needle="$2" out; shift 2
  if out=$("$@" 2>&1); then echo "$out"; fail "$what: command succeeded"; fi
  grep -qF -- "$needle" <<<"$out" || { echo "$out"; fail "$what: expected message containing: $needle"; }
  pass "$what"
}

# wait_for <seconds> <command…>: poll every 0.1 s until the command succeeds, in place of a
# fixed sleep. On a time-out it fails; the check after it says what was missing.
wait_for() {
  local n=$(( $1 * 10 )); shift
  for _ in $(seq "$n"); do "$@" && return 0; sleep 0.1; done
  return 1
}
not() { ! "$@"; }

# gate <words> [<client key>]: the client gate as SSH runs it for the key (default dit-a).
gate() {
  SSH_ORIGINAL_COMMAND="$1" "$MV" gate --spool "$SRV/mags/.incoming/.clients" \
    --results "$SRV/event_folder/answers" --client "${2:-dit-a}"
}
