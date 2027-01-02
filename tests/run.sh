#!/usr/bin/env bash
# The test entry point (rulebook §7, docs/compliance-rework-plan.md Q3).
#
#   tests/run.sh fast   per commit (~2 min): rustfmt check, clippy -D warnings, unit tests,
#                       Phase 0 e2e, the behaviour recording (output, exit codes, log
#                       wording, file formats), the compliance ratchet and the third-party
#                       licence list, the setup package's command, and (as root)
#                       the first step of an older server's update, and what stops the
#                       setup of a new one
#   tests/run.sh full   before every push and at the end of each wave: fast + the server and client e2e (tests/e2e-server-client.sh)
#                       (run as root to include the loop-device field-set sections)
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO"
mode="${1:-fast}"
case "$mode" in fast|full) ;; *) echo "usage: tests/run.sh [fast|full]" >&2; exit 2 ;; esac
step() { printf '\n==== %s\n' "$*"; }
t0=$(date +%s)
step "rustfmt";     cargo fmt --check
step "clippy";      cargo clippy --offline --all-targets --quiet -- -D warnings
step "unit tests";  out=$(cargo test --offline --quiet 2>&1) || { echo "$out"; exit 1; }
                    grep "^test result" <<<"$out"
step "Phase 0 e2e"; bash tests/e2e.sh | tail -1
step "behaviour recording"; bash tests/contract/run.sh
step "compliance";  bash tests/compliance.sh
step "third-party list"; bash tests/third-party.sh
step "setup package"; bash tests/setup-package.sh
step "older server"; bash tests/older-server.sh
step "new server"; bash tests/new-server.sh
step "two logins"; bash tests/two-logins.sh
if [ "$mode" = full ]; then
  [ "$(id -u)" = 0 ] || echo "NOTE: not root: the server and client e2e skips its loop-device sections"
  step "server and client e2e"; bash tests/e2e-server-client.sh | tail -1
fi
printf '\nALL %s CHECKS PASSED in %s s\n' "$(tr a-z A-Z <<<"$mode")" "$(( $(date +%s) - t0 ))"
