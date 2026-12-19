#!/usr/bin/env bash
# Compliance ratchet (docs/compliance-rework-plan.md, wave 0): counts the coding-rulebook
# breaches that can be counted (tests/compliance/measure.py) and compares them with
# tests/compliance-baseline.txt.
#
#   tests/compliance.sh            fail if any count is higher than the baseline, or lower
#                                  (then the baseline must be lowered in the same commit)
#   tests/compliance.sh --update   write the current counts; refused if any count rose
#   tests/compliance.sh --list <measure>    the places behind one count
#   tests/compliance.sh --explain           what each measure counts (rule)
#
# It also runs tests/compliance/owners.py: the Owners table and the baseline must name the
# same measures, and every test the table names must exist.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
MEASURE="$REPO/tests/compliance/measure.py"
BASE="$REPO/tests/compliance-baseline.txt"
case "${1:-}" in
  --list|--explain) exec python3 -I "$MEASURE" "$@" ;;
esac
# The Owners table in docs/architecture.md names every measure, and only those (rulebook §2).
python3 -I "$REPO/tests/compliance/owners.py"
NOW=$(python3 -I "$MEASURE")
worse=() better=()
while read -r name count; do
  base=$(awk -v n="$name" '$1 == n {print $2}' "$BASE" 2>/dev/null || true)
  if [ -z "$base" ]; then worse+=("$name: new measure, $count (not in the baseline)"); continue; fi
  if [ "$count" -gt "$base" ]; then worse+=("$name: $base → $count")
  elif [ "$count" -lt "$base" ]; then better+=("$name: $base → $count"); fi
done <<<"$NOW"
if [ "${1:-}" = "--update" ]; then
  if [ "${#worse[@]}" -gt 0 ] && [ -s "$BASE" ] && [ "${FORCE_NEW_MEASURE:-}" != 1 ]; then
    printf 'compliance: not updated, counts rose:\n'; printf '  %s\n' "${worse[@]}"; exit 1
  fi
  { echo "# Compliance ratchet baseline (tests/compliance.sh). Counts may only go down."
    echo "# Lower it in the same commit that fixes the cases: tests/compliance.sh --update"
    echo "$NOW"; } > "$BASE"
  echo "compliance: baseline written"; exit 0
fi
if [ "${#worse[@]}" -gt 0 ]; then
  printf 'compliance: FAIL, rulebook breaches went up:\n'; printf '  %s\n' "${worse[@]}"
  echo "  See: tests/compliance.sh --list <measure>"; exit 1
fi
if [ "${#better[@]}" -gt 0 ]; then
  printf 'compliance: counts went down; lower the baseline in this commit (tests/compliance.sh --update):\n'
  printf '  %s\n' "${better[@]}"; exit 1
fi
echo "compliance: no count above the baseline ($(grep -vc '^#' "$BASE") measures)"
