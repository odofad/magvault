# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# Field sets as staging, Prepare candidates, mirror and direct, the two-backup rule.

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
