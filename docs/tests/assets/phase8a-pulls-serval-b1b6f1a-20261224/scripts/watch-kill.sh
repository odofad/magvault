# on serval, as root: wait (up to 180 s) for a .pull- folder of W3 in mags/.incoming, let it grow a little, then kill -9 serve's main process
W=e3a47b72; end=$(( $(date +%s) + 180 ))
while [ $(date +%s) -lt $end ]; do
  d=$(ls -a /srv/magvault/mags/.incoming 2>/dev/null | grep "^\.pull-.*$W" | head -1)
  if [ -n "$d" ]; then
    sleep 1; sz=$(du -sb "/srv/magvault/mags/.incoming/$d" | cut -f1)
    pid=$(systemctl show -p MainPID --value magvault-serve)
    kill -9 $pid; echo "$(date -u +%T.%N) killed serve pid $pid during $d ($sz bytes in it)"; exit 0
  fi
  sleep 0.05
done
echo "no pull folder seen"
