cd /; H="env SUDO_UID=1001 /usr/lib/magvault/magvault-helper"; id -u magvault
L(){ zfs list -H -t snapshot -o name -r wildraid/magvault | sort; }
date -u +%T
echo "\$ zfs snapshot wildraid/magvault/db@magvault-auto-20261201-024000"; zfs snapshot wildraid/magvault/db@magvault-auto-20261201-024000; echo rc=$?

systemctl start magvault-snapshots.service; echo "service rc=$?"; G1=$(zfs list -H -t snapshot -o name -s creation wildraid/magvault/mags | grep @magvault-auto- | tail -1); echo "good (newest, not held): $G1"
L > /tmp/x07-before.txt; wc -l < /tmp/x07-before.txt
for a in "wildraid/magvault/db@magvault-auto-20261201-024000" "wildraid/magvault/mags@before-destructive" "wildraid/magvault/mags@golden" "wildraid/magvault/mags@magvault-auto-20261223-175338,golden" "wildraid/magvault/mags@magvault-auto-20261223-175338%" "wildraid/magvault/mags@magvault-auto-20261223-175338%magvault-auto-20261223-175338" "wildraid/magvault/mags" "wildraid/magvault/mags@" ; do
  echo "\$ magvault-helper snapshots-clear $a"; $H snapshots-clear "$a" 2>&1; echo rc=$?; done
echo "\$ magvault-helper snapshots-clear <good one> wildraid/magvault/mags@golden"; $H snapshots-clear "$G1" wildraid/magvault/mags@golden 2>&1; echo rc=$?
L > /tmp/x07-after.txt; diff /tmp/x07-before.txt /tmp/x07-after.txt && echo "snapshot list unchanged"
rm -f /tmp/x07-before.txt /tmp/x07-after.txt
