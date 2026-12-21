# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# Camera checks, project requirements, mixed cameras, client temps, the Project manager and its TUI.

echo "== camera profile checked on the server before the client uploads"
cp "$CCFG/cameras/sony-a7siii.cam" "$CCFG/cameras/sony-local.cam"
sed -i 's/^id: sony-a7siii/id: sony-local/; s/^name: .*/name: Sony Local Only/' "$CCFG/cameras/sony-local.cam"
before=$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_' || true)
expect_fail "ingest refused before copying when the server lacks the profile" "camera profile \"sony-local\" is not on the server" \
  mc ingest --location E2E-Field "$CARD" --project Field --camera sony-local --shoot-date 2026-11-20 --yes --force
[ "$(ls "$CLI/staging" | grep -cE '^[0-9]{8}_' || true)" = "$before" ] || fail "something was copied to staging"
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a" | grep -v '^\.client-log' || true)" ] || fail "something was uploaded"
mc ingest --location E2E-Field "$CARD" --project Field --camera sony-local --shoot-date 2026-11-20 --yes --force --no-sync > "$W/i12.out" 2>"$W/i12.err" || { cat "$W/i12.err"; fail "offline ingest with a local-only profile"; }
grep -q "does not accept this mag: camera profile \"sony-local\" is not on the server" "$W/i12.err" || { cat "$W/i12.err"; fail "offline warning (cached server list)"; }
F12=$(awk '/^ingested /{print $2}' "$W/i12.out")
set +e; mc sync > "$W/s6.out" 2>&1; rc=$?; set -e
[ $rc = 1 ] && grep -q "FAILED    $F12  not uploaded: camera profile \"sony-local\" is not on the server" "$W/s6.out" || { cat "$W/s6.out"; fail "sync pre-check"; }
[ -z "$(ls -A "$SRV/mags/.incoming/.clients/dit-a" | grep -v '^\.client-log' || true)" ] || fail "sync uploaded a mag the server refuses"
rm -rf "${CLI:?}/staging/$F12" "$CCFG/cameras/sony-local.cam"
pass "camera values checked against the server's profiles: refused before copying online, warned offline, never uploaded by sync"

echo "== project requirements: fixed lists at creation, warning at ingest, logged to the project"
expect_fail "requirement values come from fixed lists" "--require-fps \"23.976\" must be one of 24, 25, 30, 50, 60" \
  ms ingest --location E2E-Field "$CARD" --project ReqTest --camera sony-a7siii --require-fps 23.976 --yes
