#!/usr/bin/env bash
# Behaviour recording (the "contract", docs/compliance-rework-plan.md wave 0).
#
# Runs one fixed scenario through the CLI (server, serve, client over the local test
# gate, a folder field set) and records what a user, client or test can observe:
#   transcript.txt  every command's stdout, stderr and exit code, plus every command's help
#   logs.txt        the server and client log lines (wording; time stamps dropped)
#   files.txt       every text file Magvault wrote (configs, magcards, MHL, lists, exports,
#                   requests, results, caches)
#   schema.txt      the database schema and meta keys
# Generated IDs, times, paths, the account and host names are normalised
# (tests/contract/normalize.py). The result is compared with tests/contract/golden/.
#
#   tests/contract/run.sh            compare; exit 1 on any difference
#   tests/contract/run.sh --update   write the reference copies (only for an intended
#                                    change; name the change in the commit message)
#
# Deterministic on any machine: fixed file contents and dates, TZ=UTC, LC_ALL=C, the rsync
# ffprobe and ffmpeg test doubles always (tests/contract/fake-bin), `encoder: cpu` and a
# paused encoder queue (nothing is encoded).
# Needs: cargo, python3. No root.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$REPO/tests/contract"
# pass/fail/expect_fail are not used here (run records every outcome); wait_for and gate are.
source "$REPO/tests/lib.sh"
W="$REPO/target/contract-work"
GOLD="$HERE/golden"
UPDATE=0
[ "${1:-}" = "--update" ] && UPDATE=1

rm -rf "$W"
mkdir -p "$W/out"
OUT="$W/out"
MV="$REPO/target/release/magvault"
# An account without a Rust toolchain uses the binary already built in target/release.
if command -v cargo >/dev/null; then
  build_release
fi
[ -x "$MV" ] || { echo "contract: no $MV: build it first (cargo build --release)" >&2; exit 2; }
# Test doubles for rsync, ffprobe and ffmpeg: the same output on every machine.
export PATH="$HERE/fake-bin:$REPO/tests/fake-bin:$PATH" TZ=UTC LC_ALL=C
unset MAGVAULT_CONFIG
ME=$(id -un)
HOST=$(hostname)
RAW="$W/transcript.raw"
: > "$RAW"

# run <label> <command...>: record stdout, stderr and the exit code (never fails itself).
run() {
  local label="$1" rc=0
  shift
  "$@" > "$W/o" 2> "$W/e" < /dev/null || rc=$?
  {
    local cmd="$*"
    printf '### %s\n$ %s\n--- stdout\n' "$label" "${cmd//$MV/magvault}"
    cat "$W/o"
    printf -- '--- stderr\n'
    cat "$W/e"
    printf -- '--- exit %s\n\n' "$rc"
  } >> "$RAW"
}
die() { echo "contract: $*" >&2; exit 2; }
# Encoder jobs are listed by creation time in whole seconds (then by random UUID): steps
# that queue a job wait for the next second, so the listing order is the same every run.
tick() { sleep 1.1; }
SCFG="$W/server"; SRV="$W/srv"; CCFG="$W/client"; CLI="$W/cli"
ms() { "$MV" --config "$SCFG" "$@"; }
mc() { "$MV" --config "$CCFG" "$@"; }
alive() { grep -q '^alive' "$SRV/event_folder/answers/serve.alive" 2>/dev/null \
  && grep -q '^alive' "$SRV/event_folder/answers/producer/serve.alive" 2>/dev/null; }
no_client_lines() { [ -z "$(find "$SRV/mags/.incoming/.clients" -name '.client-log*' 2>/dev/null)" ]; }

