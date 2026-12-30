#!/usr/bin/env bash
# `magvault-setup` (share/package/setup) with doubles for systemd, dpkg and sudo: whatever it
# finds, it ends with Magvault or with a plain sentence, and never waits for nothing.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkdir "$T/bin"
double() { printf '#!/bin/sh\n%s\n' "$2" > "$T/bin/$1"; chmod +x "$T/bin/$1"; }
# $T/service holds the service's state, $T/packages what is installed.
double systemctl "case \"\$*\" in
  *ActiveState*) cat $T/service ;; *Job*) ;;
  start*) echo \"\$*\" >> $T/calls; $T/bin/work ;; *) echo \"\$*\" >> $T/calls ;; esac"
double dpkg-query "cat $T/packages; false"
double dpkg-reconfigure "echo dpkg-reconfigure >> $T/calls; $T/bin/work"
double sudo '"$@"'
double magvault 'echo "MAGVAULT OPEN"'
# The installation: two seconds of work, then a server.
double work "echo activating > $T/service; echo 'Installing Magvault: 40%' > $T/state
  (sleep 2; echo installed > $T/packages; echo 'done server' > $T/state; echo inactive > $T/service) >/dev/null 2>&1 &"

fresh() { rm -f "$T"/{state,kind,calls}; : > "$T/packages"; : > "$T/calls"; echo inactive > "$T/service"; }
run() {
    out=$(env -u DISPLAY -u WAYLAND_DISPLAY PATH="$T/bin:$PATH" MAGVAULT_SETUP_STATE="$T/state" \
        MAGVAULT_SETUP_KIND="$T/kind" timeout 20 "$REPO/share/package/setup/magvault-setup" <<<"" 2>&1) && code=0 || code=$?
}
expect() { # <what> <words in the output or the calls>
    grep -qF -- "$2" <<<"$out$(cat "$T/calls")" || { echo "setup package: $1: no \"$2\" in: $out (exit $code)" >&2; exit 1; }
}

fresh; echo installed > "$T/packages"; run
expect "installed, after a restart" "already installed here"
expect "installed, after a restart" "MAGVAULT OPEN"

fresh; run
expect "never started, no answer kept" "dpkg-reconfigure"
expect "never started, no answer kept" "Installing Magvault: 40%"
expect "never started, no answer kept" "MAGVAULT OPEN"

fresh; echo server > "$T/kind"; run
expect "never started, answer kept" "start --no-block magvault-setup.service"
expect "never started, answer kept" "MAGVAULT OPEN"

fresh; "$T/bin/work"; run
expect "under way" "Installing Magvault: 40%"
expect "under way" "MAGVAULT OPEN"

fresh; double sudo 'exit 1'; run
expect "password refused" "Magvault is not installed"
[ "$code" = 1 ] || { echo "setup package: password refused: exit $code" >&2; exit 1; }

fresh; echo installed > "$T/packages"; echo "done field" > "$T/state"; run
expect "a field computer before its restart" "Enter restarts this computer"
echo "setup package: ok"
