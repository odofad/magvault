sleep 6
others0=$(zfs list -H -t snapshot -o name -r wildraid/magvault | grep -v '@magvault-auto-' | sort | md5sum)
echo "others before: $(zfs list -H -t snapshot -o name -r wildraid/magvault | grep -vc '@magvault-auto-') $others0"
for i in 3 4 5 6 7 8 9 10; do
  t=$(date -u +%T); systemctl start magvault-snapshots.service; rc=$?
  for ds in mags proxies; do n=$(zfs list -H -t snapshot -o name -s creation wildraid/magvault/$ds | grep -c '@magvault-auto-'); echo "run $i $t rc=$rc $ds: $n auto, newest $(zfs list -H -t snapshot -o name -s creation wildraid/magvault/$ds | grep '@magvault-auto-' | tail -1 | cut -d@ -f2), oldest $(zfs list -H -t snapshot -o name -s creation wildraid/magvault/$ds | grep '@magvault-auto-' | head -1 | cut -d@ -f2)"; done
  o=$(zfs list -H -t snapshot -o name -r wildraid/magvault | grep -v '@magvault-auto-' | sort | md5sum); [ "$o" = "$others0" ] || echo "OTHERS CHANGED at run $i"
  echo "   serve $(systemctl is-active magvault-serve) pid $(systemctl show -p MainPID --value magvault-serve)"
  sleep 3
done
echo "== journal"; journalctl -u magvault-snapshots.service --since "2026-12-23 17:53:30" --no-pager -o short-iso | grep -v "Starting\|Deactivated\|Finished" | cut -c1-260
echo "== left"; zfs list -t snapshot -o name,creation,used -s creation -r wildraid/magvault/mags wildraid/magvault/proxies