# Fixed bytes (not random): the same hashes on every run and machine.
fixed() { python3 -I -c '
import hashlib, sys
n, seed, out = int(sys.argv[1]), sys.argv[2].encode(), bytearray()
block = hashlib.sha256(seed).digest()
while len(out) < n:
    block = hashlib.sha256(block).digest(); out += block
sys.stdout.buffer.write(bytes(out[:n]))' "$1" "$2"; }

# ---- help (every command) -------------------------------------------------------------------
run "help" "$MV" --help
run "version" "$MV" --version
run "about" "$MV" about
# The last three are run by programs only, so the list leaves them out.
for c in $({ "$MV" --help | awk '/^  [a-z-]+ {2,}/{print $1}'; printf '%s\n' gate authorized-keys upgrade; } | sort -u); do
  run "help $c" "$MV" help "$c"
done
run "help: unknown command" "$MV" help bogus
run "unknown command" "$MV" --config "$W/none" bogus

# ---- server ---------------------------------------------------------------------------------
run "server init" ms init --root "$SRV"
run "server init again" ms init
printf 'format: magvault-locations/1\nE2E-Field | in use | 2026-12-21T00:00:00Z | e2e\n' > "$SCFG/locations.txt"
printf 'encoder: cpu\n' >> "$SCFG/magvault.conf"
run "client init" mc init --mode client --root "$CLI"
cat >> "$CCFG/path.conf" <<EOF
# test only: run the gate locally instead of over SSH
server_transport: local
local_spool: $SRV/mags/.incoming/.clients
local_results: $SRV/event_folder/answers
local_label: dit-a
local_config: $SCFG
EOF
run "server command in a client config" mc reconcile --all
run "client command in a server config" ms sync
run "projects without serve" ms projects create Early --require-fps 25 --wait 1
run "status (server, serve not running)" ms status
# The health file (PLAN.md D34) goes to a test path instead of /run/magvault/health.
export MAGVAULT_HEALTH_FILE="$W/run/health"
mkdir -p "$W/run"
run "status --check (serve not running)" ms status --check

"$MV" --config "$SCFG" serve > "$W/serve.out" 2>&1 &
SERVE=$!
trap 'kill "$SERVE" 2>/dev/null || true' EXIT
wait_for 10 alive || die "serve did not start"
wait_for 10 test -s "$MAGVAULT_HEALTH_FILE" || die "serve wrote no health file"
run "status --check (serve running)" ms status --check
run "encoder pause" ms encoder pause
run "encoder status (paused, nothing queued)" ms encoder status

run "projects create Field" ms projects create Field --require-fps 25 --require-resolution HD --notes "Main unit"
run "projects create Spare" ms projects create Spare --require-fps 50
run "projects create: no frame rate" ms projects create NoFps
run "projects create: name in use" ms projects create field --require-fps 25
run "projects rename" ms projects rename Spare --name Spare2
run "projects requirements" ms projects requirements Spare2 --require-fps 30 --require-gop long-GOP
run "projects close" ms projects close Spare2
run "projects reopen" ms projects reopen Spare2
run "projects list" ms projects
run "projects list --all" ms projects --all

# A fixed card: two clips, a sidecar and other files, fixed bytes and times.
CARD="$W/cards/vol/A7SIII_128"
mkdir -p "$CARD/PRIVATE/M4ROOT/CLIP" "$CARD/DCIM/100MSDCF" "$CARD/MISC"
fixed 200000 clip1 > "$CARD/PRIVATE/M4ROOT/CLIP/C0001.MP4"
fixed 150000 clip2 > "$CARD/PRIVATE/M4ROOT/CLIP/C0002.MP4"
printf '<xml>sidecar</xml>\n' > "$CARD/PRIVATE/M4ROOT/CLIP/C0001M01.XML"
printf 'card info\n' > "$CARD/INFO.TXT"
printf 'spaces in name\n' > "$CARD/MISC/ note with spaces .txt"
fixed 30000 still > "$CARD/DCIM/100MSDCF/DSC00001.JPG"
find "$CARD" -exec touch -h -d '2025-05-20 14:00:00' {} +

run "ingest: no confirmation without a terminal" ms ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii
run "ingest: bad shoot date" ms ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2025-02-30 --yes
run "ingest: new temp needs a frame rate" ms ingest --location E2E-Field "$CARD" --project Dusk --camera sony-a7siii --yes
tick
run "server ingest" ms ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2025-05-20 --notes "Stage left" --yes
F1=$(awk '/^ingested /{print $2}' "$W/o")
[ -n "$F1" ] || die "server ingest failed"
run "reconcile one" ms reconcile "$F1"
run "reconcile all" ms reconcile --all --verify-hashes
cp "$SRV/mags/$F1/INFO.TXT" "$W/info.keep"
printf 'changed\n' > "$SRV/mags/$F1/INFO.TXT"
run "reconcile: integrity problem" ms reconcile "$F1"
cp "$W/info.keep" "$SRV/mags/$F1/INFO.TXT"
touch -d '2025-05-20 14:00:00' "$SRV/mags/$F1/INFO.TXT"
# In a later second than the problem: only then does it clear it.
tick
run "reconcile: put right again" ms reconcile "$F1" --verify-hashes
run "project-log" ms project-log Field
run "projects show" ms projects show Field
run "projects show: unknown project" ms projects show Nope
run "encoder status (one 320p job waiting)" ms encoder status
run "status (server)" ms status

# ---- client over the local test gate ---------------------------------------------------------
run "client status" mc status
run "client projects" mc projects
run "client projects new" mc projects new Dawn --require-fps 50 --require-resolution HD --notes "B cam"
run "client projects new: name in use" mc projects new field --require-fps 25
run "client projects edit" mc projects edit Dawn --name Dawn2 --require-fps 25
run "client projects delete" mc projects delete Dawn2 --yes
run "client cards" mc cards --scan-root "$W/cards/vol"
run "client cards --details" mc cards --details --scan-root "$W/cards/vol"
tick
run "client ingest to staging and server" mc ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2025-05-21 --yes --scan-root "$W/cards/vol"
run "client ingest: already dumped" mc ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2025-05-21 --yes
run "client staging" mc staging
run "client staging clean: one backup only" mc staging clean --yes
run "client projects new Dusk" mc projects new Dusk --require-fps 25 --notes "Night unit"
run "client ingest into a local temp" mc ingest --location E2E-Field "$CARD" --project Dusk --camera sony-a7siii --shoot-date 2025-05-22 --yes --force --no-sync
run "client sync" mc sync
wait_for 10 no_client_lines || true

# A folder field set (two folders standing in for the drives).
USB="$W/usb"
mkdir -p "$USB/FIELD-B_M" "$USB/FIELD-B_S"
for role in master slave; do
  d=$([ $role = master ] && echo FIELD-B_M || echo FIELD-B_S)
  printf 'format: magvault-backup/1\nrole: %s\nset_id: 11111111-2222-4333-8444-555555555555\nset_size: 1073741824\nlabel: FIELD-B\ncreated: 2026-11-26T20:00:00Z\nhost: test\n\n# mags\n# mag_folder | state | updated\n' "$role" > "$USB/$d/magvault-backup.txt"
done
run "usb status" mc usb status --scan-root "$USB"
run "client ingest to the field set" mc ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2025-05-23 --yes --force --via set --set FIELD-B --scan-root "$USB" --no-sync
run "usb status (pending)" mc usb status --scan-root "$USB"
run "client status (pending on the field set)" mc status --scan-root "$USB"
run "usb clean refused while pending" mc usb clean --set FIELD-B --yes --scan-root "$USB"
tick
run "client sync (field set)" mc sync --scan-root "$USB"
run "usb status (synced)" mc usb status --scan-root "$USB"

# ---- Job card, producer key, gate --------------------------------------------------------------
run "jobcard list" mc jobcard
run "jobcard: normal key refused" mc jobcard Field --require-fps 50
printf 'producer_keys: dit-a\n' >> "$SCFG/magvault.conf"
wait_for 10 grep -qx dit-a "$SRV/event_folder/answers/producers.txt" || die "producer key not published"
run "jobcard: producer key" mc jobcard Field --require-gop long-GOP
run "gate ping" gate "ping" dit-a
# The gate reads only /run/magvault/health (never MAGVAULT_HEALTH_FILE): none here.
run "gate health (always /run/magvault/health)" gate "health" dit-a
run "gate role (producer)" gate "role" dit-a
run "gate role (normal key)" gate "role" dit-b
run "gate refused command" gate "rm -rf /" dit-a
run "gate encoder refused" gate "encoder pause" dit-b
run "client encoder refused" mc encoder status

# ---- Project manager on server temps, encoder queue ---------------------------------------------
run "projects list (with the temp)" ms projects
tick
run "projects merge Dusk into Field" ms projects merge Dusk --into Field
run "projects approve: not a temp" ms projects approve Field
run "encoder status (jobs waiting)" ms encoder status
run "encoder clips" ms encoder clips "$F1"
run "encoder clips: unknown mag" ms encoder clips nope
run "encoder new: unknown profile" ms encoder new "$F1" --profile ghost
run "encoder new: file not in the mag" ms encoder new "$F1" --profile default-320p --file nope.MP4
tick
run "encoder new" ms encoder new "$F1" --profile default-320p --file PRIVATE/M4ROOT/CLIP/C0001.MP4
J=$(ms encoder status | awk '!n && $2 == "custom" {print $1; n=1}')
[ -n "$J" ] || die "ad-hoc job not listed"
run "encoder priority" ms encoder priority "$J" 3
run "encoder show" ms encoder show "$J"
run "encoder show: unknown job" ms encoder show ffffffff
run "encoder priority: out of range" ms encoder priority "$J" 12
run "encoder cancel" ms encoder cancel "$J"
run "encoder retry: unknown job" ms encoder retry ffffffff
run "encoder requeue" ms encoder requeue "$J"
run "encoder status (final)" ms encoder status
run "bins (none yet)" ms bins
run "bins show: unknown export" ms bins show Nope
run "logs: bad level" ms logs --level LOUD
run "client logs: the encoder refusal" mc logs --level WARN --module encoder
run "client bins refused" mc bins
run "settings (server)" ms settings
run "settings set: not a root" ms settings set events /tmp/x
run "settings (client)" mc settings
run "client settings set: bad user" mc settings set server_user Bad
run "zmags (list)" ms zmags
run "zmags mags" ms zmags mags
run "zmags copy: unknown zmag" ms zmags copy nope zmag-09
run "zmags forget: unknown zmag" ms zmags forget zmag-09
run "zmags check: unknown zmag" ms zmags check zmag-09
run "zmags check: --stop with a mag" ms zmags check zmag-09 nope --stop
run "zmags: unknown action" ms zmags frobnicate
run "zmags eject: unknown zmag" ms zmags eject zmag-09
run "zmags clear: nothing waits" ms zmags clear
run "zmags new: needs a role" ms zmags new sdx sdy
run "zmags smart: not a disk" ms zmags smart sda1
run "zmags status: --role refused" ms zmags status zmag-01 --role primary
run "access (nobody yet)" ms access
run "access remove: nobody" ms access remove mg_nobody --yes
run "keys (none yet)" ms keys
run "keys add" ms keys add cart-a "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn someone@host"
run "keys add: the same key again" ms keys add cart-b "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn someone@host"
run "keys add: not a label" ms keys add "Cart B" "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn someone@host"
run "keys (one)" ms keys list
run "keys revoke: unknown" ms keys revoke nope --yes
run "keys revoke" ms keys revoke cart-a --yes
run "keys add: a reader key" ms keys add cuda "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn" --folders mags,catalogue --kbps 5000
run "keys add: a reader key for no folder there is" ms keys add cudb "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn" --folders db
run "keys set" ms keys set cuda --folders exports,mags
run "keys revoke: a reader key" ms keys revoke cuda --yes
run "keys generate: --out not a full path" ms keys generate cart-c --out cart-c.key
LM=$(ms logging show "$(ms logging | awk 'NR==2 {print $1}')" | sed -n 's/^folder   //p')   # the list names it (D2)
LC=$(ms logging show "$LM" | awk '!n && /^PRIVATE.*  \(/ {print $1; n=1}')   # the first clip; reads to the end: no broken pipe
[ -n "$LM" ] && [ -n "$LC" ] || die "no mag or clip to log"
run "logging (list)" ms logging
run "logging set" ms logging set "$LM" "$LC" type=wildlife size=wide "movements=pan; zoom" "animals=lion; painted dog" "description=dusk at the river" rating=4 slow_motion=yes
run "logging set: an animal not in the catalogue" ms logging set "$LM" "$LC" "animals=Unicorn"
run "logging set: cleared, by the clip's number" ms logging set "$LM" 2 rating=
run "logging species" ms logging species painted
run "logging note: the clip" ms logging note "$LM" "$LC" "who is this ranger?"
run "logging note: the mag" ms logging note "$LM" "wind all day"
run "logging operator: not on the list" ms logging operator "$LM" "Nobody Known"
run "logging set: not a field" ms logging set "$LM" "$LC" mood=calm
run "logging show" ms logging show "$LM"
run "logging imports: none" ms logging imports
printf 'format: magvault-import/1\nsource: speciesnet\nmag: %s\ncreated: 2026-01-02T03:04:05Z\n%s\tanimal\tCheetah\t0.91\n%s\tanimal\tLion\t0.99\n' "$LM" "$LC" "$LC" > "$W/import.txt"
mv "$W/import.txt" "$SRV/event_folder/imports/speciesnet--$LM.txt"
import_seen() { ms logging imports | grep -q speciesnet; }
wait_for 10 import_seen || true
run "logging imports" ms logging imports
run "logging imports: a mag" ms logging imports "$LM"
run "logging import: not that sure" ms logging import "$LM" --min 0.95 --yes
run "logging import" ms logging import "$LM" --yes
run "logging complete: unlogged clips" ms logging complete "$LM"
run "mags (one project)" ms mags --project Field
run "mags show" ms mags show "$LM"
run "mags search (the location and the camera)" ms mags search e2e-field a7siii
run "mags search: nothing matches" ms mags search zebra
run "client mags search: the server's" mc mags search dusk
run "mags copy (to Unassigned)" ms mags copy "$LM" --into Unassigned
run "mags move: into a project it is in" ms mags move "$LM" --project Unassigned --into Field
run "mags remove (from Unassigned)" ms mags remove "$LM" --project Unassigned
run "mags move: needs --into" ms mags move "$LM" --project Field
run "client mags remove: the server admin's" mc mags remove "$LM" --project Field
run "mags pull: gone with the client Library (D35)" ms mags pull "$LM"
run "exports (none yet)" ms exports
run "exports new" ms exports new Cuts --project Field
run "exports new: the same name" ms exports new Cuts --project Field
# serve's export worker polls every 5 s: each copy is waited for, so the record never
# depends on how fast the commands ran.
# lines <n> <text> <file or folder>: exactly n lines there have it.
lines() { [ "$(grep -rhs -- "$2" "$3" | wc -l)" = "$1" ]; }
copied() { wait_for 60 lines "$1" '| done' "$SRV/bins/Cuts/exportcard.txt" || die "the export was not copied"; }
run "exports add" ms exports add Cuts "$LM"
wait_for 60 grep -rqs 'Cuts is complete: 1 mag' "$SRV/logs" || die "the export was not copied"
# --all is one request, so the worker cannot finish some of the mags before the rest are asked.
run "exports add --all (the rest of the project)" ms exports add Cuts --all
copied 4
run "exports add: the same mag again (checked again)" ms exports add Cuts "$LM"
copied 4
run "exports add --all: nothing left" ms exports add Cuts --all
run "exports show" ms exports show Cuts
run "exports start: gone (D35)" ms exports start Cuts
# What people did to an export over Samba (D38).
run "exports check (every hash)" ms exports check Cuts
wait_for 60 lines 4 'full check of .*every hash is right' "$SRV/logs" || die "the full check did not end"
CLIP="$(find "$SRV/bins/Cuts" -name '*.MP4' | sort | sed -n 1p)"
rm "$CLIP"
run "bins show: a file was deleted (changed)" ms bins show Cuts
run "exports show: a file was deleted (changed)" ms exports show Cuts
run "exports add: a changed mag is put right" ms exports add Cuts "$LM"
wait_for 30 test -f "$CLIP" || die "the deleted file did not come back"
copied 4
rm -r "$SRV/bins/Cuts"
run "bins: an export was deleted (removed)" ms bins
run "exports check: a removed export" ms exports check Cuts
run "exports new: a removed export comes back, empty" ms exports new Cuts --project Field
run "exports show: brought back" ms exports show Cuts
run "exports add: to the one brought back" ms exports add Cuts "$LM"
copied 1
run "client logging refused" mc logging
run "client logging proxies: an empty cache" mc logging proxies
run "client mags show (through the gate)" mc mags show "$LM"
run "client exports: the server admin's (D35)" mc exports show Cuts
run "profiles (encoders)" ms profiles --type encoder
run "profiles show" ms profiles show default-320p
run "profiles set: default_gamma off its list" ms profiles set sony-a7siii default_gamma=HLG
run "profiles copy" ms profiles copy default-320p review-540 height=540
run "profiles new: a camera without its lists" ms profiles new test-cam --type camera
run "profiles delete --yes" ms profiles delete review-540 --yes
run "client profiles refused" mc profiles
# Last: the bins root moves (no data is moved), so later reads would not find the cards.
run "settings set (serve applies it)" ms settings set bins "$W/bins-moved"

# ---- stop serve, then record -------------------------------------------------------------------
# serve checks the mag whose integrity problem was made above once a minute: waited for, so
# that the record is the same however fast the commands ran.
wait_for 90 grep -rqs 'checks out again: every hash is right' "$SRV/logs" || die "the once-a-minute check did not come"
wait_for 10 no_client_lines || true
kill -INT "$SERVE"; wait "$SERVE" 2>/dev/null || true
trap - EXIT
python3 -I "$HERE/normalize.py" "$W" "$ME" "$HOST" < "$RAW" > "$OUT/transcript.txt"
{ echo "### serve (stdout and stderr)"; cat "$W/serve.out"; } | python3 -I "$HERE/normalize.py" "$W" "$ME" "$HOST" >> "$OUT/transcript.txt"
python3 "$HERE/snapshot.py" "$W" "$OUT" "$ME" "$HOST"

if [ "$UPDATE" = 1 ]; then
  mkdir -p "$GOLD"
  cp "$OUT"/*.txt "$GOLD/"
  echo "contract: reference copies written to tests/contract/golden/"
  exit 0
fi
if diff -ru "$GOLD" "$OUT" > "$W/contract.diff"; then
  echo "contract: observable behaviour unchanged"
else
  cat "$W/contract.diff"
  echo "contract: FAIL observable behaviour changed (output, exit codes, log wording or file formats)."
  echo "  If the change is intended: tests/contract/run.sh --update, and name it in the commit message."
  exit 1
fi
