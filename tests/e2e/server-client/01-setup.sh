# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# The server and client installs, serve running, real projects; the help.

echo "== setup: server, client (local test transport), serve"
mkclip() { if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -y -f lavfi -i testsrc=size=320x180:rate=25 -f lavfi -i sine=frequency=440:sample_rate=48000 -ac 2 -t 1 \
      -c:v libx264 -c:a aac -metadata creation_time=2026-11-20T10:00:00Z -f mov "$1"
  else head -c 300000 /dev/urandom > "$1"; fi; }
sql() { python3 -I -c "import sqlite3,sys; print('\n'.join('|'.join(map(str,r)) for r in sqlite3.connect(sys.argv[1]).execute(sys.argv[2])))" "$SRV/db/magvault.sqlite" "$1"; }
SCFG="$W/server"; SRV="$W/srv"
"$MV" --config "$SCFG" init --root "$SRV" >/dev/null
# The locations list a mag folder name takes its location from (D37).
printf 'format: magvault-locations/1\nE2E-Field | in use | 2026-12-21T00:00:00Z | e2e\n' > "$SCFG/locations.txt"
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
# Conditions serve's next pass makes true, for wait_for (tests/lib.sh).
# The first line of a magcard's `# projects` section (uuid | name | number | display name),
# and its uuid and name (magvault-magcard/2, PLAN.md D3).
card_project() { awk '/^# projects$/{p=1;next} p&&/^# /{next} p&&/^$/{exit} p{print;exit}' "$1"; }
card_puuid() { card_project "$1" | awk -F' [|] ' '{print $1}'; }
card_pname() { card_project "$1" | awk -F' [|] ' '{print $2}'; }
server_log_has() { grep -q "$1" "$SRV"/logs/*.log; }
client_lists() { mc projects | grep -q "$1"; }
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
# One line per command, so it grows with the modules (PLAN.md "Help"): short is under 50,
# a terminal's height.
[ "$(wc -l <<<"$top")" -lt 50 ] || fail "--help is long ($(wc -l <<<"$top") lines)"
pass "magvault --help: commands only, grouped, no flag lists"
ih=$("$MV" ingest --help)
grep -q "^magvault ingest — " <<<"$ih" && grep -q -- "--camera" <<<"$ih" && grep -q -- "--via" <<<"$ih" && grep -q "^EXAMPLE" <<<"$ih" || { echo "$ih"; fail "ingest --help"; }
grep -qE -- "--(device|spool|verify-hashes|once|label)" <<<"$ih" && { echo "$ih"; fail "ingest --help shows other commands' flags"; }
[ "$("$MV" help ingest)" = "$ih" ] || fail "help ingest differs from ingest --help"
grep -q "^magvault usb — " <<<"$("$MV" usb clean --help)" || fail "usb clean --help"
expect_fail "help for an unknown command refused" "unknown command \"bogus\"" "$MV" help bogus
pass "ingest --help: ingest flags only; help <command> is the same; every command has help"
