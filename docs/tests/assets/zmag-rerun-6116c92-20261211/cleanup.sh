set -u
chk(){ # chk <by-id path> <serial>  -> verify every underlying disk has that serial
  local p=$1 want=$2 d; d=$(basename $(readlink -f $p))
  local devs=$d; [ -d /sys/block/$d/slaves ] && [ -n "$(ls /sys/block/$d/slaves)" ] && devs=$(ls /sys/block/$d/slaves)
  for s in $devs; do local got=$(tr -cd "[:print:]" < /sys/block/$s/device/vpd_pg80 | xargs); [ "$got" = "$want" ] || { echo "ABORT $p -> $s serial $got != $want"; exit 1; }; done
  echo "verified $p -> $d ($devs) = $want"
}
date -u
zpool list -H -o name | grep -qx zmag-10 || { echo "no zmag-10"; exit 1; }
chk /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc P9HLH5VW
chk /dev/disk/by-id/dm-uuid-mpath-35000c5008463b353 Z1Z9V8K5
chk /dev/disk/by-id/wwn-0x5000c500a27ffad0 ZC20L2LA
chk /dev/disk/by-id/wwn-0x5000c50090a46e0d Z1X6PD0V
chk /dev/disk/by-id/wwn-0x5000039aabb80159 314AKTRKFWCC
zpool destroy zmag-10 && echo "destroyed zmag-10 at $(date -u +%T)"
zpool list
for w in wwn-0x5000c500a27ffad0 wwn-0x5000c50090a46e0d wwn-0x5000039aabb80159; do
  for p in /dev/disk/by-id/$w-part1 /dev/disk/by-id/$w-part9; do [ -e $p ] && { echo "wipefs $p"; wipefs -a $p; }; done
  echo "wipefs $w"; wipefs -a /dev/disk/by-id/$w
done
for m in dm-uuid-mpath-35000cca05859fccc dm-uuid-mpath-35000c5008463b353; do echo "wipefs $m"; wipefs -a /dev/disk/by-id/$m; done
udevadm settle
for m in mpatha mpathc; do for pm in $(dmsetup ls | awk '{print $1}' | grep "^$m-part"); do echo "stale map $pm: $(dmsetup info -c --noheadings -o uuid,open $pm)"; done; done
dmsetup ls
rmdir /mnt/zmags/zmag-10 2>&1 && echo "removed /mnt/zmags/zmag-10"; ls -la /mnt/zmags
date -u
