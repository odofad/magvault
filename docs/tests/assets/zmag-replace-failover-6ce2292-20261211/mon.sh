#!/bin/bash
# mon.sh: every 2 s for up to 420 s, record multipath -ll mpatha, zpool status zmag-09 and kernel lines
out=/tmp/mvrf-mon.log; : > $out
for i in $(seq 1 210); do
  [ -e /tmp/mvrf-mon-stop ] && break
  { echo "=== $(date -u +%T)"; multipath -ll mpatha; zpool status zmag-09 | sed -n '2,3p;/raidz1/,/^$/p'; } >> $out 2>&1
  sleep 2
done
