set -u; cd /; DB=/srv/magvault/db/magvault.sqlite; date -u +%FT%TZ
echo "== build"; magvault --version; sha256sum /usr/local/bin/magvault /usr/lib/magvault/magvault-helper; ls -l /usr/local/bin/magvault /usr/lib/magvault/magvault-helper; systemctl is-active magvault-serve; systemctl show -p MainPID magvault-serve
P(){ echo "\$ [magvault] magvault $*"; sudo -n -u magvault -i magvault "$@" 2>&1; echo "rc=$?"; }
P mags; P exports; P zmags; P keys; P readers; P snapshots; P status --check
echo "== passwd/group"; getent passwd | grep -i magvault; getent group | grep -i magvault
echo "== acl"; E=/srv/magvault/event_folder; getfacl -p $E $E/* $E/inbox 2>&1; ls -la $E $E/inbox
echo "== quotas"; zfs get -H -o name,value quota wildraid/magvault/mags wildraid/magvault/bins
echo "== snapshots"; zfs list -H -t snapshot -o name,userrefs -r wildraid/magvault | sort | md5sum; zfs list -H -t snapshot -o name -r wildraid/magvault | grep -vc magvault-auto
echo "== health"; cat /run/magvault/health
L=/srv/magvault/logs/$(date -u +%F).log; echo "== log today: lines $(wc -l < $L), WARN/ERROR $(grep -cE '^\S+\s+(WARN|ERROR)' $L)"
echo "== sudo failures of magvault today"; journalctl --since today -o short-iso 2>/dev/null | grep -cE 'pam_unix\(sudo:auth\): authentication failure.*user=magvault'
echo "== R00.3 sha"; sha256sum /etc/ssh/sshd_config /etc/ssh/sshd_config.d/* /etc/sudoers.d/* /home/magvaultclient/.ssh/authorized_keys
echo "== R00.4"; systemctl is-active mvtest-sshd ssh; ss -ltnp | grep -E ':7022|:22 '; rsync --version | head -1; ls -l /usr/bin/rrsync; ls -la /run/mvtest-sshd/ 2>&1
date -u +%FT%TZ
