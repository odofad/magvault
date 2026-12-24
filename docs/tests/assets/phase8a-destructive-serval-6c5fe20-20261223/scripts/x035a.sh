date -u +%T; timedatectl | grep "Time zone"
install -d -m 0755 /run/systemd/system/magvault-snapshots.timer.d
printf '[Timer]\nOnCalendar=\nOnCalendar=*-*-* 17:58:30\n' > /run/systemd/system/magvault-snapshots.timer.d/test.conf
cat /run/systemd/system/magvault-snapshots.timer.d/test.conf
systemctl daemon-reload; systemctl restart magvault-snapshots.timer; echo rc=$?
systemctl list-timers magvault-snapshots.timer --no-pager | head -2
