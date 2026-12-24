cd /; H="env SUDO_UID=1001 /usr/lib/magvault/magvault-helper"; HS=wildraid/magvault/mags@magvault-auto-20261223-175338; DBS=wildraid/magvault/db@magvault-auto-20261201-024000
date -u +%T; zfs holds $HS
echo "\$ magvault-helper snapshots-clear $HS"; $H snapshots-clear $HS 2>&1; echo rc=$?; zfs list -H -o name,userrefs $HS
echo "\$ zfs release mvtest $HS"; zfs release mvtest $HS; echo rc=$?; zfs holds $HS; zfs list -H -o name,userrefs $HS
zfs list -H -t snapshot -o name -r wildraid/magvault | sort > /tmp/x074-before.txt
echo "\$ zfs destroy $DBS"; zfs destroy $DBS; echo rc=$?
zfs list -H -t snapshot -o name -r wildraid/magvault | sort > /tmp/x074-after.txt; diff /tmp/x074-before.txt /tmp/x074-after.txt; rm -f /tmp/x074-*.txt
zfs list -t snapshot -o name,used,userrefs -r wildraid/magvault/db wildraid/magvault/mags
