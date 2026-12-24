cd /; M=20110501_Lake-Natron_VG20_video_5863d4e2-7e5d-4950-bb40-24b4c517dd23; P=/srv/magvault/proxies/db/$M/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS.mp4
date -u +%T; stat -c '%i %s %y %U:%G %a %n' $P; sha256sum $P
echo "\$ rm $P"; rm -- $P; echo rc=$?; ls $P 2>&1
for c in "reconcile $M" "reconcile $M --verify-hashes" "status"; do echo "\$ magvault $c"; sudo -n -u magvault -i magvault $c 2>&1 | tail -6; echo rc=$?; done
sleep 20; echo "== after 20 s"; ls -l $P 2>&1; cat /run/magvault/health; awk '$0>="2026-12-23T18:03:30"' /srv/magvault/logs/2026-12-23.log | cut -c1-230
