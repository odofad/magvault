set -u
B=/srv/magvault
T=${T:-/root}
snap(){ find $B/mags $B/proxies $B/bins $B/event_folder -printf '%p %s %T@ %m %u %g\n' 2>/dev/null | sort; getfacl -R -p $B/mags $B/proxies $B/bins $B/event_folder 2>/dev/null | md5sum; }
snap > /root/x101-before.txt
for u in mvtestreader magvaultclient; do
  echo "== $u $(date -u +%T)"
  sudo -u $u bash -c '
    B=/srv/magvault
    for d in mags proxies bins event_folder/readers; do
      rm -rf $B/$d/* $B/$d/.[!.]* 2>&1 | sort | uniq -c | sed "s/^/rm $d: /" | cut -c1-200 | tail -3
      echo "rm $d rc ${PIPESTATUS[0]}"
      find $B/$d -mindepth 1 -delete 2>&1 | wc -l | sed "s/^/find-delete $d errors: /"
      setfacl -R -m u:$(id -un):rwx $B/$d 2>&1 | wc -l | sed "s/^/setfacl $d errors: /"
      chmod -R 777 $B/$d 2>&1 | wc -l | sed "s/^/chmod $d errors: /"
    done'
done
snap > /root/x101-after.txt
echo "== diff"; diff /root/x101-before.txt /root/x101-after.txt | head -40; echo "diff lines $(diff /root/x101-before.txt /root/x101-after.txt | wc -l)"; wc -l /root/x101-before.txt
rm -f /root/x101-before.txt /root/x101-after.txt
