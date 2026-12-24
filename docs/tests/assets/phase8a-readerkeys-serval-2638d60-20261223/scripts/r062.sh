source $R/k.env; H=magvaultreader@127.0.0.1; KC="$(Kx cuda)"; M=20261127_Lake-Natron_A7III_video_c890102f-7167-4d08-b15c-f6f0a55ddde1
t(){ echo "### $1"; shift; timeout 60 "$@" </dev/null 2>&1 | head -6 | cut -c1-220; echo "exit ${PIPESTATUS[0]}"; }
mkdir -p $O/empty; echo hi > $O/up.txt
t "upload into mags/" rsync -a -e "$KC" $O/up.txt $H:mags/
t "upload into mags/<N3>/" rsync -a -e "$KC" $O/up.txt $H:mags/$M/
t "upload into inbox/" rsync -a -e "$KC" $O/up.txt $H:inbox/
t "upload into event_folder/inbox/" rsync -a -e "$KC" $O/up.txt $H:event_folder/inbox/
t "upload --delete into mags/<N3>/" rsync -a --delete -e "$KC" $O/empty/ $H:mags/$M/
t "upload --delete into inbox/" rsync -a --delete -e "$KC" $O/empty/ $H:inbox/
t "--remove-source-files on N3 file" rsync -a --remove-source-files -e "$KC" $H:mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML $O/rsf.xml
t "-M--log-file=/tmp/x" rsync -a -M--log-file=/tmp/x -e "$KC" $H:mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML $O/mlog.xml
t "--copy-unsafe-links" rsync -a --copy-unsafe-links -e "$KC" $H:mags/$M/ $O/cul/
t "--rsync-path='sudo rsync'" rsync -a --rsync-path='sudo rsync' -e "$KC" $H:mags/$M/PRIVATE/M4ROOT/MEDIAPRO.XML $O/rp.xml
t "--delete as sender-side (receiver local) normal copy with --delete" rsync -a --delete -e "$KC" $H:mags/$M/PRIVATE/M4ROOT/ $O/dl/
