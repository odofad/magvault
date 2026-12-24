cd /; Z=$1; M=$2; D=/mnt/zmags/$Z/mags/$M; ls -d $D || exit 1
sudo -n -u magvault -i magvault zmags show $Z 2>&1 | head -8
U=$(echo $M | grep -oE '[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$')
sqlite3 -readonly /srv/magvault/db/magvault.sqlite "select relative_path, sha256 from files where mag_id='$U'" | { ok=0; bad=0; while IFS='|' read p h; do a=$(sha256sum "$D/$p" | cut -d' ' -f1); [ "$a" = "$h" ] && ok=$((ok+1)) || { bad=$((bad+1)); echo "DIFF $p"; }; done; echo "$M on $Z: $ok same, $bad different"; }
