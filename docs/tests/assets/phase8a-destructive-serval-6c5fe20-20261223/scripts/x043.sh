cd /; M=20110501_Lake-Natron_VG20_video_5863d4e2-7e5d-4950-bb40-24b4c517dd23; F=/srv/magvault/mags/$M/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS
SNAP=/srv/magvault/mags/.zfs/snapshot/magvault-auto-20261223-175937/$M/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS
date -u +%T; stat -c '%i %s %y %U:%G %a %n' $F; sha256sum $F $SNAP
SZ=$(stat -c %s $F); OFF=$((SZ/2)); B=$(od -An -tx1 -j $OFF -N1 $F | tr -d ' '); echo "offset $OFF byte $B"
NB=$(printf '%02x' $(( 0x$B ^ 0xff ))); echo "\$ printf '\\x$NB' | dd of=$F bs=1 seek=$OFF count=1 conv=notrunc"
printf "\\x$NB" | dd of=$F bs=1 seek=$OFF count=1 conv=notrunc status=none; echo rc=$?
od -An -tx1 -j $OFF -N1 $F; stat -c '%i %s %y %U:%G %a %n' $F; sha256sum $F
echo "\$ magvault reconcile M --verify-hashes"; sudo -n -u magvault -i magvault reconcile $M --verify-hashes 2>&1; echo rc=$?
echo "== copy back as magvault"; echo "\$ [magvault] cp --preserve=mode,timestamps <snapshot>/…/00000.MTS <mag>/…/00000.MTS"
sudo -n -u magvault bash -c "cd /; cp --preserve=mode,timestamps $SNAP $F"; echo rc=$?
stat -c '%i %s %y %U:%G %a %n' $F; sha256sum $F
echo "\$ magvault reconcile M --verify-hashes"; sudo -n -u magvault -i magvault reconcile $M --verify-hashes 2>&1; echo rc=$?
sleep 2; cat /run/magvault/health; awk '$0>="2026-12-23T18:03"' /srv/magvault/logs/2026-12-23.log | cut -c1-230
