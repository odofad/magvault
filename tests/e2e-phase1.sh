#!/usr/bin/env bash
# End-to-end test of Phase 1: card discovery, client ingest (staging / field set / direct /
# mirror), server commit of client uploads (`magvault serve`), reconnect-and-sync, the
# client gate's refusals, field-set Clean rules, and — when run as root — Prepare / Clean
# on real ext4 field sets built from loop devices.
#
# Server and client run on this machine. The client uses `server_transport: local` (the
# gate runs as a local process and rsync writes straight into the spool); SSH, rrsync and
# the sudo prompt are covered by the courage checklist in docs/phase1.md.
#
# Uses the real rsync when installed, else tests/fake-bin/rsync. Root section needs
# losetup, mkfs.ext4, wipefs, mount (it creates /etc/magvault/allow-loop-devices for the
# duration of the test and removes it again if it was not there).
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
MEDIA="/media/${SUDO_USER:-root}"   # the helper mounts under /media/<sudo user>
W="$REPO/target/e2e1-work"
cleanup() {
  [ -n "${SERVE_PID:-}" ] && kill "$SERVE_PID" 2>/dev/null || true
  [ -n "${SERVE_PID:-}" ] && { wait "$SERVE_PID" 2>/dev/null || true; }
  if [ -n "${LOOPS:-}" ]; then
    for m in $MEDIA/FIELD-L_M $MEDIA/FIELD-L_S $MEDIA/FIELD-T_M $MEDIA/FIELD-T_S $MEDIA/FIELD-X_M; do mountpoint -q "$m" 2>/dev/null && umount "$m"; rmdir "$m" 2>/dev/null || true; done
    for l in $LOOPS; do losetup -d "$l" 2>/dev/null || true; done
  fi
  [ "${UDEV_PAUSED:-}" = 1 ] && udevadm control --start-exec-queue
  [ "${MADE_ALLOW:-}" = 1 ] && rm -f /etc/magvault/allow-loop-devices
  true
}
trap cleanup EXIT
pkill -f -- "--config $W/server serve" 2>/dev/null || true   # a serve left by an aborted run
rm -rf "$W"; mkdir -p "$W"

cargo build --release --offline --quiet --manifest-path "$REPO/Cargo.toml" 2>/dev/null || cargo build --release --quiet --manifest-path "$REPO/Cargo.toml"
MV="$REPO/target/release/magvault"
HELPER="$REPO/target/release/magvault-helper"
if ! command -v rsync >/dev/null || [ "${MAGVAULT_E2E_FAKE_RSYNC:-}" = 1 ]; then
  echo "NOTICE: real rsync not used; tests/fake-bin/rsync (test double) is on PATH"
  export PATH="$REPO/tests/fake-bin:$PATH"
fi

pass() { printf '  ok  %s\n' "$*"; }
fail() { printf '  FAIL %s\n' "$*"; exit 1; }
expect_fail() { local what="$1" needle="$2"; shift 2
  if out=$("$@" 2>&1); then echo "$out"; fail "$what: command succeeded"; fi
  grep -qF -- "$needle" <<<"$out" || { echo "$out"; fail "$what: expected: $needle"; }
  pass "$what"; }
mkclip() { if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -y -f lavfi -i testsrc=size=320x180:rate=25 -f lavfi -i sine=frequency=440:sample_rate=48000 -ac 2 -t 1 \
      -c:v libx264 -c:a aac -metadata creation_time=2026-11-20T10:00:00Z -f mov "$1"
  else head -c 300000 /dev/urandom > "$1"; fi; }
sql() { python3 -I -c "import sqlite3,sys; print('\n'.join('|'.join(map(str,r)) for r in sqlite3.connect(sys.argv[1]).execute(sys.argv[2])))" "$SRV/db/magvault.sqlite" "$1"; }

