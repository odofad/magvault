set -u; R=/home/magvault/magvault/target/release; D=/srv/magvault/db/magvault.sqlite
date -u +%FT%TZ; stat -c '%a %U:%G %n' /usr/local/bin/magvault /usr/lib/magvault/magvault-helper
sudo install -m 0755 -o root -g root $R/magvault /usr/local/bin/magvault
sudo install -m 0755 -o root -g root $R/magvault-helper /usr/lib/magvault/magvault-helper
stat -c '%a %U:%G %n' /usr/local/bin/magvault /usr/lib/magvault/magvault-helper
L=/srv/magvault/logs/$(date -u +%F).log; N=$(sudo wc -l < $L 2>/dev/null || echo 0)
sudo systemctl restart magvault-serve; sleep 8; systemctl is-active magvault-serve
P=$(systemctl show -p MainPID --value magvault-serve); echo pid=$P
sudo sha256sum $R/magvault $R/magvault-helper /usr/local/bin/magvault /usr/lib/magvault/magvault-helper /proc/$P/exe
sudo -n -u magvault -i magvault --version; sudo -n -u magvault -i magvault status --check; echo rc=$?
echo "== log since restart"; sudo tail -n +$((N+1)) $L
sudo sqlite3 -readonly -cmd ".timeout 5000" $D "select 'schema_version|'||value from meta where key='schema_version'; pragma foreign_key_check;"; echo fk-done
