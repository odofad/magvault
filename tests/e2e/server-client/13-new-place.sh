# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# A place on no list, made in the field with its mag (PLAN.md D75): from the client's card to
# the producer's answer at base. The folder keeps the name that was typed.

echo "== a place made in the field: it joins the list with its mag, and is merged at base"
NP="$W/newplace/A7SIII_PLACE"; mkdir -p "$(dirname "$NP")"; cp -a "$CARD" "$NP"
head -c 60000 /dev/urandom > "$NP/only-on-this-card-too.bin"
NEW=(--project Field --camera sony-a7siii --shoot-date 2026-11-20 --yes)
expect_fail "a place on no list is not taken by itself" 'location "E2E-Fields" is not on the locations list; near it: E2E-Field' \
  "$MV" --config "$CCFG" ingest "$NP" --location E2E-Fields "${NEW[@]}"
"$MV" --config "$CCFG" ingest "$NP" --location E2E-Fields --new-place "${NEW[@]}" > "$W/newplace.out" 2>&1 || { cat "$W/newplace.out"; fail "ingest at a new place"; }
"$MV" --config "$CCFG" sync > "$W/newplace-sync.out" 2>&1 || { cat "$W/newplace-sync.out"; fail "sync after it"; }
NF=$(sql "select folder from mags where location='E2E-Fields'")
grep -q "_E2E-Fields_" <<<"$NF" || { cat "$W/newplace.out"; fail "the mag says the new place: $NF"; }
grep -qE "^E2E-Fields +from the field" <<<"$(ms locations)" || { ms locations; fail "the place waits on the server's list"; }
grep -qx "E2E-Fields" <<<"$(mc locations)" || { mc locations; fail "the client offers it for the next card"; }
ms locations merge E2E-Fields E2E-Field --yes > "$W/merge.out" 2>&1 || { cat "$W/merge.out"; fail "merge"; }
grep -q "location E2E-Fields is E2E-Field now: 1 mag; the folders keep their names" "$W/merge.out" || { cat "$W/merge.out"; fail "what merge says"; }
[ "$(sql "select location from mags where folder='$NF'")" = E2E-Field ] || fail "the mag says the place it really is"
[ "$(sql "select count(*) from clips where location='E2E-Fields'")" = 0 ] || fail "no clip says the old place"
ms reconcile "$NF" --verify-hashes > "$W/newplace-verify.out" 2>&1 || { cat "$W/newplace-verify.out"; fail "the merged mag verifies"; }
expect_fail "it is answered once" "does not wait for an answer" ms locations confirm E2E-Fields
"$MV" --config "$CCFG" sync > "$W/newplace-sync2.out" 2>&1 || { cat "$W/newplace-sync2.out"; fail "sync after the merge"; }
! grep -qx "E2E-Fields" <<<"$(mc locations)" || { mc locations; fail "the client offers a merged place"; }
pass "a new place: refused unless it is said, waits for a producer, merged into the real one; the folder keeps its name"