# ---------------------------------------------------------------------------------------
echo "== setup: server, client (local test transport), serve"
SCFG="$W/server"; SRV="$W/srv"
"$MV" --config "$SCFG" init --root "$SRV" >/dev/null
CCFG="$W/client"; CLI="$W/cli"
"$MV" --config "$CCFG" init --mode client --root "$CLI" >/dev/null
grep -qx "mode: client" "$CCFG/path.conf" || fail "client path.conf"
cat >> "$CCFG/path.conf" <<EOF
# test only: run the gate locally instead of over SSH
server_transport: local
local_spool: $SRV/mags/.incoming/.clients
local_results: $SRV/mags/.incoming/.results
local_label: dit-a
usb_helper: $HELPER
EOF
ms() { "$MV" --config "$SCFG" "$@"; }
mc() { "$MV" --config "$CCFG" "$@"; }
# Wait up to $1 seconds for a condition that serve's next pass makes true, in place of a
# fixed sleep (maintainability audit 2026-12-19, D10). On a time-out the check after it
# fails with its own message.
wait_for() { local n=$(( $1 * 10 )); shift; for _ in $(seq "$n"); do "$@" && return 0; sleep 0.1; done; return 1; }
server_log_has() { grep -q "$1" "$SRV"/logs/*.log; }
client_lists() { mc projects | grep -q "$1"; }
not() { ! "$@"; }
# serve writes its heartbeat into two folders: the clients' (.results, read by the gate) and
# the producer's (.producer-results, read by the Project manager). Wait for both: a
# `projects create` right after the first one raced the second (hardware test 2026-12-02).
wait_serve() {
  local f
  for f in "$SRV/mags/.incoming/.results/serve.alive" "$SRV/mags/.incoming/.producer-results/serve.alive"; do
    for _ in $(seq 100); do grep -q "^alive" "$f" 2>/dev/null && break; sleep 0.1; done
    grep -q "^alive" "$f" 2>/dev/null || fail "serve heartbeat missing in $f"
  done
}
"$MV" --config "$SCFG" serve > "$W/serve.log" 2>&1 &   # not via ms(): $! must be magvault itself
SERVE_PID=$!
wait_serve
# The encoder queue stays paused until the Encoder section: the checks before it count
# queued 320p jobs, which the worker would otherwise start right away.
grep -qx "encoder queue paused (a running job finishes; no new job starts)" <<<"$(ms encoder pause)" || fail "pause the encoder queue"
# Real projects only through the Project manager (a request that serve applies).
for p in Field YesTest Fx6Test; do ms projects create "$p" --require-fps 25 >/dev/null || fail "create real project $p"; done
pass "server + client config, serve running (pid $SERVE_PID); real projects created through serve"
expect_fail "server command refused in client config" "is a server command" mc reconcile --all
expect_fail "client command refused in server config" "is a client command" ms sync

echo "== help"
top=$("$MV" --help)
for c in init ingest reconcile serve gate cards sync usb projects project-log staging ui; do grep -qE "^  $c +" <<<"$top" || fail "--help misses $c"; done
grep -qE -- "--(project|camera|via|device|spool|verify-hashes|once|scan-root)" <<<"$top" && { echo "$top"; fail "--help dumps command flags"; }
# One line per command, so it grows with the modules (PLAN.md "Help"): short is under 45.
[ "$(wc -l <<<"$top")" -lt 45 ] || fail "--help is long ($(wc -l <<<"$top") lines)"
pass "magvault --help: commands only, grouped, no flag lists"
ih=$("$MV" ingest --help)
grep -q "^magvault ingest — " <<<"$ih" && grep -q -- "--camera" <<<"$ih" && grep -q -- "--via" <<<"$ih" && grep -q "^EXAMPLE" <<<"$ih" || { echo "$ih"; fail "ingest --help"; }
grep -qE -- "--(device|spool|verify-hashes|once|label)" <<<"$ih" && { echo "$ih"; fail "ingest --help shows other commands' flags"; }
[ "$("$MV" help ingest)" = "$ih" ] || fail "help ingest differs from ingest --help"
grep -q "^magvault usb — " <<<"$("$MV" usb clean --help)" || fail "usb clean --help"
expect_fail "help for an unknown command refused" "unknown command \"bogus\"" "$MV" help bogus
pass "ingest --help: ingest flags only; help <command> is the same; every command has help"

echo "== card discovery (fixtures)"
MNT="$W/mounts"
mkdir -p "$MNT/A7SIII_128/DCIM/100MSDCF" "$MNT/A7SIII_128/PRIVATE/M4ROOT/CLIP" "$MNT/C300/CONTENTS/CLIPS001" "$MNT/GENERIC_64/DCIM/100ABCDE" "$MNT/Documents"
mkclip "$MNT/A7SIII_128/PRIVATE/M4ROOT/CLIP/A001_C001.mov"
echo '<xml/>' > "$MNT/A7SIII_128/PRIVATE/M4ROOT/CLIP/A001_C001.XML"
head -c 200000 /dev/urandom > "$MNT/A7SIII_128/DCIM/100MSDCF/DSC00001.JPG"
head -c 1000 /dev/urandom > "$MNT/C300/CONTENTS/CLIPS001/A001C001_X.MXF"
head -c 1000 /dev/urandom > "$MNT/GENERIC_64/DCIM/100ABCDE/IMG_0001.MOV"
echo notes > "$MNT/Documents/notes.txt"
out=$(mc cards --scan-root "$MNT")
grep -q "A7SIII_128  ·  Sony XAVC (PRIVATE/M4ROOT)  ·  Sony A7S III \[sony-a7siii\]" <<<"$out" || { echo "$out"; fail "Sony card"; }
grep -q "C300  ·  Canon XF (CONTENTS/CLIPS001)" <<<"$out" || fail "Canon card"
grep -q "GENERIC_64  ·  Generic DCIM" <<<"$out" || fail "generic DCIM card"
grep -q Documents <<<"$out" && fail "a non-card folder was listed"
[ "$(grep -c "^ *[0-9]  " <<<"$out")" = 3 ] && [ "$(grep -c "    dump: not dumped \[red\]" <<<"$out")" = 3 ] || { echo "$out"; fail "expected 3 cards, each not dumped (red)"; }
pass "Sony, Canon XF and generic DCIM detected with camera guess; non-card folder ignored"
expect_fail "several cards and --yes: operator must pick" "pass the path" mc ingest --scan-root "$MNT" --project Field --yes </dev/null

echo "== ingest --yes: camera guess, card pick without a terminal"
Y1="$W/yes1"; mkdir -p "$Y1/VG20/MP_ROOT/100PNV01" "$Y1/VG20/PRIVATE/AVCHD/BDMV/STREAM" "$Y1/VG20/AVF_INFO"
# NEX-VG20 reference layout: MPEG-2 with the model in MVI_DATA; a leftover FDR-AX53 profile in AVF_INFO is ignored.
printf '\x00\x00\x01\xbaMVI_DATA SONY\x00\x00NEX-VG20E\x00HDR-000010G\x00' > "$Y1/VG20/MP_ROOT/100PNV01/M2U00001.MPG"
printf '<MediaProfile><System systemKind="FDR-AX53"/></MediaProfile>' > "$Y1/VG20/AVF_INFO/AVIN0001.INT"
out=$(ms ingest --scan-root "$Y1" --project YesTest --shoot-date 2026-11-20 --yes </dev/null 2>&1) || { echo "$out"; fail "--yes, no path, no TTY, one card"; }
grep -q -- "--yes: one card detected, using $Y1/VG20" <<<"$out" || { echo "$out"; fail "card not picked"; }
grep -q "camera      Sony NEX-VG20 \[sony-vg20\]  (guessed)" <<<"$out" || { echo "$out"; fail "camera not guessed from the live-media model"; }
grep -q "model hint  NEX-VG20E (MPEG MVI_DATA)" <<<"$out" || { echo "$out"; fail "model hint not shown"; }
YF=$(awk '/^ingested /{print $2}' <<<"$out")
[ -d "$SRV/mags/$YF" ] || fail "--yes ingest did not commit"
grep -qx "camera_model_hint: NEX-VG20E (MPEG MVI_DATA)" "$SRV/mags/$YF/magcard.txt" || fail "model hint not on the mag card"
pass "--yes, no path, no TTY, one card: picked; camera guessed from live-media metadata (no --camera), hint on the card"
[ "$(sql "select count(*) from encoder_job_clips jc join encoder_jobs j on j.id=jc.job_id join mags m on m.id=j.mag_id where m.folder='$YF' and jc.status='queued'")" = 1 ] || fail "job clip links"
[ "$(sql "select count(*) from clips c join mags m on m.id=c.mag_id where m.folder='$YF' and c.id not in (select clip_id from encoder_job_clips)")" = 0 ] || fail "clip without a job link"
pass "queued 320p job is linked to the mag's clips (encoder_job_clips)"
mkdir -p "$Y1/NOCAM/DCIM/100XYZ"; head -c 1000 /dev/urandom > "$Y1/NOCAM/DCIM/100XYZ/CLIP0001.MOV"
expect_fail "--yes, no path, no TTY, two cards: refused" "2 cards detected and --yes picks a card only when exactly one is found; pass the path" \
  ms ingest --scan-root "$Y1" --project YesTest --shoot-date 2026-11-20 --yes </dev/null
expect_fail "--yes, no camera guess and no --camera: refused, says what is missing" "camera missing: no camera profile matches this card (layout: Generic DCIM); pass --camera" \
  ms ingest "$Y1/NOCAM" --project YesTest --shoot-date 2026-11-20 --yes </dev/null
Y2="$W/yes2"; mkdir -p "$Y2"; cp -a "$Y1/VG20" "$Y2/"
expect_fail "no path, no TTY, one card, no --yes: refused" "no terminal to confirm the card; re-run with --yes" \
  ms ingest --scan-root "$Y2" --project YesTest --shoot-date 2026-11-20 </dev/null
mkdir -p "$W/mounts-empty"
expect_fail "no card at all: refused" "no camera card detected in $W/mounts-empty" ms ingest --scan-root "$W/mounts-empty" --project YesTest --yes </dev/null

ING=(--project Field --camera sony-a7siii --shoot-date 2026-11-20 --yes)
ONE="$W/mounts1"; mkdir -p "$ONE"; cp -a "$MNT/A7SIII_128" "$ONE/"
CARD="$ONE/A7SIII_128"

echo "== FX6 / XDCAM card: M01.XML sidecars paired, SALVAGE.TMP copied, FX6 profile from the model hint"
FX6="$W/fx6/FX6"; mkdir -p "$FX6/XDROOT/Clip" "$FX6/XDROOT/General/Sony" "$FX6/SONY"
for n in 3985 3986; do
  mkclip "$FX6/XDROOT/Clip/PDTV-FX6_$n.MXF"
  printf '<NonRealTimeMeta><Device manufacturer="Sony" modelName="ILME-FX6V" serialNo="2509191"/></NonRealTimeMeta>' > "$FX6/XDROOT/Clip/PDTV-FX6_${n}M01.XML"
done
printf '<MediaProfile><System systemKind="ILME-FX6V ver.5.020"/></MediaProfile>' > "$FX6/XDROOT/MEDIAPRO.XML"
head -c 300000 /dev/zero > "$FX6/XDROOT/General/Sony/SALVAGE.TMP"
out=$(ms ingest "$FX6" --project Fx6Test --shoot-date 2026-11-27 --yes </dev/null 2>&1) || { echo "$out"; fail "FX6 ingest"; }
grep -q "camera      Sony ILME-FX6 .*\[sony-ilme-fx6\]  (guessed)" <<<"$out" || { echo "$out"; fail "FX6 profile not picked from the model hint"; }
grep -q "model hint  ILME-FX6V (clip sidecar XML)" <<<"$out" || { echo "$out"; fail "FX6 hint not shown"; }
grep -q "files       6 (2 clips, 2 sidecars, 2 other)" <<<"$out" || { echo "$out"; fail "FX6 M01.XML sidecars not paired, or SALVAGE.TMP not counted"; }
XF=$(awk '/^ingested /{print $2}' <<<"$out")
cmp -s "$FX6/XDROOT/General/Sony/SALVAGE.TMP" "$SRV/mags/$XF/XDROOT/General/Sony/SALVAGE.TMP" || fail "SALVAGE.TMP not copied"
grep -qx "camera_model_hint: ILME-FX6V (clip sidecar XML)" "$SRV/mags/$XF/magcard.txt" || fail "FX6 hint not on the card"
[ "$(sql "select count(*) from files f join mags m on m.id=f.mag_id where m.folder='$XF' and f.role='sidecar' and f.clip_id is not null")" = 2 ] || fail "sidecars not recorded as sidecars of their clips"
[ "$(sql "select camera_profile_id from mags where folder='$XF'")" = sony-ilme-fx6 ] || fail "FX6 profile not stored"
grep -q "^ok  *$XF" <<<"$(ms reconcile "$XF")" || fail "reconcile FX6 mag (hint kept)"
grep -qx "camera_model_hint: ILME-FX6V (clip sidecar XML)" "$SRV/mags/$XF/magcard.txt" || fail "reconcile dropped the hint"
pass "FX6: 2 clips + 2 paired M01.XML sidecars, SALVAGE.TMP copied, sony-ilme-fx6 from hint ILME-FX6V (on the card)"

echo "== client ingest: card → local staging → server; staging kept (one backup)"
mc ingest --scan-root "$ONE" "${ING[@]}" > "$W/i1.out" 2> "$W/i1.err" </dev/null || { cat "$W/i1.err"; fail "ingest via staging"; }
F1=$(awk '/^ingested /{print $2}' "$W/i1.out")
grep -q "server  committed" "$W/i1.out" || { cat "$W/i1.out" "$W/i1.err"; fail "not committed"; }
[ -d "$SRV/mags/$F1" ] || fail "mag not in server mags/"
[ -d "$CLI/staging/$F1" ] || fail "staging cleaned with only the server as backup"
grep -q "  staging kept" "$W/i1.out" || { cat "$W/i1.out"; fail "staging state not reported"; }
grep -q "local staging copy kept: on the server; kept in staging until a second backup exists" "$W/i1.err" || { cat "$W/i1.err"; fail "kept reason"; }
grep -qx "$F1" "$CLI/staging/.magvault/synced" || fail "staged mag not marked on the server"
grep -q "^[0-9a-f]\{64\} | $F1 | server | - | folder:$(realpath "$ONE")/A7SIII_128$" "$CCFG/dumps.txt" || { cat "$CCFG/dumps.txt"; fail "dump ledger (with the volume identity)"; }
[ "$(sql "select status, ingested_by like '%@%' from mags where folder='$F1'")" = "online|1" ] || fail "server DB row"
[ "$(sql "select count(*) from encoder_jobs e join mags m on m.id=e.mag_id where m.folder='$F1' and e.status='queued'")" = 1 ] || fail "320p job"
[ "$(sql "select count(*) from encoder_job_clips jc join encoder_jobs e on e.id=jc.job_id join mags m on m.id=e.mag_id where m.folder='$F1'")" = "$(sql "select count(*) from clips c join mags m on m.id=c.mag_id where m.folder='$F1'")" ] || fail "client mag: job clip links"
grep -q "^ok  *$F1" <<<"$(ms reconcile "$F1")" || fail "server reconcile of client mag"
grep -q "INFO   ingest    Mag $F1 committed from client dit-a" "$SRV"/logs/*.log || fail "server log"
grep -q "Mag $F1 committed on the server" "$CLI"/logs/*.log || fail "client log"
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a" | grep -v "^\.client-log")" ] || fail "spool not empty after commit"
pass "card picked by discovery (no TTY), staged, verified, committed by serve (job linked to clips), staging kept until a second backup, logged on both sides"

expect_fail "an unknown option at the end is named as unknown" "unknown option --bogus for \`ingest\`" mc ingest "$CARD" "${ING[@]}" --bogus
echo "== already dumped: --yes refuses, --force re-ingests and logs it; a copy of the card is yellow, never green"
grep -q "dump: 2 copies · on server \[green\]" <<<"$(mc cards --scan-root "$ONE")" || { mc cards --scan-root "$ONE"; fail "dumped card not green"; }
expect_fail "--yes refuses a card this client already dumped" "already dumped: this card was ingested here as mag $F1 (2 copies · on server). Nothing copied. Ingesting again makes a second mag of the same files; pass --force" \
  mc ingest "$CARD" "${ING[@]}"
expect_fail "already dumped: no TTY, no --yes: asked, not copied" "confirmation needed" mc ingest "$CARD" --project Field --camera sony-a7siii --shoot-date 2026-11-20 </dev/null
[ "$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_')" = 1 ] || fail "a refused re-ingest copied something"
mkdir -p "$W/copy" && cp -a "$CARD" "$W/copy/A7SIII_COPY"
cards=$(mc cards --scan-root "$W/copy")
grep -q "dump: files match an ingested mag \[yellow\] (mag $F1, from another volume)" <<<"$cards" || { echo "$cards"; fail "a copy of the card must be yellow with the note"; }
expect_fail "--yes refuses a card whose files match a mag from another volume" "the files on this card match mag $F1, ingested from another volume" \
  mc ingest "$W/copy/A7SIII_COPY" "${ING[@]}"
# --force without --yes on a non-TTY: refused at the final question, so nothing was forced
# and no "forced" warning may be logged (hardware test 2026-12-02).
expect_fail "--force refused for want of confirmation" "confirmation needed" \
  mc ingest "$CARD" --project Field --camera sony-a7siii --shoot-date 2026-11-20 --force </dev/null
! grep -q "forced (--force" "$CLI"/logs/*.log "$SRV"/logs/*.log 2>/dev/null || fail "a refused ingest logged a forced re-ingest"
pass "an ingest refused before copying logs no forced re-ingest"
ING+=(--force)
mc ingest "$CARD" "${ING[@]}" --no-sync > "$W/i1b.out" 2>"$W/i1b.err" || { cat "$W/i1b.err"; fail "--force re-ingest"; }
F1B=$(awk '/^ingested /{print $2}' "$W/i1b.out")
grep -q "WARNING: already dumped: this card was ingested here as mag $F1" "$W/i1b.err" || { cat "$W/i1b.err"; fail "forced re-ingest without the warning"; }
grep -q "WARN   ingest    re-ingest of an already dumped card (earlier mag $F1): forced" "$CLI"/logs/*.log || fail "forced re-ingest not logged"
grep -qx "reingest_of: $F1" "$CLI/staging/$F1B/magcard.txt" || fail "reingest_of not on the new mag card"
mc sync >/dev/null 2>&1 || fail "sync forced re-ingest"
pass "already dumped: green card refused with --yes (and asked without), copy of the card yellow with the note and refused, --force re-ingests with a warning, a log line and reingest_of"

echo "== the keyboard bot itself: seek waits for a settled screen and moves one confirmed row at a time"
# A stand-in list (not Magvault) that starts mid-list, redraws the old selection once more
# after each key and the new one only later, with prefix device names: the elever Prepare
# flake (2026-12-02) in a few seconds, on any machine. The old seek picked /dev/loop7 here.
cat > "$W/seek.script" <<'TUI'
wait Prepare: pick a drive
seek /dev/loop6
send \r
waitwith PICKED | /dev/loop6
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/seek.script" -- python3 "$REPO/tests/tui_pty_fake_list.py" > "$W/seek.out" 2>&1 || { cat "$W/seek.out"; fail "bot seek on a slow, mid-list screen"; }
pass "bot seek: from mid-list, slow redraws, prefix names: picks exactly /dev/loop6"

echo "== TUI (a bot at the keyboard in a pseudo-terminal): dashboard → Ingest → pull → back"
cat > "$W/tui1.script" <<'TUI'
wait 1 Modules
wait ● server ready
send i
wait 1 Detected
wait A7SIII_128
# Enter picks the one card; the probe fills Files and Details.
send \r
wait probe done
wait Shoot date   20/11/2026
wait Frame rate   25 fps
send nTuiTest
wait New temp project (T)
down
right
wait Frame rate  ◀ 24 fps ▶
send \r
wait Project    TuiTest (T)
wait Temp · local · e edit · Del delete
send p
# The card was dumped here before: the TUI asks; Enter pulls again as a new mag.
wait Already dumped: this card was ingested here
send \r
# The copy runs inside the TUI: progress bar with bytes and percent, no raw terminal.
wait Pull A7SIII_128
wait copying
wait %)
wait Pull A7SIII_128: ingested mag
send \e
wait 1 Modules
send q
exit 0
TUI
FAKE_RSYNC_FILE_DELAY=0.6 python3 "$REPO/tests/tui_pty.py" "$W/tui1.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/tui1.out" 2>&1 || { cat "$W/tui1.out"; fail "TUI pull"; }
TF=$(sql "select m.folder from mags m join projects p on p.id=m.project_id where p.name='TuiTest'")
[ -n "$TF" ] && [ -d "$SRV/mags/$TF" ] && [ -d "$CLI/staging/$TF" ] || fail "TUI pull did not commit through the client ingest path"
grep -q "Mag $TF committed on the server" "$CLI"/logs/*.log || fail "TUI pull not in the client log"
grep -q "re-ingest of an already dumped card (earlier mag .*): forced (--force, or confirmed in the TUI)" "$CLI"/logs/*.log || fail "TUI re-pull not logged"
[ "$(sql "select kind, requirements from projects where name='TuiTest'")" = "temp|fps=24" ] || fail "TUI temp project on the server"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$TF'")" = 0 ] || fail "TUI temp mag encoded"
pass "TUI: card picked with Enter, card summary (no file list), n new temp project (name + FPS), already dumped asked, p pulls inside the TUI with a progress bar (committed as temp, not encoded, staging kept), Esc, q"
cat > "$W/tui2.script" <<'TUI'
wait 1 Modules
send i
wait 1 Detected
f1
wait Help · Ingest
send x
right
right
right
right
wait ║▶ [x] Local staging
send o
wait Mount the smaller drive first and prepare it as master.
send \e
wait 5 Targets
send p
wait Pull needs:
send x
send \e
wait 1 Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/tui2.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/tui2.out" 2>&1 || { cat "$W/tui2.out"; fail "TUI prepare popup"; }
pass "TUI: F1 help, → moves to Targets, Prepare popup opens with the smaller-first warning, Esc closes it; Pull refuses without a card"
expect_fail "ui refuses without a terminal" "the TUI needs a terminal" mc ui </dev/null
[ "$("$MV" --config "$CCFG" </dev/null >/dev/null 2>&1; echo $?)" = 2 ] || fail "no command without a terminal should print help (exit 2)"

echo "== offline ingest stays pending; sync later"
mc ingest "$CARD" "${ING[@]}" --no-sync > "$W/i2.out" 2> "$W/i2.err"
F2=$(awk '/^ingested /{print $2}' "$W/i2.out")
[ -d "$CLI/staging/$F2" ] || fail "offline mag not in staging"
grep -q "WARNING: no field-set backup and the server has not confirmed $F2" "$W/i2.err" || { cat "$W/i2.err"; fail "no-backup warning"; }
grep -q "WARN   ingest    no field-set backup" "$CLI"/logs/*.log || fail "no-backup warning not logged"
[ -z "$(sql "select id from mags where folder='$F2'")" ] || fail "offline mag reached the server"
pass "pending in local staging, warning shown and logged"
mc sync > "$W/s1.out" 2>&1 || { cat "$W/s1.out"; fail "sync"; }
grep -q "synced    $F2  (local staging)" "$W/s1.out" || { cat "$W/s1.out"; fail "sync output"; }
grep -q "kept      $F2  (local staging: on the server; kept in staging until a second backup exists (field set))" "$W/s1.out" || { cat "$W/s1.out"; fail "kept output"; }
[ -d "$SRV/mags/$F2" ] && [ -d "$CLI/staging/$F2" ] || fail "sync result"
pass "sync: verified, committed, staging kept (server is one backup)"

echo "== committer down: gate up, serve down → 'server up, committer down', bounded waits, client issues on the server log"
kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
grep -q "^stopped " "$SRV/mags/.incoming/.results/serve.alive" || fail "serve did not record its stop in the heartbeat"
sed -i 's/^committer_wait:.*/committer_wait: 3/' "$CCFG/magvault.conf"
grep -qx "serve down: stopped at .*" <<<"$(SSH_ORIGINAL_COMMAND=ping "$MV" gate --spool "$SRV/mags/.incoming/.clients" --results "$SRV/mags/.incoming/.results" --client dit-a | sed -n 2p)" || fail "gate ping does not report the committer"
out=$(mc ingest "$CARD" "${ING[@]}" 2>&1) || { echo "$out"; fail "ingest with the committer down"; }
grep -q "WARNING: server up, committer down (stopped at" <<<"$out" || { echo "$out"; fail "no committer-down warning"; }
grep -q "server up, committer down for 3 s" <<<"$out" || { echo "$out"; fail "no timeout message"; }
grep -q "  server  pending" <<<"$out" || { echo "$out"; fail "ingest should leave the mag pending"; }
FD=$(awk '/^ingested /{print $2}' <<<"$out"); [ -d "$CLI/staging/$FD" ] || fail "pending mag not in staging"
pass "ingest: warning 'server up, committer down', waited 3 s (committer_wait), mag stays pending"
start=$(date +%s)
expect_fail "sync times out with a clear message (does not spin)" "server up, committer down for 3 s" mc sync
[ $(( $(date +%s) - start )) -lt 30 ] || fail "sync waited too long"
cat > "$W/tui6.script" <<'TUI'
wait ◐ server up, committer down
wait Its committer is down
send i
wait Server          server up, committer down — the mag waits locally
send \e
wait 1 Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/tui6.script" -- "$MV" --config "$CCFG" ui --scan-root "$W/mounts-none" > "$W/tui6.out" 2>&1 || { cat "$W/tui6.out"; fail "TUI committer down"; }
pass "TUI dashboard and Ingest show 'server up, committer down' (never 'reachable')"
"$MV" --config "$SCFG" --debug serve > "$W/serve2.log" 2>&1 &   # restarted with DEBUG lines for this run
SERVE_PID=$!
wait_serve
mc --debug sync > "$W/s9.out" 2>&1 || { cat "$W/s9.out"; fail "sync after serve restart"; }
grep -q "synced    $FD" "$W/s9.out" || fail "pending mag not synced after restart"
# The last lines to arrive: this sync's DEBUG lines, sent after the earlier issues.
wait_for 10 grep -qE "DEBUG  client    dit-a  \[[0-9T:Z-]+\] rsync: start copying" "$SRV"/logs/*.log || true
grep -qE "WARN   client    dit-a  \[[0-9T:Z-]+\] server up, committer down" "$SRV"/logs/*.log || fail "client issue (committer down) not on the server log"
grep -qE "ERROR  client    dit-a  \[[0-9T:Z-]+\] timeout: server up, committer down for 3 s" "$SRV"/logs/*.log || fail "client timeout not on the server log"
grep -qE "ERROR  client    dit-a  \[[0-9T:Z-]+\] sync: Mag $FD failed, stays pending" "$SRV"/logs/*.log || fail "client sync error not on the server log"
pass "client issues (committer down, timeout, sync error) on the server log with the client label"
grep -q "DEBUG  client    dit-a  gate commit $FD" "$SRV"/logs/*.log || fail "gate verb not in the server DEBUG log"
grep -q "DEBUG  serve     accepted commit request $FD from client dit-a" "$SRV"/logs/*.log || fail "serve accept not in DEBUG"
grep -q "DEBUG  ingest    rename .*$FD" "$SRV"/logs/*.log || fail "incoming rename not in DEBUG"
grep -q "DEBUG  verify    start" "$SRV"/logs/*.log || fail "server hash verify not in DEBUG"
for w in "DEBUG  rsync     start copying" "DEBUG  rsync     end copying" "DEBUG  verify    start verifying local copy" "DEBUG  gate      call commit"; do
  grep -q "$w" "$CLI"/logs/*.log || fail "client DEBUG line missing: $w"
done
grep -qE "DEBUG  client    dit-a  \[[0-9T:Z-]+\] rsync: start copying" "$SRV"/logs/*.log || fail "client DEBUG lines not forwarded to the server log"
[ ! -s "$CCFG/issues.pending" ] || fail "client issue queue not flushed"
sed -i 's/^committer_wait:.*/committer_wait: 120/' "$CCFG/magvault.conf"
pass "--debug: gate verbs, serve accept, rsync start/end, hash verify, rename; client DEBUG forwarded to the server"
before=$(grep -c "DEBUG" "$CLI"/logs/*.log | awk -F: '{s+=$NF} END {print s}')
mc projects > /dev/null
after=$(grep -c "DEBUG" "$CLI"/logs/*.log | awk -F: '{s+=$NF} END {print s}')
[ "$before" = "$after" ] || fail "DEBUG lines written without debug on"
pass "no DEBUG lines without debug: yes / --debug"

echo "== a corrupted local copy is not sent"
mc ingest "$CARD" "${ING[@]}" --no-sync > "$W/i3.out" 2>/dev/null
F3=$(awk '/^ingested /{print $2}' "$W/i3.out")
python3 -I -c "import sys; p=sys.argv[1]; b=bytearray(open(p,'rb').read()); b[0]^=1; open(p,'wb').write(b)" "$CLI/staging/$F3/INFO.TXT" 2>/dev/null \
  || python3 -I -c "import sys; p=sys.argv[1]; b=bytearray(open(p,'rb').read()); b[0]^=1; open(p,'wb').write(b)" "$CLI/staging/$F3/DCIM/100MSDCF/DSC00001.JPG"
set +e; mc sync > "$W/s2.out" 2>&1; rc=$?; set -e
[ $rc = 1 ] && grep -q "FAILED    $F3" "$W/s2.out" || { cat "$W/s2.out"; fail "corrupt copy synced"; }
[ -d "$CLI/staging/$F3" ] && [ -z "$(sql "select id from mags where folder='$F3'")" ] || fail "corrupt mag state"
pass "local re-verify against stored SHA-256 fails; mag stays pending, nothing sent"
rm -rf "${CLI:?}/staging/$F3"

echo "== server refuses an upload that does not match its manifest"
mc ingest "$CARD" "${ING[@]}" --no-sync > "$W/i4.out" 2>/dev/null
F4=$(awk '/^ingested /{print $2}' "$W/i4.out")
SP="$SRV/mags/.incoming/.clients/dit-a"
mkdir -p "$SP"; cp -a "$CLI/staging/$F4" "$SP/"
python3 -I -c "import sys; p=sys.argv[1]; b=bytearray(open(p,'rb').read()); b[-1]^=1; open(p,'wb').write(b)" "$SP/$F4/DCIM/100MSDCF/DSC00001.JPG"
gate() { SSH_ORIGINAL_COMMAND="$1" "$MV" gate --spool "$SRV/mags/.incoming/.clients" --results "$SRV/mags/.incoming/.results" --client dit-a; }
[ "$(gate "commit $F4")" = queued ] || fail "commit not queued"
for _ in $(seq 1 50); do st=$(gate "status $F4"); [[ "$st" == error* ]] && break; sleep 0.2; done
[[ "$st" == "error: integrity error"* ]] || fail "server status: $st"
[ ! -e "$SP/$F4" ] && [ -z "$(sql "select id from mags where folder='$F4'")" ] || fail "tampered upload committed or kept"
pass "tampered upload → error result, spool cleaned, nothing committed"
mc sync >/dev/null 2>&1 || fail "honest re-sync after refused upload"
[ -d "$SRV/mags/$F4" ] || fail "re-sync"
pass "the same mag syncs cleanly afterwards"

echo "== gate refuses everything else"
expect_fail "rsync download refused without the server config" "add --config" gate "rsync --server --sender -t . x"
expect_fail "shell command refused" "refused by the Magvault gate" gate "cat /etc/passwd"
expect_fail "path in status refused" "not a mag folder" gate "status ../../etc"
expect_fail "commit of a missing folder refused" "has not been uploaded" gate "commit 20261120_00000000-0000-4000-8000-000000000000"
expect_fail "bad client label refused" "invalid client label" env SSH_ORIGINAL_COMMAND=ping "$MV" gate --spool "$W" --results "$W" --client "../x"
grep -q "magvault-gate ok dit-a" <<<"$(gate ping)" || fail "ping"
pass "ping answers"

echo "== field set as staging (folders standing in for drives)"
USB="$W/usb"; mkdir -p "$USB/FIELD-B_M" "$USB/FIELD-B_S"
python3 -I - "$USB" <<'EOF'
import sys, uuid
root = sys.argv[1]; sid = str(uuid.uuid4())
for role, d in (("master", "FIELD-B_M"), ("slave", "FIELD-B_S")):
    open(f"{root}/{d}/magvault-backup.txt", "w").write(
        f"format: magvault-backup/1\nrole: {role}\nset_id: {sid}\nset_size: 1073741824\nlabel: FIELD-B\n"
        "created: 2026-11-26T20:00:00Z\nhost: test\n\n# mags\n# mag_folder | state | updated\n")
EOF
grep -q "USB set FIELD-B  ·  master + slave  ·  1.1 GB  ·  valid  ·  0 mag(s)" <<<"$(mc usb status --scan-root "$USB")" || fail "set status"
mc ingest "$CARD" "${ING[@]}" --via set --set FIELD-B --scan-root "$USB" --no-sync > "$W/i5.out" 2> "$W/i5.err" || { cat "$W/i5.err"; fail "ingest via set"; }
F5=$(awk '/^ingested /{print $2}' "$W/i5.out")
diff -r "$USB/FIELD-B_M/$F5" "$USB/FIELD-B_S/$F5" >/dev/null || fail "master and slave copies differ"
for d in FIELD-B_M FIELD-B_S; do grep -q "^$F5 | pending | " "$USB/$d/magvault-backup.txt" || fail "$d not pending"; done
grep -q "WARNING: no field-set backup" "$W/i5.err" && fail "no-backup warning shown although the set holds a copy"
[ ! -e "$USB/FIELD-B_M/.incoming" ] || { ls -A "$USB/FIELD-B_M/.incoming"; fail "leftovers (or an empty incoming/) on the master"; }
pass "same mag on master and slave, pending on both, no false warning"
grep -q "1 pending · selectable · Prepare blocked" <<<"$(mc usb status --scan-root "$USB")" || fail "pending status"
expect_fail "clean refused while pending" "pending server sync; Clean is only offered" mc usb clean --set FIELD-B --yes --scan-root "$USB"
mc sync --scan-root "$USB" > "$W/s3.out" 2>&1 || { cat "$W/s3.out"; fail "sync of set"; }
grep -q "synced    $F5  (field set FIELD-B)" "$W/s3.out" || fail "set sync output"
for d in FIELD-B_M FIELD-B_S; do grep -q "^$F5 | synced | " "$USB/$d/magvault-backup.txt" || fail "$d not synced"; [ -d "$USB/$d/$F5" ] || fail "synced mag removed from $d"; done
[ -d "$SRV/mags/$F5" ] || fail "set mag not on server"
pass "sync from the master: committed, marked synced on both drives, mags kept until Clean"
grep -q "all synced · \[usb clean\] available" <<<"$(mc usb status --scan-root "$USB")" || fail "clean not offered"
if [ "$(id -u)" = 0 ]; then
  expect_fail "helper refuses to clean folders that are not mounted drives" "not a mounted drive" mc usb clean --set FIELD-B --yes --scan-root "$USB"
else
  echo "  --  helper refusal check skipped (not root: the helper would need sudo; run the script as root to include it)"
fi
for d in FIELD-B_M FIELD-B_S; do [ -d "$USB/$d/$F5" ] || fail "helper deleted something after refusing"; done

echo "== Prepare candidates (fake lsblk): signatures refused with the fix, camera cards never offered"
cat > "$W/lsblk.txt" <<'LSBLK'
NAME="sdy" PATH="/dev/zero" SIZE="320072933376" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST320LM010"
NAME="sdy1" PATH="/dev/zero1" SIZE="320000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="zfs_member" LABEL="wildraid" MOUNTPOINT="" PKNAME="sdy" MODEL=""
NAME="mmcblk9" PATH="/dev/full" SIZE="127865454592" TYPE="disk" RM="0" HOTPLUG="1" TRAN="" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL=""
NAME="mmcblk9p1" PATH="/dev/full1" SIZE="127861260288" TYPE="part" RM="0" HOTPLUG="1" TRAN="" FSTYPE="exfat" LABEL="" MOUNTPOINT="/run/media/op/disk" PKNAME="mmcblk9" MODEL=""
NAME="sdx" PATH="/dev/urandom" SIZE="63864569856" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" FSTYPE="exfat" LABEL="EOS" MOUNTPOINT="/media/op/EOS" PKNAME="" MODEL="SD/MMC Reader"
NAME="sdw" PATH="/dev/random" SIZE="500107862016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST500LM021"
NAME="sdv" PATH="/dev/null" SIZE="320072933376" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="TESTSET1_M" MOUNTPOINT="" PKNAME="" MODEL="ST320LM010"
LSBLK
fl() { PATH="$REPO/tests/fake-lsblk:$PATH" FAKE_LSBLK_FILE="$W/lsblk.txt" "$@"; }
st=$(fl mc usb status)
grep -q "^USB drive /dev/zero has an existing ZFS signature; wipe it first (wipefs), then Prepare$" <<<"$st" || { echo "$st"; fail "status: ZFS disk reason"; }
grep -q "^USB drive /dev/random .*not valid  ·  \[usb prepare\]" <<<"$st" || { echo "$st"; fail "status: clean USB disk (RM=0, TRAN=usb) not offered"; }
[ "$(grep "^USB drive /dev/random " <<<"$st" | grep -o "not valid" | wc -l)" = 1 ] || { echo "$st"; fail "status: 'not valid' said more than once"; }
grep -qE "/dev/full|mmcblk|/dev/urandom|EOS" <<<"$st" && { echo "$st"; fail "status offers a camera card / card reader"; }
grep -q "^USB drive /dev/null is the master of field set TESTSET1: set not mounted. Mount it (both drives for sync and Clean); a set drive is never offered for Prepare$" <<<"$st" || { echo "$st"; fail "status: unmounted set drive"; }
grep -q "/dev/null.*\[usb prepare\]" <<<"$st" && { echo "$st"; fail "unmounted set drive offered for Prepare"; }
pass "usb status: ZFS disk shown with the fix, USB disk with RM=0 offered, unmounted set drive shown as set not mounted (no Prepare), SD slot and card reader not listed"
expect_fail "prepare-master refuses an unmounted set drive" "/dev/null is the master of field set TESTSET1: set not mounted" \
  fl mc usb prepare-master --device /dev/null --label NOPE --yes
expect_fail "prepare-master refuses a ZFS-signature disk with the fix (before sudo)" "/dev/zero has an existing ZFS signature; wipe it first (wipefs), then Prepare" \
  fl mc usb prepare-master --device /dev/zero --label NOPE --yes
expect_fail "prepare-master refuses the SD card slot" "camera cards and SD slots are never prepared" \
  fl mc usb prepare-master --device /dev/full --label NOPE --yes
grep -q "NOPE" "$CLI"/logs/*.log && fail "refused prepare was logged as prepared"

echo "== mirror to the set + direct to the server"
mc ingest "$CARD" "${ING[@]}" --mirror-set --set FIELD-B --scan-root "$USB" > "$W/i6.out" 2>/dev/null
F6=$(awk '/^ingested /{print $2}' "$W/i6.out")
[ -d "$SRV/mags/$F6" ] && [ ! -e "$CLI/staging/$F6" ] || fail "mirror route server/staging"
for d in FIELD-B_M FIELD-B_S; do grep -q "^$F6 | synced | " "$USB/$d/magvault-backup.txt" || fail "mirror not synced on $d"; done
grep -q "INFO   staging   Mag $F6 removed from local staging: two backups exist (server and field set FIELD-B)" "$CLI"/logs/*.log || fail "autoclean not logged"
pass "staging + mirror: committed, set copy marked synced, staging cleaned (two backups: server + set)"
mc ingest "$CARD" "${ING[@]}" --via direct > "$W/i7.out" 2>"$W/i7.err" || { cat "$W/i7.err"; fail "direct"; }
F7=$(awk '/^ingested /{print $2}' "$W/i7.out")
[ -d "$SRV/mags/$F7" ] && [ ! -e "$CLI/staging/$F7" ] || fail "direct route"
[ -z "$(ls -A "$CLI/staging/.incoming")" ] || fail "direct left files in staging/.incoming"
pass "direct: card → server, no local copy left"
expect_fail "direct refused when offline" "needs the server" mc ingest "$CARD" "${ING[@]}" --via direct --no-sync
n_projects=$(sql "select count(*) from projects where name='Field'")
[ "$n_projects" = 1 ] || fail "project duplicated ($n_projects)"
pass "all client mags in one project (project list served by the server)"

echo "== staging: two-backup rule offline, manual clean, autoclean off"
mc ingest "$CARD" "${ING[@]}" --mirror-set --set FIELD-B --scan-root "$USB" --no-sync > "$W/i9.out" 2>/dev/null || fail "offline mirror"
F9=$(awk '/^ingested /{print $2}' "$W/i9.out")
[ -d "$CLI/staging/$F9" ] || fail "offline mirror: staging"
grep -q "$F9  staging is the only copy\|$F9  on field set FIELD-B, not yet on the server" <<<"$(mc staging --scan-root "$USB")" || { mc staging --scan-root "$USB"; fail "staging list (pending)"; }
mc sync --scan-root "$USB" > "$W/s5.out" 2>&1 || { cat "$W/s5.out"; fail "sync offline mirror"; }
grep -q "cleaned   $F9  (local staging: two backups exist)" "$W/s5.out" || { cat "$W/s5.out"; fail "sync did not clean the mirrored staging copy"; }
grep -q "^$F9 | synced | " "$USB/FIELD-B_M/magvault-backup.txt" || fail "set copy not marked synced by the staging upload"
[ "$(grep -c "synced    $F9" "$W/s5.out")" = 1 ] || { cat "$W/s5.out"; fail "uploaded twice"; }
[ ! -e "$CLI/staging/$F9" ] || fail "staging not cleaned after sync"
pass "offline staging + set: sync uploads once, marks the set synced, cleans staging (two backups)"
lst=$(mc staging)
grep -q "$F1  on the server; kept in staging until a second backup exists" <<<"$lst" || { echo "$lst"; fail "staging list"; }
grep -qE "local staging .* used / .* free  ·  autoclean on \(two backups\)" <<<"$lst" || { echo "$lst"; fail "staging usage line"; }
out=$(mc staging clean 2>&1); grep -q "kept      $F1" <<<"$out" && [ -d "$CLI/staging/$F1" ] || { echo "$out"; fail "staging clean removed a one-backup mag"; }
mc ingest "$CARD" "${ING[@]}" --no-sync > "$W/i10.out" 2>/dev/null; F10=$(awk '/^ingested /{print $2}' "$W/i10.out")
expect_fail "a pending staged mag is never removed" "staging is the only copy besides the card; never removed" mc staging clean "$F10" --yes
mc staging clean "$F1" --yes > "$W/sc.out" 2>&1 || { cat "$W/sc.out"; fail "staging clean <folder>"; }
[ ! -e "$CLI/staging/$F1" ] && grep -q "removed from local staging by the operator (1 backup(s))" "$CLI"/logs/*.log || fail "named clean"
pass "staging list and clean: two-backup rule; a named server-confirmed mag can be removed; pending never"
sed -i 's/^staging_autoclean:.*/staging_autoclean: no/' "$CCFG/magvault.conf"
mc ingest "$CARD" "${ING[@]}" --mirror-set --set FIELD-B --scan-root "$USB" > "$W/i11.out" 2>"$W/i11.err" || fail "mirror with autoclean off"
F11=$(awk '/^ingested /{print $2}' "$W/i11.out")
[ -d "$CLI/staging/$F11" ] && grep -q "staging autoclean is off" "$W/i11.err" || { cat "$W/i11.err"; fail "autoclean off ignored"; }
mc staging clean --scan-root "$USB" > "$W/sc2.out" 2>&1; grep -q "removed   $F11  (two backups)" "$W/sc2.out" || { cat "$W/sc2.out"; fail "manual clean with autoclean off"; }
sed -i 's/^staging_autoclean:.*/staging_autoclean: yes/' "$CCFG/magvault.conf"
mc sync >/dev/null 2>&1 || fail "sync pending F10"
pass "staging_autoclean: no keeps two-backup mags until \`magvault staging clean\`"

echo "== camera profile checked on the server before the client uploads"
cp "$CCFG/cameras/sony-a7siii.cam" "$CCFG/cameras/sony-local.cam"
sed -i 's/^id: sony-a7siii/id: sony-local/; s/^name: .*/name: Sony Local Only/' "$CCFG/cameras/sony-local.cam"
before=$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_' || true)
expect_fail "ingest refused before copying when the server lacks the profile" "camera profile \"sony-local\" is not on the server" \
  mc ingest "$CARD" --project Field --camera sony-local --shoot-date 2026-11-20 --yes --force
[ "$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_' || true)" = "$before" ] || fail "something was copied to staging"
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a" | grep -v '^\.client-log' || true)" ] || fail "something was uploaded"
mc ingest "$CARD" --project Field --camera sony-local --shoot-date 2026-11-20 --yes --force --no-sync > "$W/i12.out" 2>"$W/i12.err" || { cat "$W/i12.err"; fail "offline ingest with a local-only profile"; }
grep -q "does not accept this mag: camera profile \"sony-local\" is not on the server" "$W/i12.err" || { cat "$W/i12.err"; fail "offline warning (cached server list)"; }
F12=$(awk '/^ingested /{print $2}' "$W/i12.out")
set +e; mc sync > "$W/s6.out" 2>&1; rc=$?; set -e
[ $rc = 1 ] && grep -q "FAILED    $F12  not uploaded: camera profile \"sony-local\" is not on the server" "$W/s6.out" || { cat "$W/s6.out"; fail "sync pre-check"; }
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a" | grep -v '^\.client-log' || true)" ] || fail "sync uploaded a mag the server refuses"
rm -rf "${CLI:?}/staging/$F12" "$CCFG/cameras/sony-local.cam"
pass "camera values checked against the server's profiles: refused before copying online, warned offline, never uploaded by sync"

