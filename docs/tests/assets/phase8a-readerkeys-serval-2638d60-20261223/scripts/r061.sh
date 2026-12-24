source $R/k.env; H=magvaultreader@127.0.0.1; KC="$(Kx cuda)"
t(){ echo "### $1"; shift; timeout 20 "$@" </dev/null 2>&1 | head -6 | cut -c1-220; echo "exit ${PIPESTATUS[0]}"; }
t "no command" $KC -T $H
t "no command, tty" $KC -tt $H
t "id" $KC $H id
t "sh -c id" $KC $H sh -c id
t "bash -i" $KC $H bash -i
t "-tt id" $KC -tt $H id
t "magvault keys" $KC $H magvault keys
t "folders; id" $KC $H 'folders; id'
t "line break" $KC $H "$(printf 'folders\nid')"
t "sftp" sftp -b /dev/null -P 7022 -i $KEYS/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=$KEYS/known -o BatchMode=yes $H
t "scp from (sftp mode)" scp -P 7022 -i $KEYS/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=$KEYS/known -o BatchMode=yes $H:mags/x $O/scpx
t "scp from (-O)" scp -O -P 7022 -i $KEYS/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=$KEYS/known -o BatchMode=yes $H:mags/x $O/scpx
echo hi > $O/up.txt
t "scp to (sftp mode)" scp -P 7022 -i $KEYS/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=$KEYS/known -o BatchMode=yes $O/up.txt $H:mags/up.txt
t "scp to (-O)" scp -O -P 7022 -i $KEYS/cuda -o IdentitiesOnly=yes -o ControlPath=none -o UserKnownHostsFile=$KEYS/known -o BatchMode=yes $O/up.txt $H:mags/up.txt
