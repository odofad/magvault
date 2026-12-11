set -u
chk(){ # chk <by-id path> <serial>  -> verify every underlying disk has that serial
  local p=$1 want=$2 d; d=$(basename $(readlink -f $p))
  local devs=$d; [ -d /sys/block/$d/slaves ] && [ -n "$(ls /sys/block/$d/slaves)" ] && devs=$(ls /sys/block/$d/slaves)
  for s in $devs; do local got=$(tr -cd "[:print:]" < /sys/block/$s/device/vpd_pg80 | xargs); [ "$got" = "$want" ] || { echo "ABORT $p -> $s serial $got != $want"; exit 1; }; done
  echo "verified $p -> $d ($(echo $devs)) = $want"
}
date -u +%T.%N
zpool list -H -o name | grep -qx zmag-11 || { echo "no zmag-11"; exit 1; }
chk /dev/disk/by-id/dm-uuid-mpath-35000cca05859fccc P9HLH5VW
chk /dev/disk/by-id/wwn-0x5000c500a27ffad0 ZC20L2LA
chk /dev/disk/by-id/wwn-0x5000c50090a46e0d Z1X6PD0V
chk /dev/disk/by-id/wwn-0x5000039aabb80159 314AKTRKFWCC
zpool destroy zmag-11 && echo "destroyed zmag-11 at $(date -u +%T.%N)"
zpool list
for w in wwn-0x5000c500a27ffad0 wwn-0x5000c50090a46e0d wwn-0x5000039aabb80159; do
  for p in /dev/disk/by-id/$w-part1 /dev/disk/by-id/$w-part9; do [ -e $p ] && { echo "wipefs $p"; wipefs -a $p; }; done
  echo "wipefs $w"; wipefs -a /dev/disk/by-id/$w
done
m=dm-uuid-mpath-35000cca05859fccc
for p in /dev/disk/by-id/dm-uuid-part1-mpath-35000cca05859fccc /dev/disk/by-id/dm-uuid-part9-mpath-35000cca05859fccc; do [ -e $p ] && { echo "wipefs $p"; wipefs -a $p; }; done
echo "wipefs $m"; wipefs -a /dev/disk/by-id/$m
udevadm settle
for pm in $(dmsetup ls | awk '{print $1}' | grep "^mpatha-part"); do echo "stale map $pm: $(dmsetup info -c --noheadings -o uuid,open $pm)"; done
dmsetup ls
date -u +%T.%N
