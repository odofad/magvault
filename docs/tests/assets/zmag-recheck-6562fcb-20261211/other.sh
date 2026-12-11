date -u
sha256sum /etc/multipath.conf
grep -h zmag_auto_backup /home/magvault/config/magvault.conf
lsblk -o NAME,SERIAL,SIZE,PARTUUID,LABEL,FSTYPE | grep -A2 -E "Z9J0A0X7FKRE|99C0A015FKRE|99Q0A09JFKRE|5930A070FKRE"
zpool list
zpool status wildraid | sed -n '1,3p'
multipath -ll mpatha
echo "-- mpathb: $(dmsetup info -c --noheadings -o name,uuid,open mpathb) slaves=$(ls /sys/block/$(basename $(readlink -f /dev/mapper/mpathb))/slaves | xargs)"
systemctl is-active magvault-serve multipathd
ls -la /mnt/zmags
