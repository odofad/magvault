cd /; H="env SUDO_UID=1001 /usr/lib/magvault/magvault-helper"; date -u +%T
S0=$(sha256sum /etc/magvault/snapshots.conf /etc/systemd/system/magvault-snapshots.service /etc/systemd/system/magvault-snapshots.timer); echo "$S0"; stat -c '%y %n' /etc/magvault/snapshots.conf
N0=$(zfs list -H -t snapshot -o name -r wildraid/magvault | sort | md5sum)
for a in "/srv/magvault/db /srv/magvault/proxies" "/srv/magvault/event_folder /srv/magvault/proxies" "/srv/magvault/mags /srv/magvault/event_folder" "/etc /srv/magvault/proxies" "/srv/magvault/mags /etc" "/srv/magvault/mags/../db /srv/magvault/proxies" "/srv/magvault/mags/.incoming /srv/magvault/proxies" "/mnt/zmags/zmag-02 /srv/magvault/proxies"; do
  echo "\$ magvault-helper snapshots-setup $a"; $H snapshots-setup $a 2>&1; echo rc=$?; done
S1=$(sha256sum /etc/magvault/snapshots.conf /etc/systemd/system/magvault-snapshots.service /etc/systemd/system/magvault-snapshots.timer); [ "$S0" = "$S1" ] && echo "conf and units unchanged"; stat -c '%y %n' /etc/magvault/snapshots.conf
N1=$(zfs list -H -t snapshot -o name -r wildraid/magvault | sort | md5sum); [ "$N0" = "$N1" ] && echo "snapshots unchanged"
