# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# As root only: Prepare and Clean on real ext4 field sets made from loop devices.

if [ "$(id -u)" = 0 ] && command -v losetup >/dev/null && command -v mkfs.ext4 >/dev/null && losetup -f >/dev/null 2>&1; then
  echo "== root: Prepare and Clean on loop devices (real ext4 field set)"
  mkdir -p /etc/magvault
  [ -e /etc/magvault/allow-loop-devices ] || { touch /etc/magvault/allow-loop-devices; MADE_ALLOW=1; }
  for m in $MEDIA/FIELD-L_M $MEDIA/FIELD-L_S $MEDIA/FIELD-T_M $MEDIA/FIELD-T_S $MEDIA/FIELD-X_M; do [ -e "$m" ] && fail "$m already exists; remove it first"; done
  truncate -s 64M "$W/m64.img"; truncate -s 96M "$W/s96.img"; truncate -s 48M "$W/s48.img"
  L64=$(losetup -f --show "$W/m64.img"); L96=$(losetup -f --show "$W/s96.img"); L48=$(losetup -f --show "$W/s48.img")
  LOOPS="$L64 $L96 $L48"
  mc usb prepare-master --device "$L64" --label FIELD-L --yes > "$W/p1.out" 2>&1 || { cat "$W/p1.out"; fail "prepare master"; }
  grep -q "Mount the smaller drive first and prepare it as master." "$W/p1.out" || fail "smaller-first warning"
  MM=$MEDIA/FIELD-L_M
  mountpoint -q "$MM" && grep -q "^role: master" "$MM/magvault-backup.txt" && grep -q "^set_size: 67108864$" "$MM/magvault-backup.txt" || fail "master prepared"
  [ "$(findmnt -n -o FSTYPE "$MM")" = ext4 ] || fail "master is not ext4"
  pass "master: ext4, mounted at $MM, set size 64 MiB"
  st=$(mc usb status)
  grep -q "USB set FIELD-L  ·  master only  ·  67.1 MB  ·  NOT USABLE: slave not prepared (or not connected)  ·  0 mag(s)" <<<"$st" \
    && grep -q "prepare the slave" <<<"$st" || { echo "$st"; fail "half-prepared set status"; }
  pass "a master without its slave is 'master only · slave not prepared', not 'master + slave'"
  expect_fail "smaller slave refused" "smaller slave is refused" mc usb prepare-slave --device "$L48" --yes
  [ ! -e $MEDIA/FIELD-L_S ] || fail "something was prepared on the smaller slave"
  # The helper never formats an unmounted ext4 drive whose label looks like a set drive,
  # even one Magvault itself would not accept as a set label, and it judges the label on
  # the drive, not udev's records (Wave 1 retests of 1164b02 and ade3657). udev is paused
  # so its records are stale for the whole check; the loop device is reused on purpose.
  if command -v udevadm >/dev/null && udevadm control --stop-exec-queue 2>/dev/null; then UDEV_PAUSED=1; fi
  for lab in W1TEST_M -W1TEST_M FIELD-A_S; do
    mkfs.ext4 -q -F -L "$lab" "$L48" || fail "mkfs $lab"
    expect_fail "unmounted set-like drive $lab not formatted" "field set drive ($lab) that is not mounted" \
      "$HELPER" usb-format "$L48" FIELD-X_M 8192
    [ "$(blkid -p -o value -s LABEL "$L48")" = "$lab" ] || fail "drive $lab was changed"
  done
  wipefs -q -a "$L48"
  mx=$("$HELPER" usb-format "$L48" FIELD-X_M 8192 2>&1) || { echo "$mx"; fail "blank reused drive not formatted"; }
  [ "$mx" = "$MEDIA/FIELD-X_M" ] && mountpoint -q "$mx" || { echo "$mx"; fail "blank drive not mounted at $MEDIA/FIELD-X_M"; }
  [ "$(blkid -p -o value -s LABEL "$L48")" = FIELD-X_M ] || fail "blank drive label"
  umount "$mx" && rmdir "$mx" || fail "unmount $mx"
  wipefs -q -a "$L48"
  if [ -n "${UDEV_PAUSED:-}" ]; then
    udevadm control --start-exec-queue; UDEV_PAUSED=
    pass "a reused blank drive formats while udev still records its old set-like label"
  else
    pass "a reused blank drive formats (no udev here: the stale-label case is not exercised)"
  fi
  mc usb prepare-slave --device "$L96" --yes > "$W/p2.out" 2>&1 || { cat "$W/p2.out"; fail "prepare slave"; }
  grep -q "Will use 67.1 MB to match master. Rest unused." "$W/p2.out" || { cat "$W/p2.out"; fail "limit message"; }
  MS=$MEDIA/FIELD-L_S
  [ "$(df -B1 --output=size "$MM" | tail -1)" = "$(df -B1 --output=size "$MS" | tail -1)" ] || fail "slave filesystem not limited to the master size"
  grep -q "^role: slave" "$MS/magvault-backup.txt" || fail "slave file"
  [ "$(grep ^set_id "$MM/magvault-backup.txt")" = "$(grep ^set_id "$MS/magvault-backup.txt")" ] || fail "set ids differ"
  pass "larger slave limited to the master size (same filesystem size), same set id"
  mc ingest "$CARD" "${ING[@]}" --via set --set FIELD-L --no-sync > "$W/i8.out" 2>/dev/null || fail "ingest to loop set"
  F8=$(awk '/^ingested /{print $2}' "$W/i8.out")
  [ ! -e "$MM/.incoming" ] && [ ! -e "$MS/.incoming" ] || { ls -la "$MM" "$MS"; fail "ingest left an incoming/ folder on the set"; }
  expect_fail "Prepare blocked while pending (Magvault)" "Prepare is blocked" mc usb prepare-master --device "$L64" --label FIELD-X --yes
  expect_fail "Prepare blocked while pending (helper)" "pending server sync" "$HELPER" usb-format "$L64" FIELD-X_M 16384
  expect_fail "Clean refused while pending" "pending server sync" mc usb clean --set FIELD-L --yes
  grep -q "WARN   fieldset  Prepare of $L64 refused: FIELD-L (master) holds 1 mag(s) pending server sync" "$CLI"/logs/*.log \
    && grep -q "WARN   fieldset  Clean of FIELD-L refused: 1 mag(s) on FIELD-L are pending server sync" "$CLI"/logs/*.log || fail "client-side refusals not logged"
  pass "client-side Prepare and Clean refusals are logged as WARN (Wave 1 retest)"
  mc sync --set FIELD-L > "$W/s4.out" 2>&1 || { cat "$W/s4.out"; fail "sync loop set"; }
  grep -q "^$F8 | synced | " "$MM/magvault-backup.txt" && grep -q "^$F8 | synced | " "$MS/magvault-backup.txt" || fail "not synced"
  id_before=$(grep ^set_id "$MM/magvault-backup.txt")
  mkdir "$MM/.incoming" "$MS/.incoming"   # left empty by an ingest before this fix
  mc usb clean --set FIELD-L --yes > "$W/c1.out" 2>&1 || { cat "$W/c1.out"; fail "clean"; }
  [ ! -e "$MM/$F8" ] && [ ! -e "$MS/$F8" ] || fail "mag folders not deleted"
  [ ! -e "$MM/.incoming" ] && [ ! -e "$MS/.incoming" ] || fail "Clean left an empty incoming/ folder"
  for r in "$MM" "$MS"; do
    [ "$(grep ^set_id "$r/magvault-backup.txt")" = "$id_before" ] || fail "set id changed"
    grep -q "^set_size: 67108864$" "$r/magvault-backup.txt" || fail "size limit lost"
    [ -z "$(grep -v '^#' "$r/magvault-backup.txt" | grep '|' || true)" ] || fail "mag list not empty"
  done
  grep -q "^role: master" "$MM/magvault-backup.txt" && grep -q "^role: slave" "$MS/magvault-backup.txt" || fail "roles lost"
  grep -q "USB set FIELD-L  ·  master + slave  ·  67.1 MB  ·  valid  ·  0 mag(s)" <<<"$(mc usb status)" || fail "set not valid and empty after clean"
  grep -q "INFO   fieldset  Field set FIELD-L cleaned: 1 mag(s) removed" "$CLI"/logs/*.log || fail "clean not logged"
  pass "clean: mags removed from both drives; set id, size, roles kept; set valid and empty; logged"
  mc ingest "$CARD" "${ING[@]}" --via set --set FIELD-L --no-sync >/dev/null 2>&1 || fail "set not reusable after clean"
  pass "cleaned set takes new mags without re-prepare"

  echo "== root: the TUI drives Prepare and Clean (same functions as the CLI; root needs no sudo prompt)"
  cat > "$W/tui3.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
wait FIELD-L  master + slave
send \\t\\t\\t\\t
down
down
send c
wait Clean is not offered
wait pending server sync
send x
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui3.script" -- "$MV" --config "$CCFG" ui > "$W/tui3.out" 2>&1 || { cat "$W/tui3.out"; fail "TUI clean refused while pending"; }
  pass "TUI: Clean not offered while a mag is pending"
  mc sync --set FIELD-L > /dev/null 2>&1 || fail "sync before TUI clean"
  cat > "$W/tui4.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
wait FIELD-L  master + slave
send \\t\\t\\t\\t
down
down
wait [ c Clean ]
send c
wait All mags on FIELD-L are on the server. Wipe master and slave?
send \\r
wait Clean FIELD-L: FIELD-L cleaned; set still valid and empty
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui4.script" -- "$MV" --config "$CCFG" ui > "$W/tui4.out" 2>&1 || { cat "$W/tui4.out"; fail "TUI clean"; }
  [ -z "$(ls "$MM" | grep -E '^[0-9]{8}_')" ] && [ -z "$(ls "$MS" | grep -E '^[0-9]{8}_')" ] || fail "TUI clean left mag folders"
  grep -q "^set_id" "$MM/magvault-backup.txt" || fail "TUI clean removed the set file"
  pass "TUI: Clean offered once synced; popup, Enter, mags removed, set kept"
  truncate -s 64M "$W/t64.img"; truncate -s 96M "$W/t96.img"
  # Device names that are prefixes of each other (/dev/loopN, /dev/loopN0) when they are free:
  # the bot must pick drives by whole device name, not by a substring or screen position
  # (hardware test 2026-12-02: on elever "/dev/loop1" matched the /dev/loop1x row).
  LT64=; LT96=
  for n in 1 2 3 4 5 6 7 8 9; do
    losetup "/dev/loop$n" >/dev/null 2>&1 || losetup "/dev/loop${n}0" >/dev/null 2>&1 && continue
    LT64=$(losetup --show "/dev/loop$n" "$W/t64.img" 2>/dev/null) || { LT64=; continue; }
    LT96=$(losetup --show "/dev/loop${n}0" "$W/t96.img" 2>/dev/null) && break
    losetup -d "$LT64"; LT64=; LT96=
  done
  [ -n "$LT64" ] || { LT64=$(losetup -f --show "$W/t64.img"); LT96=$(losetup -f --show "$W/t96.img"); }
  LOOPS="$LOOPS $LT64 $LT96"
  echo "   (TUI Prepare drives: master $LT64, slave $LT96)"
  cat > "$W/tui5.script" <<TUI
wait 1 Modules
send i
wait 5 Targets
send \\t\\t\\t\\t
send o
wait Mount the smaller drive first and prepare it as master.
# d: device names (hidden by default) so the bot can find its loop device.
send d
seek $LT64
send \\r
waitwith WILL BE DESTROYED. | $LT64
send e
send \\x7f\\x7f\\x7f\\x7f\\x7f\\x7f\\x7fFIELD-T\\r
wait label FIELD-T
send \\r
wait step 2 of 2 · slave of FIELD-T
seek $LT96
wait Will use 67.1 MB to match master. Rest unused.
send \\r
waitwith WILL BE DESTROYED. | $LT96
# Esc on the slave confirmation: back to the list, logged, nothing written; then confirm.
send \\e
wait Will use 67.1 MB to match master. Rest unused.
send \\r
waitwith WILL BE DESTROYED. | $LT96
send \\r
wait slave of FIELD-T ready; set complete
send \\e
wait 1 Modules
send q
exit 0
TUI
  python3 "$REPO/tests/tui_pty.py" "$W/tui5.script" -- "$MV" --config "$CCFG" ui > "$W/tui5.out" 2>&1 || { cat "$W/tui5.out"; fail "TUI prepare"; }
  for r in M S; do
    mountpoint -q "$MEDIA/FIELD-T_$r" && [ "$(findmnt -n -o FSTYPE "$MEDIA/FIELD-T_$r")" = ext4 ] || fail "TUI prepare: FIELD-T_$r"
  done
  [ "$(df -B1 --output=size "$MEDIA/FIELD-T_M" | tail -1)" = "$(df -B1 --output=size "$MEDIA/FIELD-T_S" | tail -1)" ] || fail "TUI slave not limited"
  grep -q "INFO   usb       prepare slave of FIELD-T cancelled at the confirmation; master already prepared, slave not written" "$CLI"/logs/*.log || fail "slave-step Esc not logged"
  grep -q "USB set FIELD-T  ·  master + slave  ·  67.1 MB  ·  valid" <<<"$(mc usb status)" || fail "TUI-prepared set not valid"
  pass "TUI: Prepare popup → master (label edited) → slave (larger, limited) through the same Prepare code"
else
  echo "== root section skipped (needs root, losetup, mkfs.ext4): Prepare/Clean on real drives not run"
fi
