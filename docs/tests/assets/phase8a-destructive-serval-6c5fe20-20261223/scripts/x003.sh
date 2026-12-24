set -u; cd /; DB=/srv/magvault/db/magvault.sqlite; CF=/home/magvault/config; date -u +%FT%TZ
echo "== build"; magvault --version; sha256sum /usr/local/bin/magvault /usr/lib/magvault/magvault-helper; systemctl is-active magvault-serve; systemctl show -p MainPID -p NRestarts magvault-serve
P(){ echo "\$ [magvault] magvault $*"; sudo -n -u magvault -i magvault "$@" 2>&1; echo "rc=$?"; }
P mags; P projects --all; P exports; P zmags; P zmags mags; P reconcile --all; P readers
sqlite3 -readonly -cmd ".timeout 5000" $DB "select 'mags|'||count(*) from mags; select 'mags by status|'||status||'|'||count(*) from mags group by status; select 'projects|'||count(*) from projects; select 'clips|'||count(*) from clips; select 'files|'||count(*) from files; select 'jobs|'||count(*) from encoder_jobs; select 'exports|'||count(*) from exports; select 'placements|'||count(*) from placements;"
echo "== zfs space"; zfs list -o space -r wildraid/magvault
echo "== quotas"; zfs get -H -o name,property,value quota wildraid wildraid/magvault wildraid/magvault/mags wildraid/magvault/bins wildraid/magvault/proxies
echo "== snapshots"; zfs list -t snapshot -o name,creation,used,userrefs -r wildraid/magvault
echo "== losetup -a"; losetup -a; echo "losetup rc=$?"
echo "== timers"; systemctl list-timers --all --no-pager
echo "== snapshot units/conf"; ls -l /etc/magvault/ /etc/systemd/system/magvault-snapshots.* /run/systemd/system/magvault-snapshots.timer.d 2>&1
echo "== sshd, sudoers"; sha256sum /home/magvaultclient/.ssh/authorized_keys /etc/ssh/sshd_config /etc/ssh/sshd_config.d/* /etc/sudoers.d/*
echo "== accounts"; getent passwd | awk -F: '$3>=900 && $3<65534' | cut -d: -f1,3,7; getent group | grep magvault
echo "== health"; cat /run/magvault/health
L=/srv/magvault/logs/$(date -u +%F).log; echo "== log today: lines $(wc -l < $L), WARN/ERROR $(grep -cE '^\S+\s+(WARN|ERROR)' $L)"; tail -1 $L | cut -c1-150
echo "== sudo failures of magvault today"; journalctl --since today -o short-iso 2>/dev/null | grep -E 'pam_unix\(sudo:auth\): authentication failure.*user=magvault' | wc -l
echo "== df"; df -h /home /
echo "== dmesg SATA"; dmesg | grep -iE 'ata[0-9]+' | tail -20; echo "error-ish: $(dmesg | grep -iE 'ata[0-9].*(error|fail|reset|exception)' | wc -l)"; dmesg | tail -1
date -u +%FT%TZ
