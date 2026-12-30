# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# The client TUI, offline ingest and sync, the committer down, bad copies, the gate's refusals.

echo "== TUI (a bot at the keyboard in a pseudo-terminal): dashboard → Ingest → pull → back"
cat > "$W/tui1.script" <<'TUI'
wait Modules
wait ● server ready
send i
wait Detected
wait A7SIII_128
# This card was dumped before, so it is not picked by itself: Enter picks it, and it is read.
send \r
wait Shoot date   20 Nov 2026
wait Frame rate   25 fps
send nTuiTest
wait New temp project (T)
wait 25 fps, from this card
send \r
wait Project    TuiTest (T)
wait Temp · local · e edit · x delete
# Where it was shot (D37): Details (three panes right of Detected), the Location row,
# from the synced list.
right
right
right
wait ╔═ Details
seek Place
send \r
wait Type a name:
send \r
wait Place      E2E-Field
wait folder 20
send p
# The card was dumped here before: the TUI asks; Enter pulls again as a new mag.
wait Already dumped: ingested here
send \r
# The copy runs inside the TUI: progress bar with bytes and percent, no raw terminal.
wait Ingesting
wait %)
wait Enter pick   ←→ pane   n new project
send l
wait Pull A7SIII_128: ingested mag
send x
send \e
wait Modules
send q
exit 0
TUI
FAKE_RSYNC_FILE_DELAY=0.6 python3 "$REPO/tests/tui_pty.py" "$W/tui1.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/tui1.out" 2>&1 || { cat "$W/tui1.out"; fail "TUI pull"; }
TF=$(sql "select m.folder from mags m join mag_projects l on l.mag_id=m.id and l.removed_at is null join projects p on p.id=l.project_id where p.name='TuiTest'")
[ -n "$TF" ] && [ -d "$SRV/mags/$TF" ] && [ -d "$CLI/staging/$TF" ] || fail "TUI pull did not commit through the client ingest path"
grep -q "Mag $TF committed on the server" "$CLI"/logs/*.log || fail "TUI pull not in the client log"
grep -q "re-ingest of an already dumped card (earlier mag .*): forced (--force, or confirmed in the TUI)" "$CLI"/logs/*.log || fail "TUI re-pull not logged"
[ "$(sql "select kind, requirements from projects where name='TuiTest'")" = "temp|fps=25" ] || fail "TUI temp project on the server"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$TF'")" = 1 ] || fail "TUI temp mag without its 320p job (D5)"
pass "TUI: card picked with Enter, card summary (no file list), n new temp project (its frame rate from the card), already dumped asked, p pulls inside the TUI with a progress bar (committed as temp with its 320p job, staging kept), Esc, q"
cat > "$W/tui2.script" <<'TUI'
wait Modules
send i
wait Detected
f1
wait Help · Ingest
send x
right
right
right
right
wait ║▶ → Local staging
send o
wait Mount the smaller drive first and prepare it as the first drive.
send \e
wait Targets
send p
wait Pull needs:
send x
send \e
wait Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/tui2.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/tui2.out" 2>&1 || { cat "$W/tui2.out"; fail "TUI prepare popup"; }
pass "TUI: F1 help, → moves to Targets, Prepare popup opens with the smaller-first warning, Esc closes it; Pull refuses without a card"

echo "== the window is closed during a copy: it stops as an abort does, nothing half copied stays"
# The test double of rsync is slow on purpose: the window closes with half the card copied.
before=$(sql "select count(*) from mags"; ls "$CLI/staging")
cat > "$W/close.script" <<'TUI'
wait Modules
send i
wait A7SIII_128
send \r
wait Frame rate   25 fps
right
right
wait ╔═ Project
send \r
seek TuiTest
send \r
wait Project    TuiTest (T)
right
wait ╔═ Details
seek Place
send \r
wait Type a name:
send \r
wait Place      E2E-Field
send p
wait Already dumped: ingested here
send \r
wait Ingesting
wait %)
close
exit 0
TUI
PATH="$REPO/tests/fake-bin:$PATH" FAKE_RSYNC_FILE_DELAY=4 python3 "$REPO/tests/tui_pty.py" "$W/close.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/close.out" 2>&1 || { cat "$W/close.out"; fail "TUI closed during a copy"; }
[ "$before" = "$(sql "select count(*) from mags"; ls "$CLI/staging")" ] || fail "a closed window left a mag"
[ -z "$(ls "$CLI/staging/.incoming")" ] || { ls "$CLI/staging/.incoming"; fail "a closed window left a half copy"; }
grep -q 'WARN   system    the window was closed during "Pull A7SIII_128"; it is stopped first' "$CLI"/logs/*.log || fail "the closed window is not in the log"
printf 'wait copying\nsleep 1\nclose\nexit 1\n' > "$W/close1.script"
PATH="$REPO/tests/fake-bin:$PATH" FAKE_RSYNC_FILE_DELAY=4 python3 "$REPO/tests/tui_pty.py" "$W/close1.script" -- "$MV" --config "$CCFG" ingest "$CARD" "${ING[@]}" --force > "$W/close1.out" 2>&1 || { cat "$W/close1.out"; fail "a command's window closed during a copy"; }
[ "$before" = "$(sql "select count(*) from mags"; ls "$CLI/staging")" ] && [ -z "$(ls "$CLI/staging/.incoming")" ] || fail "a closed window of a command left something"
grep -q "interrupted by operator (window closed)" "$CLI"/logs/*.log || fail "a command's closed window is not in the log"
printf 'wait Modules\nclose\nexit 0\n' > "$W/close2.script"
for c in "$CCFG" "$SCFG"; do
  python3 "$REPO/tests/tui_pty.py" "$W/close2.script" -- "$MV" --config "$c" ui > "$W/close2.out" 2>&1 || { cat "$W/close2.out"; fail "TUI closed on the dashboard ($c)"; }
done
pass "the window closed: a copy stops and is cleaned away, both TUIs end by themselves"

# The splash: the key that ends it does nothing else (`q` on the dashboard would quit).
cat > "$W/splash.script" <<'TUI'
wait Archive Media Vault
send q
wait Modules
send q
exit 0
TUI
MAGVAULT_NO_SPLASH="" python3 "$REPO/tests/tui_pty.py" "$W/splash.script" -- "$MV" --config "$CCFG" ui --scan-root "$ONE" > "$W/splash.out" 2>&1 || { cat "$W/splash.out"; fail "TUI splash"; }
pass "TUI: it opens with the splash, and a key ends it without doing anything else"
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
grep -q "^stopped " "$SRV/event_folder/answers/serve.alive" || fail "serve did not record its stop in the heartbeat"
sed -i 's/^committer_wait:.*/committer_wait: 3/' "$CCFG/magvault.conf"
grep -qx "serve down: stopped at .*" <<<"$(SSH_ORIGINAL_COMMAND=ping "$MV" gate --spool "$SRV/mags/.incoming/.clients" --results "$SRV/event_folder/answers" --client dit-a | sed -n 2p)" || fail "gate ping does not report the committer"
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
wait ◐ server not taking mags
wait They wait here, safely. Tell the admin.
send i
wait Server          not taking mags right now: the mag waits here
send \e
wait Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/tui6.script" -- "$MV" --config "$CCFG" ui --scan-root "$W/mounts-none" > "$W/tui6.out" 2>&1 || { cat "$W/tui6.out"; fail "TUI committer down"; }
pass "TUI dashboard and Ingest say that the server is not taking mags (never 'reachable')"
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
[ "$(gate "commit $F4")" = queued ] || fail "commit not queued"
for _ in $(seq 1 50); do st=$(gate "status $F4"); [[ "$st" == error* ]] && break; sleep 0.2; done
[[ "$st" == "error: A file did not copy the same everywhere"* ]] || fail "server status: $st"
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
