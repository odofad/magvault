# verify.sh "kname serial ..." -> each kernel name (dm-N or sdX) has that serial on every path, plus its by-id WWN
date -u +%T.%N
set -- $V
while [ $# -gt 0 ]; do k=$1 want=$2; shift 2
  devs=$k; [ -n "$(ls /sys/block/$k/slaves 2>/dev/null)" ] && devs=$(ls /sys/block/$k/slaves | xargs)
  got=$(for s in $devs; do tr -cd "[:print:]" < /sys/block/$s/device/vpd_pg80 | xargs; done | sort -u | xargs)
  ids=$(for l in /dev/disk/by-id/wwn-* /dev/disk/by-id/dm-uuid-mpath-*; do [ "$(basename $(readlink -f $l))" = "$k" ] && basename $l; done | xargs)
  [ "$got" = "$want" ] && r=OK || r=MISMATCH
  echo "$r $k ($devs) serial=$got want=$want by-id=$ids"
done
