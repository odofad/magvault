D=/srv/magvault/mags/$1; end=$((SECONDS+300)); echo "watch $1 start $(date -u +%T.%N|cut -c1-12)"
while [ $SECONDS -lt $end ]; do
  for x in /srv/magvault/mags/.pulling-* /srv/magvault/mags/.incoming/.pull*; do [ -e "$x" ] && { echo "seen $x $(date -u +%T.%N|cut -c1-12)"; }; done 2>/dev/null | sort -u | head -2
  if [ -d $D ]; then echo "--- $(date -u +%T.%N|cut -c1-12) back: $(stat -c '%a %U:%G' $D)"; sudo -n -u mvtestreader bash -c "cd /; echo unreadable: [\$(find $D -type f ! -readable)]; find $D -type f -exec cat {} + | wc -c"; echo "read done $(date -u +%T.%N|cut -c1-12)"; break; fi
  sleep 0.1
done
