# 200 requests at once, as mvtestask, the SOP's way; waits for all answers
ssh serval 'sudo -u mvtestask sh -c '"'"'
ef=/srv/magvault/event_folder; me=$(id -un); : > /dev/null
t0=$(date +%s.%N); echo "write start $(date -u +%T.%N)"
for i in $(seq 200); do id=$(cat /proc/sys/kernel/random/uuid)
printf "format: magvault-request/1\nrequest_id: %s\naction: mag-pull\nmag: nosuchmag200\nreason: p07.5 %s\n" "$id" "$i" > "$ef/inbox/$me/$id.tmp"
mv "$ef/inbox/$me/$id.tmp" "$ef/inbox/$me/$id.req"; done
echo "written $(date -u +%T.%N)"
while :; do n=$(ls $ef/inbox/$me | grep -c "\.req$"); [ "$n" = 0 ] && break; sleep 0.2; done
echo "inbox empty $(date -u +%T.%N)"
'"'"'; sudo ls /srv/magvault/event_folder/answers/mvtestask | wc -l'