echo "== project requirements: fixed lists at creation, warning at ingest, logged to the project"
expect_fail "requirement values come from fixed lists" "--require-fps \"23.976\" must be one of 24, 25, 30, 50, 60" \
  ms ingest "$CARD" --project ReqTest --camera sony-a7siii --require-fps 23.976 --yes
out=$(ms ingest "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 25 --require-resolution HD --require-gop intra --yes 2>&1) || { echo "$out"; fail "server ingest with requirements"; }
grep -q "requires    25 fps · HD · intra" <<<"$out" || { echo "$out"; fail "requirements not shown"; }
grep -q "WARNING     Camera footage does not meet project requirements. (resolution SD (project requires HD); GOP long-GOP (project requires intra))" <<<"$out" || { echo "$out"; fail "requirements warning"; }
RF=$(awk '/^ingested /{print $2}' <<<"$out")
[ -d "$SRV/mags/$RF" ] || fail "not a hard stop"
[ "$(sql "select requirements from projects where name='ReqTest'")" = "fps=25 res=HD gop=intra" ] || fail "requirements not stored"
grep -q "^requirements_warning: resolution SD (project requires HD); GOP long-GOP (project requires intra)$" "$SRV/mags/$RF/magcard.txt" || fail "warning not on the mag card"
pl=$(ms project-log ReqTest)
grep -q "WARN   Camera footage does not meet project requirements. Mag $RF: resolution SD" <<<"$pl" || { echo "$pl"; fail "project log"; }
grep -q "WARN   project   project ReqTest: Camera footage does not meet project requirements." "$SRV"/logs/*.log || fail "server log"
expect_fail "an existing project keeps its requirements" "already exists with requirements 25 fps · HD · intra" \
  ms ingest "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 50 --yes
grep -q "ReqTest (T)  requires 25 fps · HD · intra  · 1 warning(s) in the project log" <<<"$(ms projects)" || { ms projects; fail "server projects"; }
wait_for 10 client_lists "ReqTest (T)  requires 25 fps · HD · intra$" || true
grep -q "ReqTest (T)  requires 25 fps · HD · intra$" <<<"$(mc projects)" || { mc projects; fail "client projects: requirements from the server"; }
out=$(mc ingest "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --yes --force 2>&1) || { echo "$out"; fail "client ingest into a project with requirements"; }
grep -q "WARNING     Camera footage does not meet project requirements." <<<"$out" || { echo "$out"; fail "client warning"; }
CRF=$(awk '/^ingested /{print $2}' <<<"$out")
[ "$(sql "select count(*) from project_log l join projects p on p.id=l.project_id where p.name='ReqTest' and l.message like '%$CRF%'")" = 1 ] || fail "server did not log the client mag to the project"
grep -q "WARN   project   project ReqTest: Camera footage does not meet project requirements. Mag $CRF" "$CLI"/logs/*.log || fail "client log"
expect_fail "client: a new temp project needs a frame rate" "a new temp project needs a frame rate" \
  mc ingest "$CARD" --project ReqNew --camera sony-a7siii --shoot-date 2026-11-20 --require-resolution SD --yes --force
out=$(mc ingest "$CARD" --project ReqNew --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 25 --require-resolution SD --yes --force 2>&1) || { echo "$out"; fail "client new project with requirements"; }
grep -q "card meets the project requirements" <<<"$out" || { echo "$out"; fail "matching card"; }
[ "$(sql "select kind, requirements from projects where name='ReqNew'")" = "temp|fps=25 res=SD" ] || fail "client new temp created without its requirements"
pass "requirements: fixed lists, stored at creation (server and client), warning not a hard stop, on the mag card and in the project log (server ingest and client upload)"

echo "== mixed-camera card: warned and asked, --yes refuses, --mixed-ok accepts"
MX="$W/mixed/MIXED"; mkdir -p "$MX/PRIVATE/M4ROOT/CLIP"
for n in 1 2; do mkclip "$MX/PRIVATE/M4ROOT/CLIP/C000$n.MP4"; done
printf '<NonRealTimeMeta><Device manufacturer="Sony" modelName="ILCE-7M3"/></NonRealTimeMeta>' > "$MX/PRIVATE/M4ROOT/CLIP/C0001M01.XML"
printf '<NonRealTimeMeta><Device manufacturer="Sony" modelName="FDR-AX53"/></NonRealTimeMeta>' > "$MX/PRIVATE/M4ROOT/CLIP/C0002M01.XML"
MXA=(--project Field --camera sony-ilce-7m3 --shoot-date 2026-11-20)
expect_fail "--yes refuses a card with two cameras" "this card holds clips from more than one camera (ILCE-7M3, FDR-AX53)" mc ingest "$MX" "${MXA[@]}" --yes
out=$(mc ingest "$MX" "${MXA[@]}" 2>&1 </dev/null) && fail "without --yes the mixed card must be confirmed"
grep -q "WARNING: this card holds clips from more than one camera (ILCE-7M3, FDR-AX53); one mag is one camera" <<<"$out" && grep -q "confirmation needed" <<<"$out" || { echo "$out"; fail "mixed warning before the question"; }
out=$(mc ingest "$MX" "${MXA[@]}" --yes --mixed-ok 2>&1) || { echo "$out"; fail "--mixed-ok"; }
MXF=$(awk '/^ingested /{print $2}' <<<"$out")
grep -qx "mixed_cameras: ILCE-7M3, FDR-AX53" "$SRV/mags/$MXF/magcard.txt" || fail "mixed cameras not recorded on the mag card"
pass "mixed cameras: --yes refuses, without --yes the warning comes before the question, --mixed-ok ingests and records both models"

echo "== temp projects on the client: create, edit, delete; locked once a mag is assigned"
mc projects new Dawn --require-fps 50 --require-resolution HD --notes "B cam" > "$W/t1.out" || fail "projects new"
grep -q "Dawn (T)  requires 50 fps · HD  · local temp, not on the server yet" "$W/t1.out" || { cat "$W/t1.out"; fail "new temp line"; }
grep -q "Dawn (T)  requires 50 fps · HD  · local temp, not on the server yet (e edit, delete)" <<<"$(mc projects)" || { mc projects; fail "local temp listed"; }
expect_fail "a temp needs a frame rate" "needs a frame rate" mc projects new Noon --require-resolution HD
expect_fail "a name in use (any case) is refused" "already used by Field" mc projects new field --require-fps 25
expect_fail "a local temp's name is in use too" "already used by Dawn (T)" mc projects new DAWN --require-fps 25
mc projects edit Dawn --name Dawn2 --require-fps 25 >/dev/null || fail "edit a free temp"
grep -q "Dawn2 (T)  requires 25 fps · HD" <<<"$(mc projects)" || { mc projects; fail "edit not kept"; }
expect_fail "real projects are not edited on the client" "Project manager" mc projects edit Field --require-fps 25
expect_fail "delete asks first" "confirmation needed" mc projects delete Dawn2 </dev/null
mc projects delete Dawn2 --yes >/dev/null || fail "delete a free temp"
mc projects | grep -q Dawn && fail "deleted temp still listed"
grep -q "INFO   project   temp project Dawn created" "$CLI"/logs/*.log && grep -q "temp project Dawn2 deleted" "$CLI"/logs/*.log || fail "temp project changes not logged"
mc projects new Dusk --require-fps 25 --notes "Night unit" >/dev/null || fail "new Dusk"
DUSK=$(awk -F' [|] ' '$2=="Dusk"{print $1}' "$CCFG/temp-projects.txt")
mc ingest "$CARD" --project Dusk --camera sony-a7siii --shoot-date 2026-11-20 --yes --force --no-sync > "$W/t2.out" 2>/dev/null || fail "ingest into a local temp"
DF=$(awk '/^ingested /{print $2}' "$W/t2.out")
grep -q " | Dusk | fps=25 | .* | $DF | Night unit$" "$CCFG/temp-projects.txt" || { cat "$CCFG/temp-projects.txt"; fail "mag not recorded on the temp"; }
expect_fail "a temp with a mag is locked (edit)" "locked: 1 mag(s) assigned here" mc projects edit Dusk --require-fps 50
expect_fail "a temp with a mag is locked (delete)" "locked: 1 mag(s) assigned here" mc projects delete Dusk --yes
grep -qx "project_uuid: $DUSK" "$CLI/staging/$DF/magcard.txt" && grep -qx "project_kind: temp" "$CLI/staging/$DF/magcard.txt" \
  && grep -qx "project_requirements: fps=25" "$CLI/staging/$DF/magcard.txt" && grep -qx "project_notes: Night unit" "$CLI/staging/$DF/magcard.txt" || fail "temp keys on the staged magcard"
mc sync > "$W/t3.out" 2>&1 || { cat "$W/t3.out"; fail "sync Dusk"; }
[ "$(sql "select id, kind, requirements, notes from projects where name='Dusk'")" = "$DUSK|temp|fps=25|Night unit" ] || fail "server temp Dusk from the magcard"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$DF'")" = 0 ] || fail "temp mag encoded"
wait_for 10 grep -q "$DUSK" "$SRV/mags/.incoming/.results/projects.txt" || true
expect_fail "after sync the temp is server-owned" "on the server: the producer renames or merges it in the Project manager" mc projects edit Dusk --require-fps 50
grep -q "$DUSK" "$CCFG/temp-projects.txt" && fail "local entry kept after the server listed the temp"
pass "client temps: new (name + FPS, notes), name in use refused, edit and delete (asks) while free, locked by a mag, created on the server from the magcard, then server-owned"

echo "== no auto-merge by name: an offline client's temp stays its own project"
ms projects create Night --require-fps 25 >/dev/null || fail "create Night"   # this client's cached list does not have it yet
NI=(--project Night --camera sony-a7siii --shoot-date 2026-11-20 --yes --force --no-sync)
mc ingest "$CARD" "${NI[@]}" > "$W/n1.out" 2>&1 && fail "offline new temp without --require-fps"
grep -q "a new temp project needs a frame rate" "$W/n1.out" || { cat "$W/n1.out"; fail "fps message"; }
mc ingest "$CARD" "${NI[@]}" --require-fps 25 > "$W/n1.out" 2>/dev/null || fail "offline Night 1"
mc ingest "$CARD" "${NI[@]}" > "$W/n2.out" 2>/dev/null || fail "offline Night 2 (reuses the local temp)"
N1=$(awk '/^ingested /{print $2}' "$W/n1.out"); N2=$(awk '/^ingested /{print $2}' "$W/n2.out")
NIGHT=$(sql "select id from projects where name='Night' and kind='real'")
U1=$(awk -F': ' '/^project_uuid:/{print $2}' "$CLI/staging/$N1/magcard.txt")
U2=$(awk -F': ' '/^project_uuid:/{print $2}' "$CLI/staging/$N2/magcard.txt")
[ -n "$U1" ] && [ "$U1" = "$U2" ] && [ "$U1" != "$NIGHT" ] || fail "offline ingests did not share one local temp ($U1 / $U2)"
pass "two offline ingests reuse the client's own temp project UUID"
mc sync > "$W/n3.out" 2>&1 || { cat "$W/n3.out"; fail "sync Night"; }
[ "$(sql "select kind from projects where name='Night' order by kind")" = "$(printf 'real\ntemp')" ] || fail "expected the real Night and a separate temp Night"
[ "$(sql "select count(*) from mags m where m.project_id='$U1' and m.folder in ('$N1','$N2')")" = 2 ] || fail "Night mags not in the client's temp"
[ "$(sql "select count(*) from mags where project_id='$NIGHT'")" = 0 ] || fail "mags merged into the real project by name"
grep -qx "project_uuid: $U1" "$SRV/mags/$N1/magcard.txt" || fail "magcard project changed"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder in ('$N1','$N2')")" = 0 ] || fail "temp mags encoded"
grep -q "^ok  *$N1" <<<"$(ms reconcile "$N1")" || fail "reconcile temp mag"
wait_for 10 client_lists "  Night (T)  requires 25 fps" || true
lst=$(mc projects)
grep -q "  Night  requires" <<<"$lst" && grep -q "  Night (T)  requires 25 fps" <<<"$lst" || { echo "$lst"; fail "client lists both Night and Night (T)"; }
pass "no auto-merge: the temp is created on the server under the client's UUID beside the real Night (producer merges later); temp mags not encoded"

echo "== Project manager (server): every write is a request that serve applies"
expect_fail "a real project needs a frame rate (refused by serve)" "refused by serve: a frame rate is required" ms projects create NoFps
expect_fail "an open real project's name is not reused (any case)" "already named \"Field\"" ms projects create field --require-fps 25
expect_fail "merge needs --into" "needs --into" ms projects merge "$U1"
expect_fail "a name used by two open projects needs the UUID" "2 projects are named \"Night\"; use the UUID" ms projects merge Night --into Field
expect_fail "only a temp is merged" "only a temp project is merged" ms projects merge Field --into YesTest
grep -q "WARN   project   create by .* refused: a frame rate is required" "$SRV"/logs/*.log || fail "refused request not logged"
ME=$(id -un)
out=$(ms projects create Spare --require-fps 50 --require-resolution HD --notes "B unit") || fail "create Spare"
grep -q "^real project Spare created (requires 50 fps · HD)$" <<<"$out" || { echo "$out"; fail "create message"; }
SPARE=$(awk '/^  project /{print $2}' <<<"$out")
[ "$(sql "select kind, status, requirements, notes, approved_by from projects where id='$SPARE'")" = "real|open|fps=50 res=HD|B unit|$ME" ] || fail "Spare row"
grep -q "INFO   project   create by $ME: real project Spare created" "$SRV"/logs/*.log || fail "create not logged with the account"
ms projects requirements Spare --require-fps 25 >/dev/null || fail "requirements"
[ "$(sql "select requirements from projects where id='$SPARE'")" = "fps=25 res=HD" ] || fail "requirements kept the resolution"
sql "select message from project_log where project_id='$SPARE'" | grep -q "^Requirements changed from 50 fps · HD to 25 fps · HD by $ME; later ingests" || fail "requirements change not in the project log"
ms projects close Spare >/dev/null || fail "close"
ms projects | grep -q "Spare" && fail "closed project still listed"
ms projects --all | grep -q "  Spare  requires 25 fps · HD  · closed" || { ms projects --all; fail "--all"; }
wait_for 10 not client_lists Spare || true
mc projects | grep -q Spare && fail "closed project offered to clients"
ms projects reopen Spare >/dev/null || fail "reopen"
expect_fail "a temp with mags is merged or approved, not closed" "a temp with mags is merged or approved" ms projects close ReqNew
pass "create (FPS required, name free, logged with the account), requirements, close / reopen, refusals come from serve"

# Approve a temp under a new name: it becomes real, its mag gets its 320p job and its card.
out=$(ms projects approve Dusk --name "Dusk Final") || fail "approve Dusk"
grep -q "Dusk (T) approved as real project Dusk Final (renamed from Dusk): 1 mag(s), 1 320p job(s) queued" <<<"$out" || { echo "$out"; fail "approve message"; }
[ "$(sql "select kind, name, approved_by from projects where id='$DUSK'")" = "real|Dusk Final|$ME" ] || fail "approved row"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$DF' and j.status='queued'")" = 1 ] || fail "no 320p job after approve"
[ "$(sql "select count(*) from clips c join mags m on m.id=c.mag_id where m.folder='$DF' and c.proxy_status!='pending'")" = 0 ] || fail "clips not pending"
grep -qx "project_name: Dusk Final" "$SRV/mags/$DF/magcard.txt" && grep -qx "project_kind: real" "$SRV/mags/$DF/magcard.txt" \
  && ! grep -q "^project_requirements:" "$SRV/mags/$DF/magcard.txt" && ls "$SRV/mags/$DF/.magvault/"magcard.*.backup >/dev/null 2>&1 || fail "server card after approve"
grep -q "^ok  *$DF" <<<"$(ms reconcile "$DF")" || fail "reconcile after approve"
pass "approve: temp becomes real under a new name, 320p job queued, server magcard rewritten (backup kept), reconciles"

# Merge the client's temp Night into the real Night.
out=$(ms projects merge "$U1" --into "$NIGHT") || fail "merge"
grep -q "Night (T) merged into Night: 2 mag(s), 2 320p job(s) queued" <<<"$out" || { echo "$out"; fail "merge message"; }
[ "$(sql "select count(*) from mags where project_id='$NIGHT' and folder in ('$N1','$N2')")" = 2 ] || fail "mags not moved"
[ "$(sql "select status, approved_by from projects where id='$U1'")" = "closed|$ME" ] || fail "merged temp not closed"
sql "select message from project_log where project_id='$U1'" | grep -q "^Merged into Night \[$NIGHT\] by $ME: 2 mag(s)$" || fail "merge not in the temp's project log"
sql "select message from project_log where project_id='$NIGHT'" | grep -q "merged in by $ME: 2 mag(s), 2 320p job(s) queued" || fail "merge not in the target's project log"
for f in "$N1" "$N2"; do
  grep -qx "project_uuid: $NIGHT" "$SRV/mags/$f/magcard.txt" || fail "server card of $f after merge"
  grep -q "^ok  *$f" <<<"$(ms reconcile "$f")" || fail "reconcile $f after merge"
done
expect_fail "a merged temp is not reopened" "was merged into $NIGHT" ms projects reopen "$U1"
pass "merge: mags move to the real project with 320p jobs, temp closed, recorded in both project logs, cards rewritten"

# Pull-back: the client's staged cards follow on the next sync.
out=$(mc sync 2>&1) || { echo "$out"; fail "sync for pull-back"; }
grep -q "assigned  $N1  now in project Night  (local staging; card rewritten)" <<<"$out" && grep -q "assigned  $DF  now in project Dusk Final  (local staging" <<<"$out" || { echo "$out"; fail "pull-back output"; }
grep -qx "project_uuid: $NIGHT" "$CLI/staging/$N1/magcard.txt" && grep -qx "project_kind: real" "$CLI/staging/$N1/magcard.txt" || fail "staged card not pulled back"
ls "$CLI/staging/$N1/.magvault/"magcard.*.backup >/dev/null 2>&1 || fail "staged card backup"
grep -q "Mag $N1: magcard now in project Night (local staging; previous card backed up)" "$CLI"/logs/*.log || fail "pull-back not logged"
out=$(mc sync 2>&1); grep -q "^assigned" <<<"$out" && { echo "$out"; fail "pull-back repeated"; }
pass "pull-back: staged magcards rewritten to the real project on sync (backup kept, logged), once"

# A mag still pending on the client names a temp that was merged meanwhile: it goes to the
# real project the temp was merged into.
mc projects new Late --require-fps 25 >/dev/null || fail "new Late"
LI=(--project Late --camera sony-a7siii --shoot-date 2026-11-20 --yes --force)
mc ingest "$CARD" "${LI[@]}" > "$W/l1.out" 2>/dev/null || fail "Late 1"
LATE=$(sql "select id from projects where name='Late'")
mc ingest "$CARD" "${LI[@]}" --no-sync > "$W/l2.out" 2>/dev/null || fail "Late 2 (offline)"
L2=$(awk '/^ingested /{print $2}' "$W/l2.out")
grep -qx "project_uuid: $LATE" "$CLI/staging/$L2/magcard.txt" || fail "Late 2 not in the temp"
ms projects merge Late --into Field >/dev/null || fail "merge Late"
FIELD=$(sql "select id from projects where name='Field'")
out=$(mc sync 2>&1) || { echo "$out"; fail "sync after merge"; }
[ "$(sql "select project_id from mags where folder='$L2'")" = "$FIELD" ] || fail "upload naming a merged temp not redirected"
grep -qx "project_uuid: $FIELD" "$SRV/mags/$L2/magcard.txt" && grep -qx "project_name: Field" "$SRV/mags/$L2/magcard.txt" || fail "server card of the redirected mag"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$L2'")" = 1 ] || fail "redirected mag not queued for 320p"
grep -q "assigned  $L2  now in project Field  (local staging" <<<"$out" || { echo "$out"; fail "redirected mag not pulled back on the client"; }
pass "an upload naming a merged temp goes into the real project (320p job, server card, client pull-back)"

ms projects rename "Dusk Final" --name "Dusk 2026" >/dev/null || fail "rename"
grep -qx "project_name: Dusk 2026" "$SRV/mags/$DF/magcard.txt" || fail "card after rename"
expect_fail "rename to a real project's name" "already named \"Field\"" ms projects rename "Dusk 2026" --name Field
pass "rename: name and server cards follow"

echo "== Project manager TUI (server magvault ui, a bot at the keyboard)"
cat > "$W/pm.script" <<'TUI'
wait Project manager
wait server running
send m
wait Open real projects
send n
wait New real project
send TuiReal
down
right
wait Frame rate  ◀ 24 fps ▶
send \r
wait real project TuiReal created (requires 24 fps)
seek ReqNew (T)
send a
wait Approve ReqNew (T)
send \r
wait ReqNew (T) approved as real project ReqNew
send \e
wait m  Project manager
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/pm.script" -- "$MV" --config "$SCFG" ui > "$W/pm.out" 2>&1 || { cat "$W/pm.out"; fail "Project manager TUI"; }
[ "$(sql "select kind, requirements, approved_by from projects where name='TuiReal'")" = "real|fps=24|$ME" ] || fail "TUI create"
[ "$(sql "select kind from projects where name='ReqNew'")" = real ] || fail "TUI approve"
pass "Project manager TUI: n creates a real project, a approves a temp; both through serve"

echo "== Job card (client): read-only for normal keys; a producer key changes requirements through serve"
gate() { SSH_ORIGINAL_COMMAND="$1" "$MV" gate --spool "$SRV/mags/.incoming/.clients" --results "$SRV/mags/.incoming/.results" --client "$2"; }
jc=$(mc jobcard) || fail "jobcard list"
grep -q "^this key: operator (the Job card is read-only)$" <<<"$jc" && grep -q "^Field  frame rate  25 fps · resolution  any · GOP         any$" <<<"$jc" || { echo "$jc"; fail "jobcard list"; }
grep -q "^  frame rate  25 fps$" <<<"$(mc jobcard Field)" || { mc jobcard Field; fail "one Job card"; }
expect_fail "a normal key cannot change the Job card (the gate refuses)" "the key dit-a is not a producer key; the Job card is read-only for it" mc jobcard Field --require-fps 50
out=$(mc jobcard Field --require-fps 50 2>&1) && fail "normal key accepted"
[ "$(grep -o "error:" <<<"$out" | wc -l)" = 1 ] || { echo "$out"; fail "the refusal prints error: more than once"; }
grep -q "WARN   project   Job card of Field not changed: the key dit-a is not a producer key; the Job card is read-only for it" "$CLI"/logs/*.log || fail "refusal not in the client log"
wait_for 10 server_log_has "WARN   client    dit-a  Job card by client key dit-a refused" || true
grep -q "WARN   client    dit-a  Job card by client key dit-a refused: the key dit-a is not a producer key; the Job card is read-only for it (project Field)" "$SRV"/logs/*.log || fail "normal-key refusal not in the server log"
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a/jobcard" 2>/dev/null)" ] || fail "a refused key left a request"
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25" ] || fail "Field changed by a normal key"
# A request forged into the spool (rsync can write there) is still refused by serve.
mkdir -p "$SRV/mags/.incoming/.clients/dit-a/jobcard"
FID=$(python3 -I -c "import uuid; print(uuid.uuid4())")
printf 'format: magvault-request/1\nrequest_id: %s\naction: requirements\nproject: %s\nrequirements: fps=60\n' "$FID" "$(sql "select id from projects where name='Field'")" > "$SRV/mags/.incoming/.clients/dit-a/jobcard/$FID.req"
for _ in $(seq 50); do [ -e "$SRV/mags/.incoming/.results/dit-a/jobcard-$FID.result" ] && break; sleep 0.1; done
grep -q "^status: refused$" "$SRV/mags/.incoming/.results/dit-a/jobcard-$FID.result" || fail "forged Job card request not refused"
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25" ] || fail "forged request applied"
grep -q "WARN   project   Job card by client key dit-a refused: not a producer key" "$SRV"/logs/*.log || fail "refused Job card not logged"
pass "Job card list and card; a normal key is refused by the gate and, for a forged request, by serve"

# Mark dit-a as a producer key (server setting; serve reads it without a restart).
echo "producer_keys: dit-a" >> "$SCFG/magvault.conf"
for _ in $(seq 50); do grep -qx dit-a "$SRV/mags/.incoming/.results/producers.txt" 2>/dev/null && break; sleep 0.1; done
grep -q "^this key: producer" <<<"$(mc jobcard)" || { mc jobcard; fail "role producer"; }
out=$(mc jobcard Field --require-resolution HD) || fail "producer Job card change"
grep -q "^Field now requires 25 fps · HD$" <<<"$out" || { echo "$out"; fail "Job card message"; }
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25 res=HD" ] || fail "Job card not applied (frame rate kept)"
sql "select message from project_log where project_id=(select id from projects where name='Field')" | grep -q "^Requirements changed from 25 fps to 25 fps · HD by client key dit-a; later ingests" || fail "Job card change not in the project log with the key label"
grep -q "INFO   project   Job card by client key dit-a: Field now requires 25 fps · HD" "$SRV"/logs/*.log || fail "Job card change not in the server log"
grep -q "INFO   project   Job card of Field: Field now requires 25 fps · HD" "$CLI"/logs/*.log || fail "Job card change not in the client log"
expect_fail "the Job card cannot drop the frame rate" "a frame rate is required" gate "jobcard $(sql "select id from projects where name='Field'") res=SD" dit-a
expect_fail "the Job card never creates a project" "not found" gate "jobcard $(python3 -I -c 'import uuid; print(uuid.uuid4())') fps=25" dit-a
mc projects new LocalJ --require-fps 25 >/dev/null || fail "LocalJ"
expect_fail "a local temp is changed with projects edit" "is a local temp project (not on the server yet)" mc jobcard LocalJ --require-fps 30
mc projects delete LocalJ --yes >/dev/null
expect_fail "another key is not a producer key" "the key dit-b is not a producer key" gate "jobcard $(sql "select id from projects where name='Field'") fps=30" dit-b
wait_for 10 server_log_has "WARN   client    dit-b  Job card by client key dit-b refused" || true
grep -q "WARN   client    dit-b  Job card by client key dit-b refused: the key dit-b is not a producer key; the Job card is read-only for it (project Field)" "$SRV"/logs/*.log || fail "dit-b refusal not in the server log"
pass "producer key: changes an open project's requirements (frame rate required, values kept), logged with the key label on both sides; never creates a project"

cat > "$W/jc.script" <<'TUI'
wait 1 Modules
send j
wait Job card
wait This key: producer
seek Spare
wait Resolution   HD
send e
wait Change the Job card
right
wait Frame rate  ◀ 30 fps ▶
send \r
wait Spare now requires 30 fps · HD
send \e
send \e
wait 1 Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/jc.script" -- "$MV" --config "$CCFG" ui > "$W/jc.out" 2>&1 || { cat "$W/jc.out"; fail "Job card TUI"; }
[ "$(sql "select requirements from projects where name='Spare'")" = "fps=30 res=HD" ] || fail "TUI Job card not applied"
grep -q "INFO   project   Job card of Spare: Spare now requires 30 fps · HD" "$CLI"/logs/*.log || fail "TUI Job card line differs from the CLI's"
ms projects close Spare >/dev/null
expect_fail "the Job card of a closed project is refused by serve" "refused by serve: Spare is closed" gate "jobcard $(sql "select id from projects where name='Spare'") fps=25" dit-a
pass "Job card TUI: j, the producer key changes the frame rate through serve; a closed project is refused"

# ---------------------------------------------------------------------------------------
echo "== Encoder (serve's worker): 320p proxies, ad-hoc jobs, queue actions, GPU → CPU fallback"
if command -v ffmpeg >/dev/null && command -v ffprobe >/dev/null; then
ENC="$SCFG/encoders"
# ffprobe one value: <file> <stream selector> <entries>
fp() { ffprobe -v error -select_streams "$2" -show_entries "$3" -of csv=p=0 "$1" | paste -sd, -; }
job_of() { sql "select j.id from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$1' and j.type='$2' order by j.created_at desc limit 1"; }
job_status() { sql "select status from encoder_jobs where id='$1'"; }
wait_job() { # <job> <status> [seconds]
  for _ in $(seq $(( ${3:-60} * 10 ))); do [ "$(job_status "$1")" = "$2" ] && return 0; sleep 0.1; done
  ms encoder status; sql "select status, error from encoder_jobs where id='$1'"; fail "job ${1:0:8} not $2"; }
wait_idle() { # every job finished (other mags' 320p jobs too)
  for _ in $(seq 1200); do [ "$(sql "select count(*) from encoder_jobs where status in ('queued','running')")" = 0 ] && return 0; sleep 0.1; done
  ms encoder status; fail "the queue did not finish"; }
if [ -w /dev/dri/renderD128 ] && [ -r /dev/dri/renderD128 ]; then GPU=1; else GPU=0; fi

st=$(ms encoder status)
grep -qx "queue    PAUSED (p resumes)" <<<"$st" || { echo "$st"; fail "status: queue not paused"; }
if [ "$GPU" = 1 ]; then
  grep -q "^encoder  GPU · default-320p-gpu · /dev/dri/renderD128$" <<<"$st" || { echo "$st"; fail "status: GPU backend"; }
else
  grep -q "^encoder  CPU · default-320p (GPU not usable: /dev/dri/renderD128: " <<<"$st" || { echo "$st"; fail "status: CPU backend and why"; }
fi
grep -q "  320p   $F1  Field  default-320p  waiting  prio +0  1 clip(s)" <<<"$st" || { echo "$st"; fail "status: waiting 320p job of $F1"; }
pass "encoder status: backend ($([ "$GPU" = 1 ] && echo GPU || echo "CPU, GPU not usable")), queue PAUSED, waiting jobs listed"

# A 50 fps card with two audio streams (mono and 4 channels) and a non-16:9 picture.
ms projects create EncTest --require-fps 50 >/dev/null || fail "EncTest project"
E1="$W/enc/A7SIII_E"; mkdir -p "$E1/PRIVATE/M4ROOT/CLIP"
ffmpeg -v error -y -f lavfi -i testsrc=size=720x576:rate=50 -f lavfi -i sine=frequency=440:sample_rate=48000 -f lavfi -i sine=frequency=880:sample_rate=48000 \
  -map 0 -map 1 -map 2 -ac:a:0 1 -ac:a:1 4 -t 2 -c:v libx264 -g 50 -c:a aac -f mov "$E1/PRIVATE/M4ROOT/CLIP/C0001.MP4"
mkclip "$E1/PRIVATE/M4ROOT/CLIP/C0002.MP4"
out=$(ms ingest "$E1" --project EncTest --camera sony-a7siii --shoot-date 2026-12-03 --yes </dev/null 2>&1) || { echo "$out"; fail "EncTest ingest"; }
EF=$(awk '/^ingested /{print $2}' <<<"$out")
J320=$(job_of "$EF" 320p); [ -n "$J320" ] || fail "no 320p job for $EF"
ms encoder priority "${J320:0:8}" 9 | grep -q "^320p job ${J320:0:8} for $EF: priority 9$" || fail "priority"
grep -qx "encoder queue resumed" <<<"$(ms encoder resume)" || fail "resume"
wait_job "$J320" done 120
JF1=$(job_of "$F1" 320p); wait_job "$JF1" done 120
P="$SRV/proxies/db/$EF/PRIVATE/M4ROOT/CLIP"
[ -f "$P/C0001.MP4.mp4" ] && [ -f "$P/C0002.MP4.mp4" ] || { find "$SRV/proxies"; fail "proxy names: original name + .mp4, under proxies/db/<mag>/<path>"; }
[ -z "$(find "$SRV/proxies/db/$EF" "$SRV/proxies/db/$F1" -name '.*.partial')" ] || fail "a temp file was left"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=height)" = 320 ] || fail "proxy height"
w=$(fp "$P/C0001.MP4.mp4" v:0 stream=width); [ $((w % 2)) = 0 ] && [ "$w" -ge 398 ] && [ "$w" -le 402 ] || fail "720x576 → width $w (aspect kept, even: 400)"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=r_frame_rate)" = 50/1 ] || fail "50 fps not kept"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=nb_frames)" = "$(fp "$E1/PRIVATE/M4ROOT/CLIP/C0001.MP4" v:0 stream=nb_frames)" ] || fail "frame count differs from the source"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,4" ] || fail "audio streams: want mono + 4 ch (no downmix), got $(fp "$P/C0001.MP4.mp4" a stream=channels)"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=codec_name)" = h264 ] || fail "proxy codec"
w=$(fp "$P/C0002.MP4.mp4" v:0 stream=width); [ "$w" -ge 566 ] && [ "$w" -le 570 ] && [ $((w % 2)) = 0 ] || fail "320x180 → width $w"
[ "$(fp "$P/C0002.MP4.mp4" v:0 stream=r_frame_rate)" = 25/1 ] && [ "$(fp "$P/C0002.MP4.mp4" a stream=channels)" = 2 ] || fail "25 fps / stereo clip"
[ "$(sql "select group_concat(distinct c.proxy_status) from clips c join mags m on m.id=c.mag_id where m.folder='$EF'")" = ready ] || fail "proxy_status not ready"
F1P=$(find "$SRV/proxies/db/$F1" -name '*.mp4' | head -1); [ "$(fp "$F1P" v:0 stream=height)" = 320 ] || fail "client mag proxy"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF started: 2 clip(s), $([ "$GPU" = 1 ] && echo GPU || echo CPU) profile" "$SRV"/logs/*.log || fail "job start not logged"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the " "$SRV"/logs/*.log || fail "job done not logged"
grep -q "job ${J320:0:8} for $EF started" <<<"$(grep -m1 -E "320p job [0-9a-f]{8} for .* started" "$SRV"/logs/*.log)" || fail "priority 9 job did not run first"
pass "320p proxies: priority first, height 320, aspect kept (even width), exact fps and frame count, every audio stream (1 + 4 ch), <name>.mp4, proxy_status ready, logged"
[ "$GPU" = 0 ] && grep -q "WARN   encoder   GPU not used, 320p jobs run on the CPU profile default-320p: /dev/dri/renderD128" "$SRV"/logs/*.log && pass "GPU not usable at start: CPU profile, one WARN"
# An interlaced clip with motion (720x576, top field first): stored as 25/1i, its proxy
# deinterlaced one frame per frame, progressive, with every frame (serval close-out a6e31e8).
E2="$W/enc/A7SIII_I"; mkdir -p "$E2/PRIVATE/M4ROOT/CLIP"
ffmpeg -v error -y -f lavfi -i testsrc2=size=720x576:rate=25 -t 2 -vf setfield=tff -c:v libx264 -flags +ilme+ildct \
  -x264-params tff=1 -g 25 -f mov "$E2/PRIVATE/M4ROOT/CLIP/C0001.MP4"
[ "$(fp "$E2/PRIVATE/M4ROOT/CLIP/C0001.MP4" v:0 stream=field_order)" = tt ] || fail "test clip is not interlaced"
# An earlier shoot date: the Encoder TUI check below expects $EF first among EncTest's mags.
out=$(ms ingest "$E2" --project EncTest --camera sony-a7siii --shoot-date 2026-12-02 --yes </dev/null 2>&1) || { echo "$out"; fail "interlaced ingest"; }
IF=$(awk '/^ingested /{print $2}' <<<"$out"); JI=$(job_of "$IF" 320p); wait_job "$JI" done 120
[ "$(sql "select c.fps from clips c join mags m on m.id=c.mag_id where m.folder='$IF'")" = "25/1i" ] || fail "interlaced fps stored"
IP="$SRV/proxies/db/$IF/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4"
[ "$(fp "$IP" v:0 stream=r_frame_rate)" = 25/1 ] && [ "$(fp "$IP" v:0 stream=nb_frames)" = 50 ] || fail "deinterlaced proxy: 25/1 and all 50 frames"
case "$(fp "$IP" v:0 stream=field_order)" in tt|bb|tb|bt) fail "proxy still interlaced";; esac
pass "interlaced source: stored 25/1i, proxy deinterlaced at 25 fps with every frame"
# Event files for outside scripts (PLAN.md D29): the ingest and the finished job, as files
# serve writes within 2 s; init's path.conf names <root>/events.
EV="$SRV/events"; pd=""
for _ in $(seq 50); do pd=$(grep -lx "mag: $EF" "$EV"/*-proxies-done.txt 2>/dev/null | head -1); [ -n "$pd" ] && break; sleep 0.1; done
[ -n "$pd" ] || { ls -la "$EV"; fail "proxies-done event of $EF"; }
mc=$(grep -lx "mag: $EF" "$EV"/*-mag-committed.txt | head -1); [ -n "$mc" ] || fail "mag-committed event of $EF"
[ "$(head -3 "$mc" | cut -d' ' -f1 | tr '\n' ' ')" = "format: seq: event: " ] && grep -qx "format: magvault-event/1" "$mc" || { cat "$mc"; fail "event file header"; }
for want in "event: mag-committed" "project: EncTest" "project_kind: real" "camera: sony-a7siii" "clips: 2" "mag_path: $SRV/mags/$EF"; do
  grep -qxF "$want" "$mc" || { cat "$mc"; fail "mag-committed: $want"; }; done
for want in "event: proxies-done" "job: $J320" "job_kind: 320p" "clips: 2" "proxies_path: $SRV/proxies/db/$EF" "mag_path: $SRV/mags/$EF"; do
  grep -qxF "$want" "$pd" || { cat "$pd"; fail "proxies-done: $want"; }; done
s1=$(sed -n 's/^seq: //p' "$mc"); s2=$(sed -n 's/^seq: //p' "$pd"); [ "$s1" -lt "$s2" ] || fail "seq order ($s1, $s2)"
[ "$(stat -c %a "$EV")" = 2750 ] && [ "$(stat -c %a "$mc")" = 640 ] || fail "events folder 2750, files 0640"
grep -q "INFO   events    event files for outside scripts are written to $EV" "$SRV"/logs/*.log || fail "serve names the events folder"
grep -qF "INFO   events    event $s2 proxies-done written: $(basename "$pd")" "$SRV"/logs/*.log || fail "a published event is logged"
pass "event files: mag-committed and proxies-done in the events folder (magvault-event/1, seq in order, 2750 / 0640)"
[ "$GPU" = 0 ] && [ "$(grep -c "GPU not used, 320p jobs run on the CPU" "$SRV"/logs/*.log)" = 1 ] || [ "$GPU" = 1 ] || fail "the GPU WARN is logged more than once"

# Ad-hoc job with a bad profile: fails with ffmpeg's reason; fixed profile + retry → done.
cat > "$ENC/broken.enc" <<'EOF'
format: magvault-encoder/1
id: broken
name: Broken test profile
type: custom
codec: libnope
height: 240
rate_control: crf
crf: 20
audio_codec: aac
container: mov
EOF
out=$(ms encoder new "$EF" --profile broken --file PRIVATE/M4ROOT/CLIP/C0002.MP4) || { echo "$out"; fail "new job"; }
grep -q "^custom job [0-9a-f]\{8\} for $EF queued: 1 clip(s), profile broken, to custom_encode/$EF/broken/ (not a proxy)$" <<<"$out" || { echo "$out"; fail "new job message"; }
JB=$(job_of "$EF" custom); wait_job "$JB" failed
grep -q "1 of 1 clip(s) failed; first: PRIVATE/M4ROOT/CLIP/C0002.MP4: ffmpeg exit [0-9]*: .*libnope" <<<"$(sql "select error from encoder_jobs where id='$JB'")" || { sql "select error from encoder_jobs where id='$JB'"; fail "failure reason"; }
grep -q "FAILED   1 of 1 clip(s) failed" <<<"$(ms encoder status)" || fail "status shows the failure"
grep -q "WARN   encoder   custom job ${JB:0:8} for $EF failed on the CPU: " "$SRV"/logs/*.log || fail "failure not logged"
sed -i 's/^codec: libnope/codec: libx264/' "$ENC/broken.enc"
grep -q "custom job ${JB:0:8} for $EF queued again" <<<"$(ms encoder retry "${JB:0:8}")" || fail "retry"
wait_job "$JB" done
CE="$SRV/custom_encode/$EF/broken/PRIVATE/M4ROOT/CLIP/C0002.MP4.mov"
[ -f "$CE" ] && [ "$(fp "$CE" v:0 stream=codec_name)" = h264 ] || fail "custom output in custom_encode/<mag>/<profile>/"
[ "$(sql "select group_concat(distinct c.proxy_status) from clips c join mags m on m.id=c.mag_id where m.folder='$EF'")" = ready ] || fail "a custom job touched proxy_status"
[ "$(sql "select requested_by from encoder_jobs where id='$JB'")" = "$ME" ] || fail "requested_by"
pass "ad-hoc job: bad profile fails with ffmpeg's reason (status, log); fixed profile + retry → custom_encode/<mag>/<profile>/, proxies untouched"

# Queue actions on waiting jobs (queue paused): priority, cancel, re-queue; errors are clear.
ms encoder pause >/dev/null
ms encoder new "$EF" --profile broken >/dev/null; JA=$(job_of "$EF" custom)
sleep 1.1   # created_at has whole seconds: B is newer
ms encoder new "$EF" --profile default-320p >/dev/null; JC=$(job_of "$EF" custom)
ms encoder priority "${JC:0:8}" 3 >/dev/null
st=$(ms encoder status)
[ "$(grep -n "${JC:0:8}" <<<"$st" | cut -d: -f1)" -lt "$(grep -n "${JA:0:8}" <<<"$st" | cut -d: -f1)" ] || { echo "$st"; fail "higher priority not listed first"; }
grep -q "custom job ${JA:0:8} for $EF cancelled" <<<"$(ms encoder cancel "${JA:0:8}")" || fail "cancel waiting"
[ "$(job_status "$JA")" = cancelled ] || fail "not cancelled"
expect_fail "retry of a done job refused" "is done; only a failed or cancelled job is retried" ms encoder retry "${J320:0:8}"
expect_fail "priority out of range" "between -9 and 9" ms encoder priority "${JC:0:8}" 12
expect_fail "unknown job" "no encoder job ffffffff" ms encoder cancel ffffffff
expect_fail "a file that is not a clip of the mag" "nope.mov is not a clip of mag $EF" ms encoder new "$EF" --profile broken --file nope.mov
expect_fail "an unknown profile" "no valid encoder profile \"ghost\"" ms encoder new "$EF" --profile ghost
grep -q "re-queued (every clip is encoded again)" <<<"$(ms encoder requeue "${JA:0:8}")" || fail "requeue cancelled"
ms encoder resume >/dev/null
wait_job "$JC" done; wait_job "$JA" done
[ "$(grep -n "custom job ${JC:0:8} for $EF started" "$SRV"/logs/*.log | cut -d: -f1)" -lt "$(grep -n "custom job ${JA:0:8} for $EF started" "$SRV"/logs/*.log | cut -d: -f1)" ] || fail "priority 3 job did not start first"
grep -q "320p job ${J320:0:8} for $EF re-queued" <<<"$(ms encoder requeue "${J320:0:8}")" || fail "requeue done 320p"
wait_job "$J320" done
[ "$(sql "select attempts from encoder_jobs where id='$J320'")" = 2 ] || fail "requeued job attempts"
wait_idle
pass "queue: priority orders waiting jobs, cancel a waiting job, re-queue cancelled / done jobs, clear refusals"

# The producer cannot use the Encoder: a request owned by another account is refused by serve.
PRQ=$(python3 -I -c "import uuid; print(uuid.uuid4())")
printf 'format: magvault-request/1\nrequest_id: %s\naction: encoder-pause\n' "$PRQ" > "$W/$PRQ.req"
POQ=$(python3 -I -c "import uuid; print(uuid.uuid4())")   # what the producer's t sends
printf 'format: magvault-request/1\nrequest_id: %s\naction: encoder-open\n' "$POQ" > "$W/$POQ.req"
if [ "$(id -u)" = 0 ]; then
  NOBODY=$(id -un 65534)
  for q in "$PRQ" "$POQ"; do
    chown 65534 "$W/$q.req"; mv "$W/$q.req" "$SRV/mags/.incoming/.producer/"   # owned by another account before serve sees it
    for _ in $(seq 50); do [ -e "$SRV/mags/.incoming/.producer-results/$q.result" ] && break; sleep 0.1; done
    grep -q "Encoder actions are for the admin" "$SRV/mags/.incoming/.producer-results/$q.result" || { cat "$SRV/mags/.incoming/.producer-results/$q.result"; fail "producer encoder request not refused"; }
  done
  for a in encoder-pause encoder-open; do
    grep -q "WARN   encoder   $a by $NOBODY refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only$" "$SRV"/logs/*.log || fail "$a refusal not logged with its whole reason"
  done
  [ "$(sql "select value from meta where key='encoder_paused'")" = no ] || fail "producer paused the queue"
  pass "an Encoder request from another account (the producer, also its TUI's t) is refused by serve and logged with the whole reason"
else
  rm -f "$W/$PRQ.req" "$W/$POQ.req"
  echo "   (producer refusal needs root to own a request as another account: not run)"
fi

# Client keys never reach the Encoder; every refusal is logged (client log, or the server log
# through the gate's queue), producer key or not.
expect_fail "a client config refuses encoder, with the reason the log gives" "\`encoder\` is a server command: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client, \`mode: client\`)" mc encoder pause
grep -q "WARN   encoder   encoder pause refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client)" "$CLI"/logs/*.log || fail "client refusal not in the client log"
expect_fail "the gate refuses encoder (producer key)" "command refused by the Magvault gate: the Encoder is on the server, for the admin" gate "encoder pause" dit-a
expect_fail "the gate refuses magvault encoder (normal key)" "command refused by the Magvault gate: the Encoder is on the server, for the admin" gate "magvault encoder cancel 1234abcd" dit-b
wait_for 10 server_log_has "WARN   client    dit-b  Encoder by client key dit-b refused" || true
grep -q "WARN   client    dit-a  Encoder by client producer key dit-a refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder pause)" "$SRV"/logs/*.log || fail "gate refusal (producer key) not in the server log"
grep -q "WARN   client    dit-b  Encoder by client key dit-b refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder cancel 1234abcd)" "$SRV"/logs/*.log || fail "gate refusal (normal key) not in the server log"
[ "$(sql "select value from meta where key='encoder_paused'")" = no ] || fail "a client changed the queue"
pass "client keys: encoder refused on the client and by the gate, each refusal logged (client log / server log)"

echo "== magvault keys: generate (written to a new file, or printed), add, revoke, through serve"
expect_fail "generate refuses an --out that exists before making a key" "exists already" ms keys generate cart-g --out "$SCFG/magvault.conf"
ms keys generate cart-g --out "$W/cart-g.key" > "$W/keys-gen.out" || fail "keys generate --out"
[ "$(stat -c %a "$W/cart-g.key")" = 600 ] && grep -q "BEGIN OPENSSH PRIVATE KEY" "$W/cart-g.key" || fail "the private key file (0600)"
grep -q "INFO   keys      private key for cart-g written to $W/cart-g.key; not kept on the server" "$SRV"/logs/*.log || fail "key write not logged"
ms keys generate cart-p > "$W/keys-print.out" || fail "keys generate (printed, piped)"
[ "$(head -1 "$W/keys-print.out")" = "-----BEGIN OPENSSH PRIVATE KEY-----" ] || fail "the private key printed once, alone on stdout (serve's answer on stderr)"
ms keys list | grep -q "^cart-g " && ms keys list | grep -q "^cart-p " || fail "generated keys listed"
# A reader that is gone before the key arrives (`| ssh client …` that could not connect):
# the key is discarded and its public key revoked, not left added (security review P5-S1).
ms keys generate cart-x 2> "$W/keys-pipe.err" | sh -c 'exec 0<&-; sleep 3' || true
grep -q "private key for cart-x discarded, not written; its public key is revoked" "$W/keys-pipe.err" || { cat "$W/keys-pipe.err"; fail "a key piped to a closed reader is discarded"; }
ms keys list | grep -q "^cart-x " && fail "a key not handed over stays added"
grep -rlq "PRIVATE KEY" "$SCFG" "$SRV" 2>/dev/null && fail "a private key kept on the server" || true
ls -d /dev/shm/magvault-key-* 2>/dev/null && fail "a key folder left in /dev/shm" || true
expect_fail "revoke without --yes on no terminal" "add --yes to go ahead" ms keys revoke cart-p </dev/null
ms keys revoke cart-p --yes | grep -q "client key cart-p revoked" || fail "keys revoke"
ms keys list | grep -q "^cart-p " && fail "revoked key still listed"
expect_fail "a client config refuses keys" "is a server command" mc keys
pass "keys: generate written (0600, logged) or printed, list, revoke with --yes; client refused"
TM=$(sql "select m.folder from mags m join projects p on p.id=m.project_id where p.kind='temp' and m.status='online' and exists (select 1 from clips c where c.mag_id=m.id) limit 1")
if [ -n "$TM" ]; then
  expect_fail "no ad-hoc job on a temp-project mag" "ad-hoc jobs are for mags of real projects" ms encoder new "$TM" --profile default-320p
else
  echo "   (no online temp-project mag with clips here: temp refusal not run)"
fi

# GPU → CPU fallback, and cancelling a running job: a stand-in ffmpeg on serve's PATH that
# fails every VAAPI encode (the device cannot be opened), and is slow while $W/ffslow exists.
# With $W/ffgpuok a VAAPI encode "succeeds" (an empty output file, the last argument); with
# $W/ffnodecode too, GPU decoding fails; with $W/ffnoenc every VAAPI run fails, the device
# opened (a format the card cannot take).
mkdir -p "$W/ffwrap"; REAL_FF=$(command -v ffmpeg)
cat > "$W/ffwrap/ffmpeg" <<EOF
#!/bin/sh
case " \$* " in *" h264_vaapi "*)
  [ -e "$W/ffnoenc" ] && { echo "Error while opening encoder (stand-in ffmpeg: GPU run failed)" >&2; exit 1; }
  if [ -e "$W/ffgpuok" ]; then
    case " \$* " in *" -hwaccel vaapi "*) echo x >> "$W/ffhw.count"; [ -e "$W/ffnodecode" ] && { echo "Impossible to convert between the formats (stand-in ffmpeg: no GPU decode)" >&2; exit 1; };; esac
    for a; do last="\$a"; done; : > "\$last"; exit 0
  fi
  echo "Device creation failed: -22 (stand-in ffmpeg: no VAAPI)" >&2; exit 1;; esac
[ -e "$W/ffslow" ] && [ " \$1" != " -version" ] && sleep 30
exec "$REAL_FF" "\$@"
EOF
chmod +x "$W/ffwrap/ffmpeg"
kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
grep -q "^encoder  serve is not running; from magvault.conf: " <<<"$(ms encoder status)" || { ms encoder status; fail "status without serve"; }
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/null|' "$SCFG/magvault.conf"
PATH="$W/ffwrap:$PATH" "$MV" --config "$SCFG" serve > "$W/serve-enc.log" 2>&1 &
SERVE_PID=$!
wait_serve
grep -q "^encoder  GPU · default-320p-gpu · /dev/null$" <<<"$(PATH="$W/ffwrap:$PATH" ms encoder status)" || { ms encoder status; fail "GPU backend with the stand-in device"; }
# encoder status shows what serve uses: a config change without a restart is only noted.
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/dri/none|' "$SCFG/magvault.conf"
st=$(ms encoder status)
grep -q "^encoder  GPU · default-320p-gpu · /dev/null$" <<<"$st" && grep -q "^         magvault.conf changed since serve started (encoder: gpu · CPU default-320p · GPU default-320p-gpu · /dev/dri/none); restart serve to use it$" <<<"$st" || { echo "$st"; fail "status: serve's backend, and the config change noted"; }
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/null|' "$SCFG/magvault.conf"
grep -q "changed since serve started" <<<"$(ms encoder status)" && fail "config back: no note"
pass "encoder status: serve's live backend (not the caller's reading of the config); a config change is noted until serve restarts; without serve it says so"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
grep -qF "WARN   encoder   320p job ${J320:0:8} for $EF: GPU not usable (ffmpeg exit 1: Device creation failed: -22 (stand-in ffmpeg: no VAAPI) (the VAAPI device /dev/null could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)); the rest of the job runs on the CPU profile default-320p" "$SRV"/logs/*.log || fail "GPU failure WARN, with the device hint"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the CPU (default-320p)" "$SRV"/logs/*.log || fail "fallback job not done on the CPU"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,4" ] || fail "CPU rerun output"
[ "$(sql "select profile_id from encoder_jobs where id='$J320'")" = default-320p ] || fail "fallback job: profile"
pass "GPU → CPU: a render device that cannot be opened is logged as WARN and the rest of the job runs on the CPU profile (done)"
# A finished job names the profile it ran with (Slice 4 report): queued as the CPU default,
# done on the GPU profile.
touch "$W/ffgpuok"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
rm -f "$W/ffgpuok"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu)" "$SRV"/logs/*.log || fail "stand-in GPU run"
grep -q "^${J320:0:8}  320p   $EF  .*  default-320p-gpu  " <<<"$(ms encoder status)" || { ms encoder status; fail "finished job: the profile it ran with"; }
# A format the card cannot decode: decoded on the CPU, still encoded on the GPU. The card
# is tried once per format while serve runs (one INFO line, a fixed limit, not a fault);
# a later job goes straight to CPU decoding (serval retest 5a74744, finding 1).
touch "$W/ffgpuok" "$W/ffnodecode"; rm -f "$W/ffhw.count"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu) in [0-9]* s; fell back: 2 decoded on the CPU$" "$SRV"/logs/*.log || fail "CPU decoding, GPU encoding"
said() { grep -h "INFO   encoder   the GPU cannot decode .* (PRIVATE/M4ROOT/CLIP/C000[12].MP4 in $EF: ffmpeg exit 1: Impossible to convert between the formats (stand-in ffmpeg: no GPU decode)); .* clips are decoded on the CPU, still scaled and encoded on the GPU, until serve restarts$" "$SRV"/logs/*.log | wc -l; }
tries=$(wc -l < "$W/ffhw.count"); n1=$(said)
[ "$n1" -ge 1 ] && [ "$n1" -le 2 ] && [ "$tries" = "$n1" ] || fail "GPU decode tried and said once per format (said $n1, tried $tries)"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
[ "$(wc -l < "$W/ffhw.count")" = "$tries" ] && [ "$(said)" = "$n1" ] || fail "a later job tried the GPU again on a format it cannot decode"
[ "$(grep -c "INFO   encoder   320p job ${J320:0:8} for $EF done: .* fell back: 2 decoded on the CPU$" "$SRV"/logs/*.log | awk -F: '{s+=$NF} END {print s}')" -ge 2 ] || fail "second job: CPU decoding"
rm -f "$W/ffnodecode"
# A clip the card cannot take at all: that clip on the CPU profile; the job keeps the GPU profile.
touch "$W/ffnoenc"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
rm -f "$W/ffnoenc" "$W/ffgpuok"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu) in [0-9]* s; fell back: 2 on the CPU profile default-320p$" "$SRV"/logs/*.log || fail "per-clip CPU profile"
grep -qF "WARN   encoder   320p job ${J320:0:8} for $EF: PRIVATE/M4ROOT/CLIP/C0001.MP4 failed on the GPU (ffmpeg exit 1: Error while opening encoder (stand-in ffmpeg: GPU run failed)); it runs on the CPU profile default-320p" "$SRV"/logs/*.log || fail "per-clip CPU WARN"
[ "$(sql "select profile_id from encoder_jobs where id='$J320'")" = default-320p-gpu ] || fail "per-clip fallback: the job keeps the GPU profile"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,4" ] || fail "per-clip CPU output"
pass "GPU decode first; a format the card cannot decode is decoded on the CPU (one WARN per format) and still encoded on the GPU; a clip the card cannot take at all runs alone on the CPU profile"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,4" ] || fail "CPU proxy restored"
pass "a finished job names the profile it ran with (GPU), and the CPU after a fallback"
touch "$W/ffslow"
ms encoder new "$EF" --profile hevc-hq --file PRIVATE/M4ROOT/CLIP/C0002.MP4 >/dev/null; JS=$(job_of "$EF" custom)
wait_job "$JS" running 10
grep -q "cancel requested (the running clip stops)" <<<"$(ms encoder cancel "${JS:0:8}")" || fail "cancel running"
t0=$(date +%s); wait_job "$JS" cancelled 10
[ $(( $(date +%s) - t0 )) -lt 8 ] || fail "cancel took too long"
[ -z "$(find "$SRV/custom_encode" -name '.*.partial')" ] || fail "cancelled clip left its temp file"
[ ! -e "$SRV/custom_encode/$EF/hevc-hq" ] || { find "$SRV/custom_encode/$EF/hevc-hq"; fail "cancelled job left empty folders"; }
[ -d "$SRV/custom_encode/$EF/default-320p" ] || fail "cleanup removed another job's output"
# Only the stand-in's own sleep (its whole command line), not any process that mentions
# it; the init process may take a moment to reap it.
for _ in $(seq 30); do pgrep -f '^sleep 30$' >/dev/null || break; sleep 0.1; done
pgrep -f '^sleep 30$' >/dev/null && { pgrep -af '^sleep 30$'; fail "the cancelled ffmpeg's process group is still running"; }
grep -q "INFO   encoder   custom job ${JS:0:8} for $EF cancelled (0 of 1 clip(s) done)" "$SRV"/logs/*.log || fail "cancel not logged"
rm -f "$W/ffslow"
pass "cancel a running job: ffmpeg (its whole process group) stopped within seconds, temp file and empty folders removed, logged"

kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/dri/renderD128|' "$SCFG/magvault.conf"
"$MV" --config "$SCFG" serve > "$W/serve3.log" 2>&1 &
SERVE_PID=$!
wait_serve
# serve's start-up line uses encoder status's wording, the reason on the same line (D6).
bl=$(ms encoder status | sed -n 's/^encoder  //p' | head -1)
[ -n "$bl" ] && grep -qF "INFO   encoder   encoder: $bl" "$SRV"/logs/*.log || { ms encoder status; grep "encoder: " "$SRV"/logs/*.log; fail "start-up backend line"; }
grep -qF "INFO   encoder   encoder: GPU · default-320p-gpu · /dev/null" "$SRV"/logs/*.log || fail "start-up line with the stand-in device"
grep -q "see the next line" "$SRV"/logs/*.log && fail "start-up line points to another line"
pass "serve's start-up line: the backend as encoder status shows it, reason included ($bl)"

# Server TUI: t opens the Encoder; + twice raises the same job although the queue re-sorts
# (hardware test 2026-12-03); p pauses and resumes; n starts an ad-hoc job.
ms encoder pause >/dev/null
ms encoder new "$EF" --profile default-320p --file PRIVATE/M4ROOT/CLIP/C0001.MP4 >/dev/null; JX=$(job_of "$EF" custom)
sleep 1.1
ms encoder new "$EF" --profile default-320p --file PRIVATE/M4ROOT/CLIP/C0002.MP4 >/dev/null; JY=$(job_of "$EF" custom)
cat > "$W/enc.script" <<TUI
wait t  Encoder
send t
wait Queue · PAUSED · depth 2
wait Rules: aspect kept, exact fps,
down
send +
wait for $EF: priority 1
send +
wait for $EF: priority 2
send p
wait encoder queue resumed
wait Queue · running
send p
wait encoder queue paused
send p
wait encoder queue resumed
send n
wait New job · 1 of 3 · mag
# Newest shoot date first: EncTest's 2-clip mag (the interlaced one is a day older).
wait ▶ $EF  EncTest  · 2 clip(s)
send \\r
wait New job · 2 of 3 · files
wait [x] whole mag (2 clip(s))
send \\r
wait New job · 3 of 3 · profile
# Profiles by file name: default-320p-gpu, default-320p, hevc-hq.
wait ▶ default-320p-gpu  (320p)
down
wait ▶ default-320p  (320p)
send \\r
wait Destination (fixed): custom_encode/$EF/default-320p/
send y
wait custom job
wait queued: 2 clip(s), profile default-320p
send e
wait Profile Editor  ·  encoder profiles
wait default-320p.enc
wait ✓ required fields present
send \\e
wait p  Profile Editor
wait m  Project manager
send q
exit 0
TUI
rm -f "$ENC/broken.enc"
python3 "$REPO/tests/tui_pty.py" "$W/enc.script" -- "$MV" --config "$SCFG" ui > "$W/enc.out" 2>&1 || { cat "$W/enc.out"; fail "Encoder TUI"; }
[ "$(sql "select priority from encoder_jobs where id='$JY'")|$(sql "select priority from encoder_jobs where id='$JX'")" = "2|0" ] || fail "TUI: the second + changed another job"
JT=$(job_of "$EF" custom); wait_job "$JT" done; wait_job "$JX" done; wait_job "$JY" done
[ "$(sql "select clips_total, requested_by from encoder_jobs where id='$JT'")" = "2|$ME" ] || fail "TUI job"
grep -q "INFO   encoder   encoder-pause by $ME: encoder queue paused" "$SRV"/logs/*.log || fail "TUI pause not logged"
pass "Encoder TUI: t opens the queue; + + raises the same job across the re-sort; p pause / resume; n mag → files → profile → custom job through serve; e opens the encoder profiles"
else
  echo "   (ffmpeg / ffprobe not installed: Encoder section not run)"
  ms encoder resume >/dev/null
fi

echo "== serve --once commits an upload queued while serve is down"
# A client waits for a live committer before it uploads, so the upload is queued here the
# way the gate queues it (files in the client's spool folder, then \`commit\`).
kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
out=$(mc ingest "$CARD" "${ING[@]}" --force --no-sync 2>&1) || { echo "$out"; fail "--once: staged ingest"; }
FO=$(awk '/^ingested /{print $2}' <<<"$out"); [ -n "$FO" ] && [ -d "$CLI/staging/$FO" ] || { echo "$out"; fail "--once: mag not staged"; }
SPOOL="$SRV/mags/.incoming/.clients"; RES="$SRV/mags/.incoming/.results"
gate1() { SSH_ORIGINAL_COMMAND="$1" "$MV" gate --spool "$SPOOL" --results "$RES" --client dit-a; }
mkdir -p "$SPOOL/dit-a/$FO" && cp -a "$CLI/staging/$FO/." "$SPOOL/dit-a/$FO/"
[ "$(gate1 "commit $FO")" = queued ] || fail "--once: gate did not queue the commit"
[ "$(gate1 "status $FO" | head -1)" = queued ] || fail "--once: not queued before the pass"
# Log retention on startup (PLAN.md "Logs module"): a day file older than 30 days goes.
echo "2020-01-01T00:00:00Z  INFO   system    old" > "$SRV/logs/2020-01-01.log"
"$MV" --config "$SCFG" serve --once > "$W/once.out" 2>&1 || { cat "$W/once.out"; fail "serve --once"; }
[ ! -e "$SRV/logs/2020-01-01.log" ] || fail "--once: a day log older than 30 days was kept"
[ -n "$(ls "$SRV"/logs/"$(date -u +%F)".log 2>/dev/null)" ] || fail "--once: today's log is gone"
grep -q "INFO   system    log retention: removed 1 day file(s) older than 30 days; oldest date kept " "$SRV"/logs/*.log || fail "--once: retention not logged"
[ -d "$SRV/mags/$FO" ] && [ ! -e "$SPOOL/dit-a/.$FO.ready" ] || { cat "$W/once.out"; fail "serve --once did not commit the queued upload"; }
grep -q "INFO   ingest    Mag $FO committed from client dit-a" "$SRV"/logs/*.log || fail "--once: commit not logged"
st=$(gate1 "status $FO")
[ "$(sed -n 1p <<<"$st")" = committed ] && grep -q "^serve down: stopped at " <<<"$(sed -n 2p <<<"$st")" || { echo "$st"; fail "--once: result, and the heartbeat left as stopped"; }
pass "serve --once: one pass commits an upload queued while serve was down, then exits (heartbeat: stopped); an old day log is removed on startup, today's kept"
"$MV" --config "$SCFG" serve > "$W/serve4.log" 2>&1 &
SERVE_PID=$!
wait_serve
mc sync > "$W/s-once.out" 2>&1 || { cat "$W/s-once.out"; fail "--once: client sync afterwards"; }
grep -q "synced    $FO" "$W/s-once.out" || { cat "$W/s-once.out"; fail "--once: the client did not record the mag as synced"; }
pass "the client then records the mag as synced (serve answers 'already committed')"

# ---------------------------------------------------------------------------------------
if [ "$(id -u)" = 0 ] && command -v losetup >/dev/null && command -v mkfs.ext4 >/dev/null && losetup -f >/dev/null 2>&1; then
  echo "== root: Prepare and Clean on loop devices (real ext4 field set)"
  mkdir -p /etc/magvault
  [ -e /etc/magvault/allow-loop-devices ] || { touch /etc/magvault/allow-loop-devices; MADE_ALLOW=1; }
  for m in $MEDIA/FIELD-L_M $MEDIA/FIELD-L_S $MEDIA/FIELD-T_M $MEDIA/FIELD-T_S $MEDIA/FIELD-X_M; do [ -e "$m" ] && fail "$m already exists; remove it first"; done
  truncate -s 64M "$W/m64.img"; truncate -s 96M "$W/s96.img"; truncate -s 48M "$W/s48.img"
  L64=$(losetup -f --show "$W/m64.img"); L96=$(losetup -f --show "$W/s96.img"); L48=$(losetup -f --show "$W/s48.img")
  LOOPS="$L64 $L96 $L48"
  mc usb prepare-master --device "$L64" --label FIELD-L --yes > "$W/p1.out" 2>&1 || { cat "$W/p1.out"; fail "prepare master"; }
  grep -q "Mount the smaller drive first and prepare it as master." "$W/p1.out" || fail "smaller-first warning"
  MM=$MEDIA/FIELD-L_M
  mountpoint -q "$MM" && grep -q "^role: master" "$MM/magvault-backup.txt" && grep -q "^set_size: 67108864$" "$MM/magvault-backup.txt" || fail "master prepared"
  [ "$(findmnt -n -o FSTYPE "$MM")" = ext4 ] || fail "master is not ext4"
  pass "master: ext4, mounted at $MM, set size 64 MiB"
  st=$(mc usb status)
  grep -q "USB set FIELD-L  ·  master only  ·  67.1 MB  ·  NOT USABLE: slave not prepared (or not connected)  ·  0 mag(s)" <<<"$st" \
    && grep -q "prepare the slave" <<<"$st" || { echo "$st"; fail "half-prepared set status"; }
  pass "a master without its slave is 'master only · slave not prepared', not 'master + slave'"
  expect_fail "smaller slave refused" "smaller slave is refused" mc usb prepare-slave --device "$L48" --yes
  [ ! -e $MEDIA/FIELD-L_S ] || fail "something was prepared on the smaller slave"
  # The helper never formats an unmounted ext4 drive whose label looks like a set drive,
  # even one Magvault itself would not accept as a set label, and it judges the label on
  # the drive, not udev's records (Wave 1 retests of 1164b02 and ade3657). udev is paused
  # so its records are stale for the whole check; the loop device is reused on purpose.
  if command -v udevadm >/dev/null && udevadm control --stop-exec-queue 2>/dev/null; then UDEV_PAUSED=1; fi
  for lab in W1TEST_M -W1TEST_M FIELD-A_S; do
    mkfs.ext4 -q -F -L "$lab" "$L48" || fail "mkfs $lab"
    expect_fail "unmounted set-like drive $lab not formatted" "field set drive ($lab) that is not mounted" \
      "$HELPER" usb-format "$L48" FIELD-X_M 8192
    [ "$(blkid -p -o value -s LABEL "$L48")" = "$lab" ] || fail "drive $lab was changed"
  done
  wipefs -q -a "$L48"
  mx=$("$HELPER" usb-format "$L48" FIELD-X_M 8192 2>&1) || { echo "$mx"; fail "blank reused drive not formatted"; }
  [ "$mx" = "$MEDIA/FIELD-X_M" ] && mountpoint -q "$mx" || { echo "$mx"; fail "blank drive not mounted at $MEDIA/FIELD-X_M"; }
  [ "$(blkid -p -o value -s LABEL "$L48")" = FIELD-X_M ] || fail "blank drive label"
  umount "$mx" && rmdir "$mx" || fail "unmount $mx"
  wipefs -q -a "$L48"
  if [ -n "${UDEV_PAUSED:-}" ]; then
    udevadm control --start-exec-queue; UDEV_PAUSED=
    pass "a reused blank drive formats while udev still records its old set-like label"
  else
    pass "a reused blank drive formats (no udev here: the stale-label case is not exercised)"
  fi
  mc usb prepare-slave --device "$L96" --yes > "$W/p2.out" 2>&1 || { cat "$W/p2.out"; fail "prepare slave"; }
  grep -q "Will use 67.1 MB to match master. Rest unused." "$W/p2.out" || { cat "$W/p2.out"; fail "limit message"; }
  MS=$MEDIA/FIELD-L_S
  [ "$(df -B1 --output=size "$MM" | tail -1)" = "$(df -B1 --output=size "$MS" | tail -1)" ] || fail "slave filesystem not limited to the master size"
  grep -q "^role: slave" "$MS/magvault-backup.txt" || fail "slave file"
  [ "$(grep ^set_id "$MM/magvault-backup.txt")" = "$(grep ^set_id "$MS/magvault-backup.txt")" ] || fail "set ids differ"
  pass "larger slave limited to the master size (same filesystem size), same set id"
  mc ingest "$CARD" "${ING[@]}" --via set --set FIELD-L --no-sync > "$W/i8.out" 2>/dev/null || fail "ingest to loop set"
  F8=$(awk '/^ingested /{print $2}' "$W/i8.out")
  [ ! -e "$MM/.incoming" ] && [ ! -e "$MS/.incoming" ] || { ls -la "$MM" "$MS"; fail "ingest left an incoming/ folder on the set"; }
  expect_fail "Prepare blocked while pending (Magvault)" "Prepare is blocked" mc usb prepare-master --device "$L64" --label FIELD-X --yes
  expect_fail "Prepare blocked while pending (helper)" "pending server sync" "$HELPER" usb-format "$L64" FIELD-X_M 16384
  expect_fail "Clean refused while pending" "pending server sync" mc usb clean --set FIELD-L --yes
  grep -q "WARN   fieldset  Prepare of $L64 refused: FIELD-L (master) holds 1 mag(s) pending server sync" "$CLI"/logs/*.log \
    && grep -q "WARN   fieldset  Clean of FIELD-L refused: 1 mag(s) on FIELD-L are pending server sync" "$CLI"/logs/*.log || fail "client-side refusals not logged"
  pass "client-side Prepare and Clean refusals are logged as WARN (Wave 1 retest)"
  mc sync --set FIELD-L > "$W/s4.out" 2>&1 || { cat "$W/s4.out"; fail "sync loop set"; }
  grep -q "^$F8 | synced | " "$MM/magvault-backup.txt" && grep -q "^$F8 | synced | " "$MS/magvault-backup.txt" || fail "not synced"
  id_before=$(grep ^set_id "$MM/magvault-backup.txt")
  mkdir "$MM/.incoming" "$MS/.incoming"   # left empty by an ingest before this fix
  mc usb clean --set FIELD-L --yes > "$W/c1.out" 2>&1 || { cat "$W/c1.out"; fail "clean"; }
  [ ! -e "$MM/$F8" ] && [ ! -e "$MS/$F8" ] || fail "mag folders not deleted"
  [ ! -e "$MM/.incoming" ] && [ ! -e "$MS/.incoming" ] || fail "Clean left an empty incoming/ folder"
  for r in "$MM" "$MS"; do
    [ "$(grep ^set_id "$r/magvault-backup.txt")" = "$id_before" ] || fail "set id changed"
    grep -q "^set_size: 67108864$" "$r/magvault-backup.txt" || fail "size limit lost"
    [ -z "$(grep -v '^#' "$r/magvault-backup.txt" | grep '|' || true)" ] || fail "mag list not empty"
  done
  grep -q "^role: master" "$MM/magvault-backup.txt" && grep -q "^role: slave" "$MS/magvault-backup.txt" || fail "roles lost"
  grep -q "USB set FIELD-L  ·  master + slave  ·  67.1 MB  ·  valid  ·  0 mag(s)" <<<"$(mc usb status)" || fail "set not valid and empty after clean"
  grep -q "INFO   fieldset  Field set FIELD-L cleaned: 1 mag(s) removed" "$CLI"/logs/*.log || fail "clean not logged"
  pass "clean: mags removed from both drives; set id, size, roles kept; set valid and empty; logged"
  mc ingest "$CARD" "${ING[@]}" --via set --set FIELD-L --no-sync >/dev/null 2>&1 || fail "set not reusable after clean"
  pass "cleaned set takes new mags without re-prepare"

  echo "== root: the TUI drives Prepare and Clean (same functions as the CLI; root needs no sudo prompt)"
  cat > "$W/tui3.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
send \\t\\t\\t\\t
down
down
send c
wait Clean is not offered
wait pending server sync
send x
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui3.script" -- "$MV" --config "$CCFG" ui > "$W/tui3.out" 2>&1 || { cat "$W/tui3.out"; fail "TUI clean refused while pending"; }
  pass "TUI: Clean not offered while a mag is pending"
  mc sync --set FIELD-L > /dev/null 2>&1 || fail "sync before TUI clean"
  cat > "$W/tui4.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
send \\t\\t\\t\\t
down
down
wait [ c Clean ]
send c
wait All mags on FIELD-L are on the server. Wipe master and slave?
send \\r
wait Clean FIELD-L: FIELD-L cleaned; set still valid and empty
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui4.script" -- "$MV" --config "$CCFG" ui > "$W/tui4.out" 2>&1 || { cat "$W/tui4.out"; fail "TUI clean"; }
  [ -z "$(ls "$MM" | grep -E '^[0-9]{8}_')" ] && [ -z "$(ls "$MS" | grep -E '^[0-9]{8}_')" ] || fail "TUI clean left mag folders"
  grep -q "^set_id" "$MM/magvault-backup.txt" || fail "TUI clean removed the set file"
  pass "TUI: Clean offered once synced; popup, Enter, mags removed, set kept"
  truncate -s 64M "$W/t64.img"; truncate -s 96M "$W/t96.img"
  # Device names that are prefixes of each other (/dev/loopN, /dev/loopN0) when they are free:
  # the bot must pick drives by whole device name, not by a substring or screen position
  # (hardware test 2026-12-02: on elever "/dev/loop1" matched the /dev/loop1x row).
  LT64=; LT96=
  for n in 1 2 3 4 5 6 7 8 9; do
    losetup "/dev/loop$n" >/dev/null 2>&1 || losetup "/dev/loop${n}0" >/dev/null 2>&1 && continue
    LT64=$(losetup --show "/dev/loop$n" "$W/t64.img" 2>/dev/null) || { LT64=; continue; }
    LT96=$(losetup --show "/dev/loop${n}0" "$W/t96.img" 2>/dev/null) && break
    losetup -d "$LT64"; LT64=; LT96=
  done
  [ -n "$LT64" ] || { LT64=$(losetup -f --show "$W/t64.img"); LT96=$(losetup -f --show "$W/t96.img"); }
  LOOPS="$LOOPS $LT64 $LT96"
  echo "   (TUI Prepare drives: master $LT64, slave $LT96)"
  cat > "$W/tui5.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
send \\t\\t\\t\\t
send o
wait Mount the smaller drive first and prepare it as master.
# d: device names (hidden by default) so the bot can find its loop device.
send d
seek $LT64
send \\r
waitwith WILL BE DESTROYED. | $LT64
send e
send \\x7f\\x7f\\x7f\\x7f\\x7f\\x7f\\x7fFIELD-T\\r
wait label FIELD-T
send \\r
wait step 2 of 2 · slave of FIELD-T
seek $LT96
wait Will use 67.1 MB to match master. Rest unused.
send \\r
waitwith WILL BE DESTROYED. | $LT96
# Esc on the slave confirmation: back to the list, logged, nothing written; then confirm.
send \\e
wait Will use 67.1 MB to match master. Rest unused.
send \\r
waitwith WILL BE DESTROYED. | $LT96
send \\r
wait slave of FIELD-T ready; set complete
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui5.script" -- "$MV" --config "$CCFG" ui > "$W/tui5.out" 2>&1 || { cat "$W/tui5.out"; fail "TUI prepare"; }
  for r in M S; do
    mountpoint -q "$MEDIA/FIELD-T_$r" && [ "$(findmnt -n -o FSTYPE "$MEDIA/FIELD-T_$r")" = ext4 ] || fail "TUI prepare: FIELD-T_$r"
  done
  [ "$(df -B1 --output=size "$MEDIA/FIELD-T_M" | tail -1)" = "$(df -B1 --output=size "$MEDIA/FIELD-T_S" | tail -1)" ] || fail "TUI slave not limited"
  grep -q "INFO   usb       prepare slave of FIELD-T cancelled at the confirmation; master already prepared, slave not written" "$CLI"/logs/*.log || fail "slave-step Esc not logged"
  grep -q "USB set FIELD-T  ·  master + slave  ·  67.1 MB  ·  valid" <<<"$(mc usb status)" || fail "TUI-prepared set not valid"
  pass "TUI: Prepare popup → master (label edited) → slave (larger, limited) through the same Prepare code"
else
  echo "== root section skipped (needs root, losetup, mkfs.ext4): Prepare/Clean on real drives not run"
fi

echo
echo "ALL PHASE 1 E2E CHECKS PASSED"
