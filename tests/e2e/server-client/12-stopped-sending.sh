# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# A mag that is whole on the client, and the window closed while it is sent.

echo "== the window is closed while a mag is sent: it stays here, and goes with the next"
SC="$W/sending/A7SIII_SEND"; mkdir -p "$(dirname "$SC")"; cp -a "$CARD" "$SC"
head -c 70000 /dev/urandom > "$SC/only-on-this-card.bin"
known=$(sql "select count(*) from mags")
printf 'wait → %s\nsleep 1\nclose\nexit 0\n' "$SRV" > "$W/close3.script"
PATH="$REPO/tests/fake-bin:$PATH" FAKE_RSYNC_FILE_DELAY=2 python3 "$REPO/tests/tui_pty.py" "$W/close3.script" -- "$MV" --config "$CCFG" ingest "$SC" "${ING[@]}" > "$W/close3.out" 2>&1 || { cat "$W/close3.out"; fail "closed while sending"; }
SF=$(sed -n 's/.*Mag \([^ ]*\) is safe on this computer; sending it was stopped.*/\1/p' "$CLI"/logs/*.log | tail -1)
[ -n "$SF" ] && [ -d "$CLI/staging/$SF" ] || { tail -20 "$CLI"/logs/*.log; fail "the mag is not kept here"; }
[ "$(sql "select count(*) from mags")" = "$known" ] || fail "half a mag is on the server"
"$MV" --config "$CCFG" sync > "$W/close3-sync.out" 2>&1 || { cat "$W/close3-sync.out"; fail "sync after it"; }
[ "$(sql "select count(*) from mags where folder='$SF'")" = 1 ] || { cat "$W/close3-sync.out"; fail "the next sync did not send $SF"; }
pass "closed while sending: the mag stays on the client, whole, and the next sync sends it"
