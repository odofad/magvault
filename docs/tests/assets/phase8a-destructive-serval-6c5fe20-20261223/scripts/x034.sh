H=wildraid/magvault/mags@magvault-auto-20261223-175338
date -u +%T; echo "\$ zfs hold mvtest $H"; zfs hold mvtest $H; echo rc=$?; zfs holds $H
for i in 11 12; do sleep 2; t=$(date -u +%T); systemctl start magvault-snapshots.service; echo "run $i $t rc=$?"; for ds in mags proxies; do echo "  $ds: $(zfs list -H -t snapshot -o name -r wildraid/magvault/$ds | grep -c @magvault-auto-) auto"; done; zfs list -H -o name,userrefs $H; done
journalctl -u magvault-snapshots.service --since "-30s" --no-pager -o short-iso | grep magvault-helper | cut -c1-200
zfs list -t snapshot -o name,used,userrefs -s creation -r wildraid/magvault/mags
