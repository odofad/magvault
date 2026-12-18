#!/usr/bin/env bash
# The Rust crates Magvault is built from, with their licences, for the About page and the
# package's copyright file: share/third-party.txt (`magvault-third-party/1`).
#
#   tests/third-party.sh           check that share/third-party.txt matches Cargo.lock
#   tests/third-party.sh --update  write it again (after a dependency change)
#
# Read offline from `cargo metadata` (Cargo.lock and the local crate cache), for Linux on
# x86_64; every crate in the build, build-time ones included.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
FILE="$REPO/share/third-party.txt"
new=$(cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu \
        --manifest-path "$REPO/Cargo.toml" | python3 -I -c '
import json, sys
d = json.load(sys.stdin)
root = d["resolve"]["root"]
ids = {n["id"] for n in d["resolve"]["nodes"]}
rows = sorted((p["name"], p["version"], p.get("license") or "see its source")
              for p in d["packages"] if p["id"] in ids and p["id"] != root)
print("format: magvault-third-party/1")
print("# The Rust crates Magvault is built from: name, version, licence (SPDX).")
print("# Written by tests/third-party.sh from Cargo.lock; do not edit by hand.")
for name, version, lic in rows:
    print(f"{name} {version} {lic}")
')
if [ "${1:-}" = "--update" ]; then
  printf '%s\n' "$new" > "$FILE"
  echo "third-party: $(grep -vc '^#\|^format:' "$FILE") crates written to share/third-party.txt"
  exit 0
fi
if ! diff -u "$FILE" <(printf '%s\n' "$new"); then
  echo "third-party: share/third-party.txt does not match Cargo.lock: tests/third-party.sh --update" >&2
  exit 1
fi
echo "third-party: share/third-party.txt matches Cargo.lock"
