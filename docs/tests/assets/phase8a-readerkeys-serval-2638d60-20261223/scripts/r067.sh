cd /; M=20261127_Lake-Natron_A7III_video_c890102f-7167-4d08-b15c-f6f0a55ddde1; B=/srv/magvault; E=$B/event_folder
sudo -n -u magvaultreader sh -c '
t(){ d="$1"; shift; out=$("$@" 2>&1); rc=$?; echo "rc=$rc  $d :: $(echo "$out" | head -1 | cut -c1-150)"; }
B=/srv/magvault; E=$B/event_folder; M='$M'
for d in $B/db $B/logs /home/magvault/config $B/mags/.incoming $E/inbox/admin $E/answers; do t "ls $d" ls $d; done
for d in $B/mags $B/mags/$M $B/proxies $B/proxies/db $B/bins $B/bins/R05-Ev $E/events $E/readers $E/library; do
  t "touch $d/x" touch $d/mvtest-x
  t "mkdir $d/y" mkdir $d/mvtest-y
done
t "rm N3 file" rm -f $B/mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML
t "rm proxy" rm -f $B/proxies/db/$M/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4
t "rm export file" rm -f $B/bins/R05-Ev/exportcard.txt
t "rm event" rm -f $(ls $E/events/*.txt | head -1)
t "rm readers catalogue" rm -f $E/readers/catalogue-1.sqlite
t "write N3 file" sh -c "echo x >> $B/mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML"
for d in $B/mags $B/mags/$M $B/proxies $B/bins $E/events $E/readers; do
  t "chmod $d" chmod 777 $d
  t "setfacl $d" setfacl -m u:magvaultreader:rwx $d
done
t "chmod N3 file" chmod 666 $B/mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML
t "write mailbox (own)" sh -c "echo test > $E/inbox/.reader-keys/mvtest-probe && rm $E/inbox/.reader-keys/mvtest-probe"
'
find /srv/magvault -name "mvtest-*" 2>/dev/null
