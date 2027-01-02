# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# serve --once commits an upload queued while serve was down; log retention.

echo "== serve --once commits an upload queued while serve is down"
# A client waits for a live committer before it uploads, so the upload is queued here the
# way the gate queues it (files in the client's spool folder, then \`commit\`).
kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
out=$(mc ingest "$CARD" "${ING[@]}" --force --no-sync 2>&1) || { echo "$out"; fail "--once: staged ingest"; }
FO=$(awk '/^ingested /{print $2}' <<<"$out"); [ -n "$FO" ] && [ -d "$CLI/staging/$FO" ] || { echo "$out"; fail "--once: mag not staged"; }
SPOOL="$SRV/mags/.incoming/.clients"; RES="$SRV/event_folder/answers"
mkdir -p "$SPOOL/dit-a/$FO" && cp -a "$CLI/staging/$FO/." "$SPOOL/dit-a/$FO/"
# A name the client made up: serve goes by the account the request is of (PLAN.md D83).
sed -i 's/^ingested_at:/taken_in_by: Somebody Else\ntaken_in_on: elsewhere\n&/' "$SPOOL/dit-a/$FO/magcard.txt"
[ "$(gate "commit $FO")" = queued ] || fail "--once: gate did not queue the commit"
[ "$(gate "status $FO" | head -1)" = queued ] || fail "--once: not queued before the pass"
WHO="on dit-a"
if [ "$(id -u)" = 0 ]; then
  printf 'format: magvault-users/1\nmg_sipho_ncube | 40001 | person | - | active | 2026-12-29 | Sipho Ncube\n' > "$SCFG/users.txt"
  chown 40001 "$SPOOL/dit-a/.$FO.ready"
  WHO="by Sipho Ncube on dit-a"
fi
# Log retention on startup (PLAN.md "Logs module"): a day file older than 30 days goes.
echo "2020-01-01T00:00:00Z  INFO   system    old" > "$SRV/logs/2020-01-01.log"
"$MV" --config "$SCFG" serve --once > "$W/once.out" 2>&1 || { cat "$W/once.out"; fail "serve --once"; }
[ ! -e "$SRV/logs/2020-01-01.log" ] || fail "--once: a day log older than 30 days was kept"
[ -n "$(ls "$SRV"/logs/"$(date -u +%F)".log 2>/dev/null)" ] || fail "--once: today's log is gone"
grep -q "INFO   system    log retention: removed 1 day file older than 30 days; oldest date kept " "$SRV"/logs/*.log || fail "--once: retention not logged"
[ -d "$SRV/mags/$FO" ] && [ ! -e "$SPOOL/dit-a/.$FO.ready" ] || { cat "$W/once.out"; fail "serve --once did not commit the queued upload"; }
grep -q "INFO   ingest    Mag $FO taken in $WHO · " "$SRV"/logs/*.log || fail "--once: commit not logged"
said=$(sed -n 's/^taken_in_\(by\|on\): *//p' "$SRV/mags/$FO/magcard.txt" | paste -sd'|')
[ "$said" = "$(sql "select taken_in_by || '|' || taken_in_on from mags where folder='$FO'")" ] || { echo "$said"; fail "--once: card and database name who"; }
case "$WHO" in on*) want="|dit-a" ;; *) want="Sipho Ncube|dit-a" ;; esac
[ "$said" = "$want" ] || { echo "$said"; fail "--once: who the server says it was, not the client"; }
grep -rqx "taken_in_on: dit-a" "$SRV/event_folder/events" || fail "--once: the event names the computer"
rm -f "$SCFG/users.txt"
pass "a mag's record names the account it arrived under, not what the client wrote (card, database, event, log)"
st=$(gate "status $FO")
[ "$(sed -n 1p <<<"$st")" = committed ] && grep -q "^serve down: stopped at " <<<"$(sed -n 2p <<<"$st")" || { echo "$st"; fail "--once: result, and the heartbeat left as stopped"; }
pass "serve --once: one pass commits an upload queued while serve was down, then exits (heartbeat: stopped); an old day log is removed on startup, today's kept"
# The catalogue for other programs (PLAN.md D36), read as another program reads it.
python3 - "$SRV" "$FO" <<'PY' || fail "--once: the catalogue"
import os, sqlite3, stat, sys
srv, folder = sys.argv[1:]
share = dict(l.rstrip("\n").split(": ", 1) for l in open(f"{srv}/event_folder/readers/share.txt"))
assert share["format"] == "magvault-share/1", share
c = sqlite3.connect(f"file:{share['catalogue']}?mode=ro&immutable=1", uri=True)
assert stat.S_IMODE(os.stat(share["catalogue"]).st_mode) == 0o640
uuid, state, count = c.execute("SELECT uuid, state, file_count FROM mags WHERE folder = ?", (folder,)).fetchone()
files = c.execute("SELECT path, size FROM files WHERE mag_uuid = ?", (uuid,)).fetchall()
assert state == "online" and len(files) == count > 0, (state, len(files), count)
for path, size in files:
    assert os.path.getsize(f"{share['mags']}/{folder}/{path}") == size, path
PY
pass "the catalogue lists the committed mag; every file it names is there with its size"
"$MV" --config "$SCFG" serve > "$W/serve4.log" 2>&1 &
SERVE_PID=$!
wait_serve
mc sync > "$W/s-once.out" 2>&1 || { cat "$W/s-once.out"; fail "--once: client sync afterwards"; }
grep -q "synced    $FO" "$W/s-once.out" || { cat "$W/s-once.out"; fail "--once: the client did not record the mag as synced"; }
pass "the client then records the mag as synced (serve answers 'already committed')"

# ---------------------------------------------------------------------------------------
