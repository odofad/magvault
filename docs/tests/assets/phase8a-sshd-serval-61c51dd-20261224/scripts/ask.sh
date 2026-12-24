# ask ACCOUNT MAG REASON : the SOP's commands (read-access.md, "Let it ask for cold mags"), as ACCOUNT
ask(){ ssh serval "sudo -u $1 sh -c '
ef=/srv/magvault/event_folder; me=\$(id -un); id=\$(cat /proc/sys/kernel/random/uuid)
printf \"format: magvault-request/1\nrequest_id: %s\naction: mag-pull\nmag: %s\nreason: %s\n\" \\
  \"\$id\" \"$2\" \"$3\" > \"\$ef/inbox/\$me/\$id.tmp\"
mv \"\$ef/inbox/\$me/\$id.tmp\" \"\$ef/inbox/\$me/\$id.req\"
sleep 3; cat \"\$ef/answers/\$me/\$id.result\"
'"; }
# raw ACCOUNT BODY : write BODY (printf format with request_id as %s) as a request of ACCOUNT, the SOP's way
raw(){ ssh serval "sudo -u $1 sh -c '
ef=/srv/magvault/event_folder; me=\$(id -un); id=\$(cat /proc/sys/kernel/random/uuid)
printf \"$2\" \"\$id\" > \"\$ef/inbox/\$me/\$id.tmp\"
mv \"\$ef/inbox/\$me/\$id.tmp\" \"\$ef/inbox/\$me/\$id.req\"
sleep 3; cat \"\$ef/answers/\$me/\$id.result\"
'"; }
