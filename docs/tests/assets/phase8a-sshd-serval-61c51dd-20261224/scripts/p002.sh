set -u; cd /; DB=/srv/magvault/db/magvault.sqlite; date -u +%FT%TZ
echo "== build"; magvault --version; sha256sum /usr/local/bin/magvault /usr/lib/magvault/magvault-helper; ls -l /usr/local/bin/magvault /usr/lib/magvault/magvault-helper; systemctl is-active magvault-serve; systemctl show -p MainPID magvault-serve
M(){ echo "\$ [magvault] magvault $*"; sudo -n -u magvault -i magvault "$@" 2>&1; echo "rc=$?"; }
M mags; M exports; M zmags; M zmags bin; M zmags pulls; M keys; M readers; M snapshots; M status --check
echo "== passwd/group"; getent passwd | grep -iE 'magvault|mvtest'; getent group | grep -iE 'magvault|mvtest'; for u in mvtestask mvtestread mvtestother magvaultreader; do id $u; done
echo "== acl"; E=/srv/magvault/event_folder; getfacl -p $E $E/inbox $E/answers 2>&1; for d in $E $E/inbox $E/answers; do echo "-- ls $d"; ls -la $d 2>&1; done; find $E/inbox $E/answers -printf '%m %u:%g %p\n' 2>&1
echo "== quotas"; zfs get -H -o name,value quota wildraid/magvault/mags wildraid/magvault/bins
echo "== snapshots"; zfs list -H -t snapshot -o name,userrefs -r wildraid/magvault | sort | md5sum; zfs list -H -t snapshot -o name -r wildraid/magvault | grep -vc magvault-auto
echo "== health"; cat /run/magvault/health
echo "== magvault.conf"; ls -l /home/magvault/config/magvault.conf; cat /home/magvault/config/magvault.conf
echo "== allow-loop"; ls -l /etc/magvault/; ls -la /home/serval/mvloops 2>&1; losetup -a
L=/srv/magvault/logs/$(date -u +%F).log; echo "== log today: lines $(wc -l < $L), WARN/ERROR $(grep -cE '^\S+\s+(WARN|ERROR)' $L)"
echo "== sudo failures of magvault today"; journalctl --since today -o short-iso 2>/dev/null | grep -cE 'pam_unix\(sudo:auth\): authentication failure.*user=magvault'
echo "== S00.3 sha"; sha256sum /etc/ssh/sshd_config /etc/ssh/sshd_config.d/* /etc/sudoers.d/* /etc/multipath.conf /home/magvaultclient/.ssh/authorized_keys
echo "== S00.4"; systemctl is-active mvtest-sshd ssh; ss -ltnp | grep -E ':7022|:22 '; rsync --version | head -1; ls -l /usr/bin/rrsync; ls -la /run/mvtest-sshd/ 2>&1; cat /run/mvtest-sshd/sshd_config
date -u +%FT%TZ
