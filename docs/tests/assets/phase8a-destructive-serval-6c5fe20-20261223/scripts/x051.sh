cd /; date -u +%T; df -B1 --output=avail /home | tail -1 | awk '{printf "home avail %.1f GB\n", $1/1e9}'
A=$(df -B1 --output=avail /home | tail -1); [ $A -gt 12000000000 ] || { echo "less than 12 GB free: stop"; exit 1; }
losetup -a | grep -c mvloops
install -d -o serval -g serval -m 0755 /home/serval/mvloops
for i in 1 2 3; do truncate -s 3G /home/serval/mvloops/zl$i.img; done
ls -ls /home/serval/mvloops
for i in 1 2 3; do L=$(losetup -f --show /home/serval/mvloops/zl$i.img); echo "zl$i -> $L"; done
losetup -a | grep mvloops
echo "\$ install -o root -m 0644 /dev/null /etc/magvault/allow-loop-devices"; install -o root -m 0644 /dev/null /etc/magvault/allow-loop-devices; echo rc=$?; ls -l /etc/magvault/allow-loop-devices
echo "\$ [magvault] magvault zmags drives"; sudo -n -u magvault -i magvault zmags drives 2>&1; echo rc=$?
df -h /home | tail -1
