#!/bin/bash
# mon.sh: every 1 s for up to 420 s: multipath -ll mpatha, path states, zpool status zmag-10; plus a TUI pane capture (as magvault) per second
out=/tmp/mvrr-mon.log; : > $out; mkdir -p /tmp/mvrr-caps; chmod 755 /tmp/mvrr-caps; rm -f /tmp/mvrr-caps/*
for i in $(seq 1 420); do
  [ -e /tmp/mvrr-mon-stop ] && break
  t=$(date -u +%H%M%S.%N | cut -c1-10)
  { echo "=== $(date -u +%T.%N | cut -c1-12)"; multipath -ll mpatha | tail -4; echo "states: 4:0:0:0=$(cat /sys/class/scsi_device/4:0:0:0/device/state) 4:0:2:0=$(cat /sys/class/scsi_device/4:0:2:0/device/state)"; dmsetup status mpatha; zpool status zmag-10 | sed -n '2,3p;/raidz1/,/^$/p'; } >> $out 2>&1
  sudo -u magvault -H tmux capture-pane -p -e -t zmag > /tmp/mvrr-caps/$t.ansi 2>/dev/null
  sleep 1
done
