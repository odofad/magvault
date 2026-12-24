cd /; N1=20110501_Lake-Natron_VG20_video_ca6919c6-d80b-4697-9fc1-8f998c5ef39c; D=/srv/magvault/mags/$N1
[ -n "$N1" ] && [ -d "$D" ] || { echo "no N1 folder"; exit 1; }
sqlite3 -readonly /srv/magvault/db/magvault.sqlite "select display_name from mags where folder='$N1'" 2>/dev/null || true
echo "== before"; stat -c '%a %U:%G %n' $D; find $D -printf '%i %s %T@ %u:%g %m %P\n' | sort -k7 > /tmp/n1-before.txt; cat /tmp/n1-before.txt; getfacl -p $D | grep -v '^#'
echo "== rm 17:59:51"; echo "\$ rm -rf $D"; rm -rf -- "$D"; echo rc=$?; ls -d $D 2>&1
