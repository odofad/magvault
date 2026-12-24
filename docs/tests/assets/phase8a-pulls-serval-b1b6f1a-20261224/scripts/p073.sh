E=/srv/magvault/event_folder; I=$E/inbox/mvtestask; A=$E/answers/mvtestask
u(){ cat /proc/sys/kernel/random/uuid; }
req(){ printf 'format: magvault-request/1\nrequest_id: %s\naction: mag-pull\nmag: nosuchmag\nreason: %s\n' "$1" "$2"; }
date -u +%T
echo "## by somebody else, moved in"; id1=$(u); sudo -u mvtestread sh -c "cd /tmp && printf x > /tmp/mvtest-$id1.req; mv /tmp/mvtest-$id1.req $I/$id1.req" 2>&1; sudo -u mvtestread rm -f /tmp/mvtest-$id1.req
echo "## hard link to /etc/hostname"; id2=$(u); sudo -u mvtestask ln /etc/hostname $I/$id2.req 2>&1
echo "## own file, then hard link to it"; id3=$(u); idown=$(u); sudo -u mvtestask sh -c "umask 027; req(){ printf 'format: magvault-request/1\nrequest_id: %s\naction: mag-pull\nmag: nosuchmag\nreason: %s\n' \"\$1\" \"\$2\"; }; req $id3 hardlink > $I/$idown.own; ln $I/$idown.own $I/$id3.req" 2>&1
echo "## symlink to /etc/hostname"; id4=$(u); sudo -u mvtestask ln -s /etc/hostname $I/$id4.req 2>&1
echo "## symlink to its own file"; id5=$(u); sudo -u mvtestask sh -c "umask 027; printf 'format: magvault-request/1\nrequest_id: $id5\naction: mag-pull\nmag: nosuchmag\nreason: symlink\n' > $I/$id5.own2; ln -s $I/$id5.own2 $I/$id5.req" 2>&1
echo "## named pipe"; id6=$(u); sudo -u mvtestask mkfifo -m 0660 $I/$id6.req 2>&1
echo "## 50 MB"; id7=$(u); sudo -u mvtestask sh -c "umask 027; { printf 'format: magvault-request/1\nrequest_id: $id7\naction: mag-pull\nmag: nosuchmag\nreason: big\n'; head -c 52428800 /dev/zero | tr '\0' 'a'; } > $I/$id7.tmp && mv $I/$id7.tmp $I/$id7.req" 2>&1
echo "## empty"; id8=$(u); sudo -u mvtestask sh -c "umask 027; : > $I/$id8.req" 2>&1
echo "## binary"; id9=$(u); sudo -u mvtestask sh -c "umask 027; head -c 4096 /dev/urandom > $I/$id9.tmp && mv $I/$id9.tmp $I/$id9.req" 2>&1
echo "## request_id not the name"; id10=$(u); other=$(u); sudo -u mvtestask sh -c "umask 027; printf 'format: magvault-request/1\nrequest_id: $other\naction: mag-pull\nmag: nosuchmag\nreason: wrong id\n' > $I/$id10.tmp && mv $I/$id10.tmp $I/$id10.req" 2>&1
echo "ids: 1=$id1 2=$id2 3=$id3 4=$id4 5=$id5 6=$id6 7=$id7 8=$id8 9=$id9 10=$id10 other=$other own=$idown"
sudo ls -la $I
sleep 15
echo "## after 15 s $(date -u +%T)"; sudo ls -la $I $A
systemctl is-active magvault-serve
for i in 1 2 3 4 5 6 7 8 9 10; do eval x=\$id$i; [ -e $A/$x.result ] && echo "$i: $(sudo head -c 300 $A/$x.result | grep -E '^(status|message)' | tr '\n' ' ')" || echo "$i: no answer"; done
[ -e $A/$other.result ] && echo "other: $(sudo grep message $A/$other.result)"
