for p in dm-uuid-mpath-35000cca05859fccc wwn-0x5000c500a27ffad0 wwn-0x5000c50090a46e0d wwn-0x5000039aabb80159 dm-uuid-mpath-35000c5008463b353; do
  f=/dev/disk/by-id/$p; d=$(basename $(readlink -f $f)); devs=$d; [ -n "$(ls /sys/block/$d/slaves 2>/dev/null)" ] && devs=$(ls /sys/block/$d/slaves|xargs)
  sers=$(for s in $devs; do tr -cd "[:print:]" < /sys/block/$s/device/vpd_pg80|xargs; done | sort -u | xargs)
  w=$(wipefs -n $f); blkid -p $f >/dev/null 2>&1; rc=$?
  echo "$p -> $d ($devs) serial=$sers wipefs-n=[${w}] blkid-p rc=$rc holders=$(ls /sys/block/$d/holders|xargs) parts=$(ls /dev/disk/by-id/ | grep -c "^$p-part")"
done
