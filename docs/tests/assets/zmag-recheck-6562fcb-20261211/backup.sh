set -e
B=/home/magvault/backup-20261211-pre6562fcb
date -u
[ -e $B ] && { echo "exists already"; exit 1; }
sudo -u magvault mkdir -p $B/etc-magvault
cp -p /usr/local/bin/magvault $B/magvault.6116c92
cp -p /usr/lib/magvault/magvault-helper $B/magvault-helper.6116c92
chown magvault:magvault $B/magvault.6116c92 $B/magvault-helper.6116c92
cp -a /home/magvault/config $B/config
cp -a /etc/magvault/. $B/etc-magvault/; chown -R magvault:magvault $B/etc-magvault
sudo -u magvault sqlite3 /srv/magvault/db/magvault.sqlite ".backup $B/magvault.sqlite"
sqlite3 -readonly $B/magvault.sqlite "pragma integrity_check"
sqlite3 -readonly $B/magvault.sqlite "select value from meta where key='schema_version'"
zfs snapshot wildraid/magvault/db@pre-6562fcb
zfs list -t snapshot -o name,creation wildraid/magvault/db | grep pre-6562fcb
ls -laR $B
sha256sum $B/magvault.6116c92 $B/magvault-helper.6116c92 /usr/local/bin/magvault /usr/lib/magvault/magvault-helper
ls /home/magvault/*.sqlite 2>&1 || true
