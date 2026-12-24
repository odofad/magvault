cd /; sudo -n -u magvaultreader sh -c '
t(){ lbl="$1"; shift; out=$("$@" 2>&1); rc=$?; echo "rc=$rc  $lbl :: $(echo "$out" | head -1 | cut -c1-150)"; }
B=/srv/magvault; E=$B/event_folder; M=20261127_Lake-Natron_A7III_video_c890102f-7167-4d08-b15c-f6f0a55ddde1
for p in $B/mags $B/mags/$M $B/proxies $B/proxies/db $B/bins $B/bins/R05-Ev $E/events $E/readers $E/library; do
  t "mkdir $p/mvtest-y" mkdir $p/mvtest-y
  t "setfacl $p" setfacl -m u:magvaultreader:rwx $p
done
t "setfacl N3 file" setfacl -m u:magvaultreader:rw $B/mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML
t "chmod -R mags" chmod -R 777 $B/mags
'
find /srv/magvault -name "mvtest-*" 2>/dev/null; echo found-done
