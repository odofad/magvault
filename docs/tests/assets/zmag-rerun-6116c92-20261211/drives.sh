date -u
for d in /sys/block/sd*; do s=$(basename $d); ser=$(tr -cd "[:print:]" < $d/device/vpd_pg80 2>/dev/null | xargs); [ -z "$ser" ] && ser=$(udevadm info -q property -n /dev/$s | sed -n 's/^ID_SERIAL_SHORT=//p'); h=$(basename $(readlink -f $d/device)); mdl=$(cat $d/device/model 2>/dev/null|xargs); st=$(cat $d/device/state 2>/dev/null); hold=$(ls $d/holders 2>/dev/null|xargs); echo "$s $h $ser [$mdl] state=$st holders=$hold"; done
dmsetup ls
for m in mpatha mpathb mpathc; do echo "-- $m $(readlink -f /dev/mapper/$m) uuid=$(dmsetup info -c --noheadings -o uuid $m)"; done
multipath -ll mpatha
