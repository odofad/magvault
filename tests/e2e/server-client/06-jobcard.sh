# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# The Job card: read-only for normal keys, changed through serve by a producer key.

echo "== Job card (client): read-only for normal keys; a producer key changes requirements through serve"
jc=$(mc jobcard) || fail "jobcard list"
grep -q "^this key: operator (the Job card is read-only)$" <<<"$jc" && grep -q "^Field  frame rate  25 fps · resolution  any · GOP         any$" <<<"$jc" || { echo "$jc"; fail "jobcard list"; }
grep -q "^  frame rate  25 fps$" <<<"$(mc jobcard Field)" || { mc jobcard Field; fail "one Job card"; }
expect_fail "a normal key cannot change the Job card (the gate refuses)" "the key dit-a is not a producer key; the Job card is read-only for it" mc jobcard Field --require-fps 50
out=$(mc jobcard Field --require-fps 50 2>&1) && fail "normal key accepted"
[ "$(grep -o "error:" <<<"$out" | wc -l)" = 1 ] || { echo "$out"; fail "the refusal prints error: more than once"; }
grep -q "WARN   project   Job card of Field not changed: the key dit-a is not a producer key; the Job card is read-only for it" "$CLI"/logs/*.log || fail "refusal not in the client log"
wait_for 10 server_log_has "WARN   client    dit-a  Job card by client key dit-a refused" || true
grep -q "WARN   client    dit-a  Job card by client key dit-a refused: the key dit-a is not a producer key; the Job card is read-only for it (project Field)" "$SRV"/logs/*.log || fail "normal-key refusal not in the server log"
[ -z "$(find "$SRV/event_folder/inbox/dit-a" -name '*.req')" ] || fail "a refused key left a request"
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25" ] || fail "Field changed by a normal key"
# A request forged into the key's inbox is still refused by serve; one uploaded into the
# client spool (rsync can write there) is never read.
FID=$(python3 -I -c "import uuid; print(uuid.uuid4())")
UP="$SRV/mags/.incoming/.clients/dit-a/jobcard"; mkdir -p "$UP"
printf 'format: magvault-request/1\nrequest_id: %s\naction: requirements\nproject: %s\nrequirements: fps=60\n' "$FID" "$(sql "select id from projects where name='Field'")" > "$UP/$FID.req"
cp "$UP/$FID.req" "$SRV/event_folder/inbox/dit-a/$FID.tmp"; mv "$SRV/event_folder/inbox/dit-a/$FID.tmp" "$SRV/event_folder/inbox/dit-a/$FID.req"
for _ in $(seq 50); do [ -e "$SRV/event_folder/answers/dit-a/$FID.result" ] && break; sleep 0.1; done
grep -q "^status: refused$" "$SRV/event_folder/answers/dit-a/$FID.result" || fail "forged Job card request not refused"
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25" ] || fail "forged request applied"
[ -e "$UP/$FID.req" ] || fail "an uploaded request file was read"; rm -r "$UP"
grep -q "WARN   project   Job card by client key dit-a refused: not a producer key" "$SRV"/logs/*.log || fail "refused Job card not logged"
pass "Job card list and card; a normal key is refused by the gate and, for a forged request, by serve"

# Mark dit-a as a producer key (server setting; serve reads it without a restart).
echo "producer_keys: dit-a" >> "$SCFG/magvault.conf"
for _ in $(seq 50); do grep -qx dit-a "$SRV/event_folder/answers/producers.txt" 2>/dev/null && break; sleep 0.1; done
grep -q "^this key: producer" <<<"$(mc jobcard)" || { mc jobcard; fail "role producer"; }
out=$(mc jobcard Field --require-resolution HD) || fail "producer Job card change"
grep -q "^Field now requires 25 fps · HD$" <<<"$out" || { echo "$out"; fail "Job card message"; }
[ "$(sql "select requirements from projects where name='Field'")" = "fps=25 res=HD" ] || fail "Job card not applied (frame rate kept)"
sql "select message from project_log where project_id=(select id from projects where name='Field')" | has "^Requirements changed from 25 fps to 25 fps · HD by client key dit-a; later ingests" || fail "Job card change not in the project log with the key label"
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
wait Modules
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
wait Modules
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/jc.script" -- "$MV" --config "$CCFG" ui > "$W/jc.out" 2>&1 || { cat "$W/jc.out"; fail "Job card TUI"; }
[ "$(sql "select requirements from projects where name='Spare'")" = "fps=30 res=HD" ] || fail "TUI Job card not applied"
grep -q "INFO   project   Job card of Spare: Spare now requires 30 fps · HD" "$CLI"/logs/*.log || fail "TUI Job card line differs from the CLI's"
ms projects close Spare >/dev/null
expect_fail "the Job card of a closed project is refused by serve" "refused by serve: Spare is closed" gate "jobcard $(sql "select id from projects where name='Spare'") fps=25" dit-a
pass "Job card TUI: j, the producer key changes the frame rate through serve; a closed project is refused"

echo "== Locations: added and retired through serve, logged with who; a client syncs them"
out=$(ms locations add Ngorongoro Crater) || fail "locations add"
[ "$out" = "location Ngorongoro-Crater added" ] || { echo "$out"; fail "locations add answer"; }
expect_fail "a location is on the list once, in any case" "location Ngorongoro-Crater is on the list" ms locations add ngorongoro-crater
expect_fail "a location is a folder-name word" "letters, digits and -" ms locations add "Mara/North"
ms locations add Mara >/dev/null || fail "locations add Mara"
ms locations retire Mara --yes >/dev/null || fail "locations retire"
expect_fail "a retired name is not taken again" "was retired; a retired name is not taken again" ms locations add Mara
sl=$(ms locations)
grep -q "^Mara  *retired " <<<"$sl" && [ "$(tail -1 <<<"$sl")" = "2 in use, 1 retired" ] || { echo "$sl"; fail "server locations list"; }
grep -q "INFO   lists     location-add by [a-z_][a-z0-9_-]*: location Ngorongoro-Crater added$" "$SRV"/logs/*.log || fail "location add not in the server log"
wait_for 10 grep -q "Ngorongoro-Crater | in use" "$SRV/event_folder/answers/locations.txt" || true
cl=$(mc locations) || fail "client locations"
grep -qx "Ngorongoro-Crater" <<<"$cl" && ! grep -qx "Mara" <<<"$cl" && grep -qE "^2 location\(s\), synced [0-9]{1,2} [A-Z][a-z][a-z] 20[0-9][0-9] " <<<"$cl" || { echo "$cl"; fail "client locations list"; }
expect_fail "a client does not change the list" "added and retired on the server" mc locations add Serengeti
pass "locations: add, retire, refusals, the server log and the client's synced copy"

echo "== People: added and renamed through serve; the id stays; a client syncs them"
[ "$(ms people add John  Smith)" = "person John Smith added" ] || fail "people add"
expect_fail "a person is on the list once, in any case" "John Smith is on the list already" ms people add john smith
expect_fail "a name has no _" "a name has letters, digits, spaces and - ' . only" ms people add John_Smith
ID=$(ms people | awk '/^John Smith /{print $NF}')
[ "$(ms people correct "John Smith" "John Smyth")" = "person John Smith is now John Smyth" ] || fail "people correct by name"
[ "$(ms people | awk '/^John Smyth /{print $NF}')" = "$ID" ] || { ms people; fail "a correction keeps the id"; }
expect_fail "correct names someone on the list" "is not on the people list" ms people correct "Nobody Here" X
grep -q "INFO   lists     person-rename by [a-z_][a-z0-9_-]*: person John Smith is now John Smyth$" "$SRV"/logs/*.log || fail "rename not in the server log"
wait_for 10 grep -q "| John Smyth |" "$SRV/event_folder/answers/people.txt" || true
cp=$(mc people) || fail "client people"
[ "$(head -1 <<<"$cp")" = "John Smyth" ] && grep -qE "^1 people, synced [0-9]{1,2} [A-Z][a-z][a-z] 20[0-9][0-9] " <<<"$cp" || { echo "$cp"; fail "client people list"; }
expect_fail "a client does not change the people list" "people are added and corrected on the server" mc people add Ann
pass "people: add, correct by name with the id kept, refusals, the server log and the client's synced copy"

# ---------------------------------------------------------------------------------------
