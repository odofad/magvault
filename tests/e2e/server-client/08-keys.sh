# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# Client keys: generate, add, revoke, through serve (with or without ffmpeg).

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
