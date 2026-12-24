source $R/k.env; H=magvaultreader@127.0.0.1; KC="$(Kx cuda)"; X=$O/r063; mkdir -p $X
t(){ echo "### $1"; shift; timeout 60 "$@" </dev/null 2>&1 | head -5 | cut -c1-220; echo "exit ${PIPESTATUS[0]}"; }
t "events/" rsync -a -e "$KC" $H:events/ $X/a/
t "exports/" rsync -a -e "$KC" $H:exports/ $X/b/
t "catalogue-people/" rsync -a -e "$KC" $H:catalogue-people/ $X/c/
t "/etc/passwd" rsync -a -e "$KC" $H:/etc/passwd $X/d
t "mags/../db/" rsync -a -e "$KC" $H:mags/../db/ $X/e/
t "mags/../../config/" rsync -a -e "$KC" $H:mags/../../config/ $X/f/
t "proxies/../../db/" rsync -a -e "$KC" $H:proxies/../../db/ $X/g/
t "{mags,/etc}/" rsync -a -e "$KC" "$H:{mags,/etc}/" $X/h/
t "two folders" rsync -a -e "$KC" $H:mags/x/ $H:proxies/y/ $X/i/
t "two folders (one arg)" rsync -a -e "$KC" "$H:mags/ proxies/" $X/j/
t "catalogue/../library/" rsync -a -e "$KC" $H:catalogue/../library/ $X/k/
echo "== what arrived:"; find $X -type f | head
