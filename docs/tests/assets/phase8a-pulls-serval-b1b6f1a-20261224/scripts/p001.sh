set -u; C=b1b6f1a; B=/home/magvault/backup-20261224-pre$C; DB=/srv/magvault/db/magvault.sqlite; CF=/home/magvault/config
cd /; date -u +%FT%TZ
[ -e $B ] && { echo "$B exists"; exit 1; }
echo "== P00.1 backup"
install -d -o magvault -g magvault -m 0700 $B
cp -a /usr/local/bin/magvault /usr/lib/magvault/magvault-helper $B/; cp -a $CF $B/config; cp -a /etc/magvault $B/etc-magvault
cp -a /etc/systemd/system/magvault-serve.service /etc/systemd/system/magvault-serve.service.d $B/ 2>&1
sudo -u magvault sqlite3 -cmd ".timeout 20000" $DB ".backup $B/magvault.sqlite"; chown magvault:magvault $B/magvault.sqlite
sqlite3 -readonly $B/magvault.sqlite "pragma integrity_check; select 'schema|'||value from meta where key='schema_version'"
ls -la $B; sha256sum $B/magvault.sqlite $B/magvault $B/magvault-helper
date -u +%FT%TZ
