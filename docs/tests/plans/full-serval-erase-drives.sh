#!/bin/bash
# Runs as root on serval. Makes the two drives of zmag-02 raw again, after Magvault ejected it.
#   --check            the pool is still plugged in: are these its drives, and only these?
#                      Writes what it saw to $STATE. Changes nothing on a drive.
#   --erase            after `magvault zmags eject zmag-02`: every check again, both drives, then erase.
# Anything unexpected on either drive stops it before a byte is written.
set -euo pipefail
shopt -s inherit_errexit
export LC_ALL=C PATH=/usr/sbin:/usr/bin:/sbin:/bin
POOL=zmag-02
STATE=/run/magvault_erase_check
# The two spare drives, by WWN and serial. Nothing else is ever a candidate.
DRIVES=("0x5000c500a280b904 ZC20L911" "0x5000039aabb80159 314AKTRKFWCC")
# Never: the system SSD and the two wildraid drives.
NEVER=("0x5e83a97bf4ecdfdf OCZ-4YX542LT3VX59DF9" "0x5000cca224dfe3e2 YGJ84SWA" "0x5000cca224ec4782 YGK4DNBA")
no() { echo "STOP: $*; nothing was erased" >&2; exit 1; }
[ "$(id -u)" = 0 ] || no "not root"
[ "$(hostname)" = serval ] || no "this is not serval"
mode=${1:-}; [ "$mode" = --check ] || [ "$mode" = --erase ] || no "use --check or --erase"

# The whole disks under a device or mount source, through LVM, by kernel name.
disks_under() { lsblk -nrso NAME,TYPE "$1" | awk '$2=="disk"{print $1}'; }
system_disks() {
  local s
  for m in / /boot; do s=$(findmnt -nro SOURCE "$m") || no "cannot tell what $m is on"; disks_under "$s"; done
  for s in $(swapon --show=NAME --noheadings --raw); do
    if [ -b "$s" ]; then disks_under "$s"; else disks_under "$(findmnt -nro SOURCE -T "$s")"; fi
  done
  for s in $(pvs --noheadings -o pv_name); do disks_under "$s"; done
}
sys=$(system_disks | sort -u); [ -n "$sys" ] || no "found no system drive, so the check itself is broken"

check() { # <wwn> <serial>: prints the kernel name
  local wwn=$1 serial=$2 link=/dev/disk/by-id/wwn-$1 d n parts
  [ -L "$link" ] || no "no drive $wwn"
  d=$(basename "$(readlink -f "$link")")
  [ "$(lsblk -dnro TYPE "/dev/$d")" = disk ] || no "$d is not a whole disk"
  [ "$(lsblk -dnro SERIAL "/dev/$d")" = "$serial" ] || no "$d ($wwn) does not have the serial $serial"
  [ "$(lsblk -dnro WWN "/dev/$d")" = "$wwn" ] || no "$d does not have the WWN $wwn"
  for n in "${NEVER[@]}"; do [ "$wwn" != "${n% *}" ] && [ "$serial" != "${n#* }" ] || no "$d is on the never list"; done
  ! grep -qx "$d" <<<"$sys" || no "$d is a system drive"
  [ -z "$(lsblk -nro MOUNTPOINTS "/dev/$d" | tr -d '[:space:]')" ] || no "something on $d is mounted"
  # Exactly a ZFS drive: partition 1 a member labelled $POOL, partition 9 empty, and nothing on top.
  parts=$(lsblk -nro NAME,TYPE,FSTYPE,LABEL "/dev/$d" | sed 's/ *$//')
  [ "$parts" = "$d disk
${d}1 part zfs_member $POOL
${d}9 part" ] || no "$d does not hold exactly one drive of $POOL"
  echo "$d"
}

guid() { blkid -p -s UUID -o value "/dev/${1}1"; }

a=$(check ${DRIVES[0]}); b=$(check ${DRIVES[1]})
[ "$a" != "$b" ] || no "both are one drive"
ga=$(guid "$a"); gb=$(guid "$b")
[ -n "$ga" ] && [ "$ga" = "$gb" ] || no "the two drives do not belong to one pool"
# Every drive with this pool's label is one of the two.
others=$(lsblk -nro NAME,FSTYPE,LABEL | awk -v p="$POOL" '$2=="zfs_member" && $3==p{print $1}' | sort -u)
[ "$others" = "$(printf '%s\n' "${a}1" "${b}1" | sort)" ] || no "other drives are labelled $POOL too"
echo "system drive(s): $(tr '\n' ' ' <<<"$sys")"
echo "drives of $POOL: $a (${DRIVES[0]}), $b (${DRIVES[1]}), pool id $ga"

if [ "$mode" = --check ]; then
  [ "$(zfs get -H -o value magvault:type "$POOL")" = zmag ] || no "$POOL is not marked as a zmag, or is not plugged in"
  id=$(zfs get -H -p -o value guid "$POOL"); [ -n "$id" ] || no "no id for the pool"
  umask 077; printf '%s\n' "$ga" > "$STATE"; echo "checked; nothing was changed"; exit
fi

[ -f "$STATE" ] && [ "$(cat "$STATE")" = "$ga" ] || no "--check did not see this pool on these drives"
! zfs list -H -o name "$POOL" >/dev/null 2>&1 || no "$POOL is still plugged in; eject it with Magvault first"
for d in "$a" "$b"; do
  for p in "/dev/${d}1" "/dev/${d}9" "/dev/$d"; do
    # O_EXCL: the kernel refuses a device that is mounted or held by a pool, LVM or another program.
    python3 -c 'import os,sys; os.close(os.open(sys.argv[1], os.O_RDWR | os.O_EXCL))' "$p" || no "$p is in use"
  done
done
for d in "$a" "$b"; do
  wipefs -a "/dev/${d}1"; wipefs -a "/dev/${d}9"; wipefs -a "/dev/$d"
  blockdev --rereadpt "/dev/$d"; udevadm settle
  echo "erased: $d"
done
rm -f "$STATE"