out=$(ms ingest --location E2E-Field "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 25 --require-resolution HD --require-gop intra --yes 2>&1) || { echo "$out"; fail "server ingest with requirements"; }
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
  ms ingest --location E2E-Field "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 50 --yes
grep -q "ReqTest (T)  requires 25 fps · HD · intra  · 1 warning(s) in the project log" <<<"$(ms projects)" || { ms projects; fail "server projects"; }
wait_for 10 client_lists "ReqTest (T)  requires 25 fps · HD · intra$" || true
grep -q "ReqTest (T)  requires 25 fps · HD · intra$" <<<"$(mc projects)" || { mc projects; fail "client projects: requirements from the server"; }
out=$(mc ingest --location E2E-Field "$CARD" --project ReqTest --camera sony-a7siii --shoot-date 2026-11-20 --yes --force 2>&1) || { echo "$out"; fail "client ingest into a project with requirements"; }
grep -q "WARNING     Camera footage does not meet project requirements." <<<"$out" || { echo "$out"; fail "client warning"; }
CRF=$(awk '/^ingested /{print $2}' <<<"$out")
[ "$(sql "select count(*) from project_log l join projects p on p.id=l.project_id where p.name='ReqTest' and l.message like '%$CRF%'")" = 1 ] || fail "server did not log the client mag to the project"
grep -q "WARN   project   project ReqTest: Camera footage does not meet project requirements. Mag $CRF" "$CLI"/logs/*.log || fail "client log"
expect_fail "client: a new temp project needs a frame rate" "a new temp project needs a frame rate" \
  mc ingest --location E2E-Field "$CARD" --project ReqNew --camera sony-a7siii --shoot-date 2026-11-20 --require-resolution SD --yes --force
out=$(mc ingest --location E2E-Field "$CARD" --project ReqNew --camera sony-a7siii --shoot-date 2026-11-20 --require-fps 25 --require-resolution SD --yes --force 2>&1) || { echo "$out"; fail "client new project with requirements"; }
grep -q "card meets the project requirements" <<<"$out" || { echo "$out"; fail "matching card"; }
[ "$(sql "select kind, requirements from projects where name='ReqNew'")" = "temp|fps=25 res=SD" ] || fail "client new temp created without its requirements"
pass "requirements: fixed lists, stored at creation (server and client), warning not a hard stop, on the mag card and in the project log (server ingest and client upload)"

echo "== mixed-camera card: warned and asked, --yes refuses, --mixed-ok accepts"
MX="$W/mixed/MIXED"; mkdir -p "$MX/PRIVATE/M4ROOT/CLIP"
for n in 1 2; do mkclip "$MX/PRIVATE/M4ROOT/CLIP/C000$n.MP4"; done
printf '<NonRealTimeMeta><Device manufacturer="Sony" modelName="ILCE-7M3"/></NonRealTimeMeta>' > "$MX/PRIVATE/M4ROOT/CLIP/C0001M01.XML"
printf '<NonRealTimeMeta><Device manufacturer="Sony" modelName="FDR-AX53"/></NonRealTimeMeta>' > "$MX/PRIVATE/M4ROOT/CLIP/C0002M01.XML"
MXA=(--project Field --camera sony-ilce-7m3 --shoot-date 2026-11-20)
expect_fail "--yes refuses a card with two cameras" "this card holds clips from more than one camera (ILCE-7M3, FDR-AX53)" mc ingest --location E2E-Field "$MX" "${MXA[@]}" --yes
out=$(mc ingest --location E2E-Field "$MX" "${MXA[@]}" 2>&1 </dev/null) && fail "without --yes the mixed card must be confirmed"
grep -q "WARNING: this card holds clips from more than one camera (ILCE-7M3, FDR-AX53); one mag is one camera" <<<"$out" && grep -q "confirmation needed" <<<"$out" || { echo "$out"; fail "mixed warning before the question"; }
out=$(mc ingest --location E2E-Field "$MX" "${MXA[@]}" --yes --mixed-ok 2>&1) || { echo "$out"; fail "--mixed-ok"; }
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
mc ingest --location E2E-Field "$CARD" --project Dusk --camera sony-a7siii --shoot-date 2026-11-20 --yes --force --no-sync > "$W/t2.out" 2>/dev/null || fail "ingest into a local temp"
DF=$(awk '/^ingested /{print $2}' "$W/t2.out")
grep -q " | Dusk | fps=25 | .* | $DF | Night unit$" "$CCFG/temp-projects.txt" || { cat "$CCFG/temp-projects.txt"; fail "mag not recorded on the temp"; }
expect_fail "a temp with a mag is locked (edit)" "locked: 1 mag(s) assigned here" mc projects edit Dusk --require-fps 50
expect_fail "a temp with a mag is locked (delete)" "locked: 1 mag(s) assigned here" mc projects delete Dusk --yes
[ "$(card_puuid "$CLI/staging/$DF/magcard.txt")" = "$DUSK" ] \
  && grep -qx "project_requirements: fps=25" "$CLI/staging/$DF/magcard.txt" && grep -qx "project_notes: Night unit" "$CLI/staging/$DF/magcard.txt" || fail "temp keys on the staged magcard"
mc sync > "$W/t3.out" 2>&1 || { cat "$W/t3.out"; fail "sync Dusk"; }
[ "$(sql "select id, kind, requirements, notes from projects where name='Dusk'")" = "$DUSK|temp|fps=25|Night unit" ] || fail "server temp Dusk from the magcard"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$DF'")" = 1 ] || fail "temp mag without its 320p job (D5)"
wait_for 10 grep -q "$DUSK" "$SRV/mags/.incoming/.results/projects.txt" || true
expect_fail "after sync the temp is server-owned" "on the server: the producer renames or merges it in the Project manager" mc projects edit Dusk --require-fps 50
grep -q "$DUSK" "$CCFG/temp-projects.txt" && fail "local entry kept after the server listed the temp"
pass "client temps: new (name + FPS, notes), name in use refused, edit and delete (asks) while free, locked by a mag, created on the server from the magcard, then server-owned"

echo "== no auto-merge by name: an offline client's temp stays its own project"
ms projects create Night --require-fps 25 >/dev/null || fail "create Night"   # this client's cached list does not have it yet
NI=(--project Night --camera sony-a7siii --shoot-date 2026-11-20 --yes --force --no-sync)
mc ingest --location E2E-Field "$CARD" "${NI[@]}" > "$W/n1.out" 2>&1 && fail "offline new temp without --require-fps"
grep -q "a new temp project needs a frame rate" "$W/n1.out" || { cat "$W/n1.out"; fail "fps message"; }
mc ingest --location E2E-Field "$CARD" "${NI[@]}" --require-fps 25 > "$W/n1.out" 2>/dev/null || fail "offline Night 1"
mc ingest --location E2E-Field "$CARD" "${NI[@]}" > "$W/n2.out" 2>/dev/null || fail "offline Night 2 (reuses the local temp)"
N1=$(awk '/^ingested /{print $2}' "$W/n1.out"); N2=$(awk '/^ingested /{print $2}' "$W/n2.out")
NIGHT=$(sql "select id from projects where name='Night' and kind='real'")
U1=$(card_puuid "$CLI/staging/$N1/magcard.txt")
U2=$(card_puuid "$CLI/staging/$N2/magcard.txt")
card_project "$CLI/staging/$N1/magcard.txt" | grep -qE "^$U1 [|] Night [|]  [|] 2026_11_20_Night_A7SIII_MagNew$" || fail "client card: no number before serve commits"
[ -n "$U1" ] && [ "$U1" = "$U2" ] && [ "$U1" != "$NIGHT" ] || fail "offline ingests did not share one local temp ($U1 / $U2)"
pass "two offline ingests reuse the client's own temp project UUID"
mc sync > "$W/n3.out" 2>&1 || { cat "$W/n3.out"; fail "sync Night"; }
[ "$(sql "select kind from projects where name='Night' order by kind")" = "$(printf 'real\ntemp')" ] || fail "expected the real Night and a separate temp Night"
[ "$(sql "select count(*) from mags m join mag_projects l on l.mag_id=m.id and l.removed_at is null where l.project_id='$U1' and m.folder in ('$N1','$N2')")" = 2 ] || fail "Night mags not in the client's temp"
[ "$(sql "select count(*) from mag_projects where project_id='$NIGHT' and removed_at is null")" = 0 ] || fail "mags merged into the real project by name"
card_project "$SRV/mags/$N1/magcard.txt" | grep -qE "^$U1 [|] Night [|] [12] [|] 2026_11_20_Night_A7SIII_Mag0[12]$" || fail "server card: project and number after commit"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder in ('$N1','$N2')")" = 2 ] || fail "temp mags without their 320p jobs (D5)"
grep -q "^ok  *$N1" <<<"$(ms reconcile "$N1")" || fail "reconcile temp mag"
wait_for 10 client_lists "  Night (T)  requires 25 fps" || true
lst=$(mc projects)
grep -q "  Night  requires" <<<"$lst" && grep -q "  Night (T)  requires 25 fps" <<<"$lst" || { echo "$lst"; fail "client lists both Night and Night (T)"; }
pass "no auto-merge: the temp is created on the server under the client's UUID beside the real Night (producer merges later); temp mags get their 320p jobs"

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

# Approve a temp under a new name: it becomes real and its card follows; its mag has had its
# 320p job since its commit (D5), so none is queued.
out=$(ms projects approve Dusk --name "Dusk Final") || fail "approve Dusk"
grep -qx "Dusk (T) approved as real project Dusk Final (renamed from Dusk): 1 mag(s)" <<<"$out" || { echo "$out"; fail "approve message"; }
[ "$(sql "select kind, name, approved_by from projects where id='$DUSK'")" = "real|Dusk Final|$ME" ] || fail "approved row"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$DF' and j.status='queued'")" = 1 ] || fail "not one 320p job after approve"
[ "$(sql "select count(*) from clips c join mags m on m.id=c.mag_id where m.folder='$DF' and c.proxy_status!='pending'")" = 0 ] || fail "clips not pending"
[ "$(card_pname "$SRV/mags/$DF/magcard.txt")" = "Dusk Final" ] \
  && ! grep -q "^project_requirements:" "$SRV/mags/$DF/magcard.txt" && ls "$SRV/mags/$DF/.magvault/"magcard.*.backup >/dev/null 2>&1 || fail "server card after approve"
grep -q "^ok  *$DF" <<<"$(ms reconcile "$DF")" || fail "reconcile after approve"
pass "approve: temp becomes real under a new name, its one 320p job kept, server magcard rewritten (backup kept), reconciles"

# Merge the client's temp Night into the real Night.
out=$(ms projects merge "$U1" --into "$NIGHT") || fail "merge"
grep -qx "Night (T) merged into Night: 2 mag(s)" <<<"$out" || { echo "$out"; fail "merge message"; }
[ "$(sql "select count(*) from mags m join mag_projects l on l.mag_id=m.id and l.removed_at is null where l.project_id='$NIGHT' and m.folder in ('$N1','$N2')")" = 2 ] || fail "mags not moved"
[ "$(sql "select status, approved_by from projects where id='$U1'")" = "closed|$ME" ] || fail "merged temp not closed"
sql "select message from project_log where project_id='$U1'" | grep -q "^Merged into Night \[$NIGHT\] by $ME: 2 mag(s)$" || fail "merge not in the temp's project log"
sql "select message from project_log where project_id='$NIGHT'" | grep -q "merged in by $ME: 2 mag(s)$" || fail "merge not in the target's project log"
for f in "$N1" "$N2"; do
  [ "$(card_puuid "$SRV/mags/$f/magcard.txt")" = "$NIGHT" ] || fail "server card of $f after merge"
  grep -q "^ok  *$f" <<<"$(ms reconcile "$f")" || fail "reconcile $f after merge"
done
expect_fail "a merged temp is not reopened" "was merged into $NIGHT" ms projects reopen "$U1"
pass "merge: mags move to the real project with their 320p jobs, temp closed, recorded in both project logs, cards rewritten"

# Pull-back: the client's staged cards follow on the next sync.
out=$(mc sync 2>&1) || { echo "$out"; fail "sync for pull-back"; }
grep -q "assigned  $N1  now in project Night  (local staging; card rewritten)" <<<"$out" && grep -q "assigned  $DF  now in project Dusk Final  (local staging" <<<"$out" || { echo "$out"; fail "pull-back output"; }
card_project "$CLI/staging/$N1/magcard.txt" | grep -qE "^$NIGHT [|] Night [|] [0-9]+ [|] 2026_11_20_Night_A7SIII_Mag[0-9]{2}$" || fail "staged card not pulled back with its number"
ls "$CLI/staging/$N1/.magvault/"magcard.*.backup >/dev/null 2>&1 || fail "staged card backup"
grep -q "Mag $N1: magcard now in project Night (local staging; previous card backed up)" "$CLI"/logs/*.log || fail "pull-back not logged"
out=$(mc sync 2>&1); grep -q "^assigned" <<<"$out" && { echo "$out"; fail "pull-back repeated"; }
pass "pull-back: staged magcards rewritten to the real project on sync (backup kept, logged), once"

# A mag still pending on the client names a temp that was merged meanwhile: it goes to the
# real project the temp was merged into.
mc projects new Late --require-fps 25 >/dev/null || fail "new Late"
LI=(--project Late --camera sony-a7siii --shoot-date 2026-11-20 --yes --force)
mc ingest --location E2E-Field "$CARD" "${LI[@]}" > "$W/l1.out" 2>/dev/null || fail "Late 1"
LATE=$(sql "select id from projects where name='Late'")
mc ingest --location E2E-Field "$CARD" "${LI[@]}" --no-sync > "$W/l2.out" 2>/dev/null || fail "Late 2 (offline)"
L2=$(awk '/^ingested /{print $2}' "$W/l2.out")
[ "$(card_puuid "$CLI/staging/$L2/magcard.txt")" = "$LATE" ] || fail "Late 2 not in the temp"
ms projects merge Late --into Field >/dev/null || fail "merge Late"
FIELD=$(sql "select id from projects where name='Field'")
out=$(mc sync 2>&1) || { echo "$out"; fail "sync after merge"; }
[ "$(sql "select l.project_id from mags m join mag_projects l on l.mag_id=m.id and l.removed_at is null where m.folder='$L2'")" = "$FIELD" ] || fail "upload naming a merged temp not redirected"
[ "$(card_project "$SRV/mags/$L2/magcard.txt" | cut -d'|' -f1-2)" = "$FIELD | Field " ] || fail "server card of the redirected mag"
[ "$(sql "select count(*) from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$L2'")" = 1 ] || fail "redirected mag not queued for 320p"
grep -q "assigned  $L2  now in project Field  (local staging" <<<"$out" || { echo "$out"; fail "redirected mag not pulled back on the client"; }
pass "an upload naming a merged temp goes into the real project (320p job, server card, client pull-back)"

ms projects rename "Dusk Final" --name "Dusk 2026" >/dev/null || fail "rename"
[ "$(card_pname "$SRV/mags/$DF/magcard.txt")" = "Dusk 2026" ] || fail "card after rename"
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
