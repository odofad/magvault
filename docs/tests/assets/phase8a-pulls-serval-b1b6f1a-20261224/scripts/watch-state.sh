# on serval: every second for 90 s, the state of W1 and W2 in the readers' catalogue, and the pull folders
for i in $(seq 90); do
  s=$(python3 -I -c "
import sqlite3
c=sqlite3.connect('file:/srv/magvault/event_folder/readers/catalogue-1.sqlite?immutable=1',uri=True)
print(' '.join(f'{f[33:41]}={s}' for f,s in c.execute(\"select folder,state from mags where folder like '%71b440a5%' or folder like '%c890102f%'\")))" 2>&1)
  echo "$(date -u +%T) $s $(ls -a /srv/magvault/mags/.incoming 2>/dev/null | grep -c '^\.pull-') pull-folder(s)"
  sleep 1
done
