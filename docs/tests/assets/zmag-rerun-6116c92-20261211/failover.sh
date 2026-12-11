#!/bin/bash
# failover.sh: take mpatha's ACTIVE path offline via sysfs, restore on /tmp/mvrr-restore or after 240 s (always restores)
log=/tmp/mvrr-failover.log; : > $log
H=$(multipath -ll mpatha | awk '/status=active/{a=1;next} a && /[0-9]+:[0-9]+:[0-9]+:[0-9]+/{for(i=1;i<=NF;i++) if($i ~ /^[0-9]+:[0-9]+:[0-9]+:[0-9]+$/){print $i; exit}}')
[ -n "$H" ] || { echo "no active path found" >> $log; exit 1; }
S=/sys/class/scsi_device/$H/device/state
W=$(cat /sys/class/scsi_device/$H/device/wwid 2>/dev/null)
[ "$W" = "naa.5000cca05859fccc" ] || { echo "ABORT: $H wwid=$W" >> $log; exit 1; }
B=$(ls /sys/class/scsi_device/$H/device/block)
echo "$(date -u +%T.%N) active path $H ($B) wwid=$W" >> $log
rm -f /tmp/mvrr-restore
restore(){ echo running > $S; echo "$(date -u +%T.%N) echo running > $S -> state=$(cat $S)" >> $log; }
trap restore EXIT
trap 'exit 0' TERM INT HUP
echo offline > $S
echo "$(date -u +%T.%N) echo offline > $S -> state=$(cat $S)" >> $log
for i in $(seq 1 240); do [ -e /tmp/mvrr-restore ] && break; sleep 1; done
echo "$(date -u +%T.%N) restore requested (or 240 s cap)" >> $log
