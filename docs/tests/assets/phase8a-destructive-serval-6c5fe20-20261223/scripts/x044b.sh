cd /; M=20110501_Lake-Natron_VG20_video_5863d4e2-7e5d-4950-bb40-24b4c517dd23; P=/srv/magvault/proxies/db/$M/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS.mp4
SP=/srv/magvault/proxies/.zfs/snapshot/magvault-auto-20261223-175937/db/$M/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS.mp4
sqlite3 -readonly "file:/srv/magvault/event_folder/readers/catalogue-1.sqlite?immutable=1" "select p.path,p.status from proxies p join clips c on c.uuid=p.clip_uuid where c.mag_uuid like '5863d4e2%'" 2>&1
date -u +%T; echo "\$ [magvault] cp -p <snapshot>/…/00000.MTS.mp4 <proxies>/…/"; sudo -n -u magvault bash -c "cd /; cp -p $SP $P"; echo rc=$?
stat -c '%i %s %y %U:%G %a %n' $P; sha256sum $P; getfacl -p $P | grep -v '^#'
sudo -n -u mvtestreader head -c 4 $P >/dev/null && echo "mvtestreader reads it"
