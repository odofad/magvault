E=/srv/magvault/event_folder
try(){ local u=$1 d=$2; for op in ls read write; do case $op in
  ls) r=$(sudo -u $u ls "$E/$d" 2>&1 >/dev/null; echo "rc=$?");;
  read) f=$(sudo find "$E/$d" -maxdepth 1 -type f 2>/dev/null | head -1); [ -z "$f" ] && { r="(no file to read)"; } || r=$(sudo -u $u cat "$f" 2>&1 >/dev/null; echo "rc=$?");;
  write) r=$(sudo -u $u sh -c "echo x > '$E/$d/mvtest-$u.req'" 2>&1; echo "rc=$?");;
  esac; echo "$u $op $d: $(echo $r | tr '\n' ' ')"; done; }
for u in mvtestread mvtestother; do for d in inbox inbox/admin inbox/producer inbox/mvtestask answers/mvtestask answers/admin inbox/.reader-keys; do try $u $d; done; echo "$u mkdir inbox/$u: $(sudo -u $u mkdir $E/inbox/$u 2>&1; echo rc=$?)"; done
for d in inbox inbox/admin inbox/producer inbox/claude-vm answers/admin answers/producer answers/claude-vm inbox/.reader-keys inbox/.reader-keys/far; do try mvtestask $d; done
echo "mvtestask mkdir inbox/other: $(sudo -u mvtestask mkdir $E/inbox/other 2>&1; echo rc=$?)"
echo "mvtestask own: $(sudo -u mvtestask ls -la $E/inbox/mvtestask $E/answers/mvtestask 2>&1 | wc -l) lines"
sudo find $E -name 'mvtest-*' ; sudo ls -d $E/inbox/mvtestother $E/inbox/mvtestread $E/inbox/other 2>&1
