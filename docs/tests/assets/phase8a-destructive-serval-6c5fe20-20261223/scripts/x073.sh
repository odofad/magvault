cd /; H="env SUDO_UID=1001 /usr/lib/magvault/magvault-helper"; C=/etc/magvault/snapshots.conf; date -u +%T
echo "\$ chmod 666 $C"; chmod 666 $C; stat -c '%a %U:%G %n' $C
echo "\$ systemctl start magvault-snapshots.service"; systemctl start magvault-snapshots.service; echo rc=$?; systemctl show -p Result magvault-snapshots.service
journalctl -u magvault-snapshots.service --since -10s --no-pager -o short-iso | grep -v "Starting\|Finished" | cut -c1-220
G=$(zfs list -H -t snapshot -o name -s creation wildraid/magvault/mags | grep @magvault-auto- | tail -1)
echo "\$ magvault-helper snapshots-clear $G"; $H snapshots-clear $G 2>&1; echo rc=$?
echo "\$ magvault-helper snapshots-take"; $H snapshots-take 2>&1; echo rc=$?
zfs list -H -t snapshot -o name -r wildraid/magvault | grep -c @magvault-auto-
echo "\$ chmod 0644 $C"; chmod 0644 $C; stat -c '%a %U:%G %n' $C; sleep 1
echo "\$ systemctl start magvault-snapshots.service"; systemctl reset-failed magvault-snapshots.service 2>/dev/null; systemctl start magvault-snapshots.service; echo rc=$?; systemctl show -p Result magvault-snapshots.service
journalctl -u magvault-snapshots.service --since -5s --no-pager -o short-iso | grep helper | cut -c1-220
