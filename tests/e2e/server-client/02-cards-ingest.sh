# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# Card discovery, server and client ingest, FX6 sidecars, a card dumped twice, the keyboard bot.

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
[ "$(grep -c "^ *[0-9]  " <<<"$out")" = 3 ] && [ "$(grep -c "    dump: not dumped$" <<<"$out")" = 3 ] || { echo "$out"; fail "expected 3 cards, each not dumped"; }
pass "Sony, Canon XF and generic DCIM detected with camera guess; non-card folder ignored"
expect_fail "several cards and --yes: operator must pick" "pass the path" mc ingest --location E2E-Field --scan-root "$MNT" --project Field --yes </dev/null

echo "== ingest --yes: camera guess, card pick without a terminal"
Y1="$W/yes1"; mkdir -p "$Y1/VG20/MP_ROOT/100PNV01" "$Y1/VG20/PRIVATE/AVCHD/BDMV/STREAM" "$Y1/VG20/AVF_INFO"
# NEX-VG20 reference layout: MPEG-2 with the model in MVI_DATA; a leftover FDR-AX53 profile in AVF_INFO is ignored.
printf '\x00\x00\x01\xbaMVI_DATA SONY\x00\x00NEX-VG20E\x00HDR-000010G\x00' > "$Y1/VG20/MP_ROOT/100PNV01/M2U00001.MPG"
printf '<MediaProfile><System systemKind="FDR-AX53"/></MediaProfile>' > "$Y1/VG20/AVF_INFO/AVIN0001.INT"
out=$(ms ingest --location E2E-Field --scan-root "$Y1" --project YesTest --shoot-date 2026-11-20 --yes </dev/null 2>&1) || { echo "$out"; fail "--yes, no path, no TTY, one card"; }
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
  ms ingest --location E2E-Field --scan-root "$Y1" --project YesTest --shoot-date 2026-11-20 --yes </dev/null
expect_fail "--yes, no camera guess and no --camera: refused, says what is missing" "camera missing: no camera profile matches this card (layout: Generic DCIM); pass --camera" \
  ms ingest --location E2E-Field "$Y1/NOCAM" --project YesTest --shoot-date 2026-11-20 --yes </dev/null
Y2="$W/yes2"; mkdir -p "$Y2"; cp -a "$Y1/VG20" "$Y2/"
expect_fail "no path, no TTY, one card, no --yes: refused" "no terminal to confirm the card; re-run with --yes" \
  ms ingest --location E2E-Field --scan-root "$Y2" --project YesTest --shoot-date 2026-11-20 </dev/null
mkdir -p "$W/mounts-empty"
expect_fail "no card at all: refused" "no camera card detected in $W/mounts-empty" ms ingest --location E2E-Field --scan-root "$W/mounts-empty" --project YesTest --yes </dev/null

ING=(--location E2E-Field --project Field --camera sony-a7siii --shoot-date 2026-11-20 --yes)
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
out=$(ms ingest --location E2E-Field "$FX6" --project Fx6Test --shoot-date 2026-11-27 --yes </dev/null 2>&1) || { echo "$out"; fail "FX6 ingest"; }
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
grep -q "dump: safe to format · on the server$" <<<"$(mc cards --scan-root "$ONE")" || { mc cards --scan-root "$ONE"; fail "dumped card not shown as safe"; }
expect_fail "--yes refuses a card this client already dumped" "already dumped: this card was ingested here as mag $F1 (safe to format · on the server). Nothing copied. Ingesting again makes a second mag of the same files; pass --force" \
  mc ingest "$CARD" "${ING[@]}"
expect_fail "already dumped: no TTY, no --yes: asked, not copied" "confirmation needed" mc ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2026-11-20 </dev/null
[ "$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_')" = 1 ] || fail "a refused re-ingest copied something"
mkdir -p "$W/copy" && cp -a "$CARD" "$W/copy/A7SIII_COPY"
cards=$(mc cards --scan-root "$W/copy")
grep -q "dump: files match an ingested mag (mag $F1, from another volume)" <<<"$cards" || { echo "$cards"; fail "a copy of the card must say it matches, with the note"; }
expect_fail "--yes refuses a card whose files match a mag from another volume" "the files on this card match mag $F1, ingested from another volume" \
  mc ingest "$W/copy/A7SIII_COPY" "${ING[@]}"
# --force without --yes on a non-TTY: refused at the final question, so nothing was forced
# and no "forced" warning may be logged (hardware test 2026-12-02).
expect_fail "--force refused for want of confirmation" "confirmation needed" \
  mc ingest --location E2E-Field "$CARD" --project Field --camera sony-a7siii --shoot-date 2026-11-20 --force </dev/null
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
# after each key and the new one only later, with prefix device names: the Prepare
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
