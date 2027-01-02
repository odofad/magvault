#!/usr/bin/env bash
# What can stop the setup of a new server is found before a drive is touched (Forgejo issue 95),
# with the real root helper: each time something is in the way, no pool is made. The same on the
# real screen, with a person at it and something put in the way before the password. It runs as root
# in a mount namespace of its own, where /etc, /usr, /srv and the list of the drives are copies,
# with doubles for ZFS and for the tools that look at a drive. No drive of this computer is used.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$(id -u)" != 0 ]; then echo "new server: skipped, it needs root"; exit 0; fi
mine=$(readlink /proc/self/ns/mnt)
if [ "${1:-}" != inside ]; then
  cargo build --offline --quiet --manifest-path "$REPO/Cargo.toml" --bin magvault-helper --bin magvault
  exec unshare --mount --propagation private bash "$0" inside "$mine"
fi
# It mounts over /etc, /usr and /srv: never where the computer itself would see it.
if [ -z "$mine" ] || [ "$mine" = "$(readlink /proc/1/ns/mnt)" ] || [ "$mine" = "${2:-$mine}" ]; then
  echo "new server: this is not a mount namespace of its own; start it without an argument" >&2; exit 1
fi
mount --make-rprivate /

# Nothing below reaches the computer itself: every mount ends with this script.
T=/mnt; mount -t tmpfs tmpfs "$T"
cp "${CARGO_TARGET_DIR:-$REPO/target}/debug/magvault-helper" "$T/helper"
for d in etc usr srv; do
  mkdir -p "$T/$d/up" "$T/$d/work"
  mount -t overlay overlay -o "lowerdir=/$d,upperdir=$T/$d/up,workdir=$T/$d/work" "/$d"
done
mkdir "$T/run"; mount --bind "$T/run" /run
rm -rf /etc/magvault /srv/magvault /srv/exports /etc/ssh/sshd_config.d; : > /etc/fstab
echo "Port 22" > /etc/ssh/sshd_config
ls /etc/ssh/ssh_host_*_key > /dev/null 2>&1 || ssh-keygen -A > /dev/null
sed -i '/^magvault\(client\)\?:/d' /etc/passwd
printf '%s:x:%s::/nonexistent:/bin/sh\n' magvault 7001:7001 magvaultclient 7002:7002 >> /etc/passwd
sed -i '/^magvault\(client\)\?:/d' /etc/group; printf '%s:x:%s:\n' magvault 7001 magvaultclient 7002 >> /etc/group
# Two drives that are only names.
mount -t tmpfs tmpfs /sys/class/block
for d in sdy sdz; do mkdir -p "/sys/class/block/$d/holders"; echo 2000 > "/sys/class/block/$d/size"; done
double() { rm -f "$1"; printf '#!/bin/bash\n%s\n' "$2" > "$1"; chmod 755 "$1"; }
double /usr/sbin/blkid 'exit 2'
double /usr/sbin/smartctl 'exit 0'
# Without another program or file: the system confines whatever is called lsblk.
drives() { # <serial of sdy> <serial of sdz>
  double /usr/bin/lsblk 'disk() { echo "NAME=\"$1\" KNAME=\"$1\" SIZE=\"1024000\" TYPE=\"disk\" FSTYPE=\"\" LABEL=\"\" PTTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"\" MODEL=\"Drive\" SERIAL=\"$2\" WWN=\"\""; }
case "$*" in *PKNAME*) disk sdy "'"$1"'"; disk sdz "'"$2"'" ;; *SIZE*) echo "SIZE=\"1024000\"" ;; *SERIAL*sdy) echo "SERIAL=\"'"$1"'\"" ;; *) echo "SERIAL=\"'"$2"'\"" ;; esac'
}
drives "AY 1" AZ2
# A pool that is made is only written down; `pools` are the ones that are open.
: > "$T/pools"
double /usr/sbin/zpool 'case "$1" in list) cat "'"$T"'/pools" ;; import) exit 1 ;; *) echo "$*" >> "'"$T"'/changed" ;; esac'
double /usr/sbin/zfs 'case "$1" in get) echo server ;; list) [ "$3" = -d ] ;; *) echo "$*" >> "'"$T"'/changed" ;; esac'

run() { out=$("$T/helper" "$@" 2>&1) && code=0 || code=$?; }
pool() { run setup-pool mirror "sdy:1024000:AY 1" sdz:1024000:AZ2; }
want() { # <what> <exit code> <words>
  [ "$code" = "$2" ] && grep -qF -- "$3" <<<"$out" || { echo "new server: $1: exit $code, $out" >&2; exit 1; }
}
stops() { # <what> <words>: refused with them, and nothing was changed
  pool; want "$1" 1 "$2"; want "$1" 1 "no drive was erased"
  [ ! -e "$T/changed" ] || { echo "new server: $1: changed: $(cat "$T/changed")" >&2; exit 1; }
}
at="Something is already kept at"
mkdir -p /srv/magvault /srv/exports
mount -t tmpfs old /srv/magvault;                    stops "an empty drive" "$at /srv/magvault: a drive is mounted there, and it is empty."
echo x > /srv/magvault/list.txt;                     stops "a drive with files" "$at /srv/magvault: a drive is mounted there, and it holds files."
[ "$(cat /srv/magvault/list.txt)" = x ]; umount /srv/magvault
echo x > /srv/exports/film.mov;                      stops "files for the exports" "$at /srv/exports: a folder that is not empty."
rm -r /srv/exports; ln -s /nowhere/at/all /srv/exports; stops "a link that leads nowhere" "$at /srv/exports: a link to another place."
rm /srv/exports
echo "UUID=1 /srv/magvault ext4 nofail 0 2" > /etc/fstab; stops "a drive that is not mounted now" "$at /srv/magvault: /etc/fstab mounts a drive there"
: > /etc/fstab
echo "Prot 22" >> /etc/ssh/sshd_config;              stops "sshd's settings" "The settings for logging in to this computer over the network have a fault"
sed -i '/^Prot/d' /etc/ssh/sshd_config
sed -i 's/^magvaultclient:/other:/' /etc/passwd;     stops "an account" "The account magvaultclient is not on this computer"
sed -i 's/^other:/magvaultclient:/' /etc/passwd
drives "AY 1" AX9;                                   stops "another drive with the name" "sdz is another one now, with the serial AX9"
drives "AY 1" AZ2
# On the screen, as a person who may use sudo: with something there no words are asked for; what
# is put there after the first screen, with the password already asked for, stops it as well.
mkdir -p /etc/magvault /usr/lib/magvault "$T/home"; echo server > /etc/magvault/role
cp "$T/helper" /usr/lib/magvault/magvault-helper
rm -f /usr/bin/magvault; cp "${CARGO_TARGET_DIR:-$REPO/target}/debug/magvault" /usr/bin/magvault
sed -i '/^anna:/d' /etc/passwd /etc/shadow /etc/group
echo "anna:x:7003:7003::$T/home:/bin/bash" >> /etc/passwd; echo "anna:x:7003:" >> /etc/group
echo "anna:$(openssl passwd -6 test-word):20000:0:99999:7:::" >> /etc/shadow; chown anna "$T/home"
echo "anna ALL=(ALL:ALL) ALL" > /etc/sudoers.d/anna; chmod 440 /etc/sudoers.d/anna
untouched="[ ! -e $T/changed ]"
screen() { # <script>
  python3 "$REPO/tests/tui_pty.py" "$1" -- setpriv --reuid anna --regid anna --clear-groups env -i PATH="$PATH" HOME="$T/home" USER=anna /usr/bin/magvault ||
    { echo "new server: the screen" >&2; exit 1; }
}
cat > "$T/screen" <<SCREEN
wait Magvault cannot be set up here yet
wait it holds files
wait take it away from that place
run umount /srv/magvault
send r
wait To go on, type
send erase 2 drives\\r
wait Your password
run mount -t tmpfs old /srv/magvault && echo x > /srv/magvault/list.txt
send test-word\\r
wait Magvault cannot be set up here yet
wait $at /srv/magvault
run $untouched && [ "\$(cat /srv/magvault/list.txt)" = x ]
run umount /srv/magvault
send r
wait To go on, type
run $untouched
send erase 2 drives\\r
wait there is no pool for Magvault yet
run [ "\$(wc -l < $T/changed)" = 1 ] && grep -q "^create .*/dev/sdy /dev/sdz\$" $T/changed
send \\e
exit 0
SCREEN
mkdir -p /srv/magvault; mount -t tmpfs old /srv/magvault; echo x > /srv/magvault/list.txt
# A person cannot look into it: the password does, and then the panel that fits is there.
cat > "$T/first" <<SCREEN
wait Nothing is changed by looking.
wait Find out what it is before anything else.
send \\r
wait Looking inside is for an administrator
send test-word\\r
wait take it away from that place
run mkdir -p /srv/magvault/mags /srv/magvault/db
send r
wait Nothing is changed by looking.
send \\r
wait A Magvault was found here
wait Keep it: it may be the only copy.
send \\e
exit 0
SCREEN
chmod 700 /srv/magvault
screen "$T/first"
rmdir /srv/magvault/mags /srv/magvault/db; chmod 755 /srv/magvault
screen "$T/screen"
rm "$T/changed" /etc/magvault/role
# With all of it put right the same call makes the pool, also before sshd has ever run.
rmdir /run/sshd; pool;                               want "nothing in the way" 0 "made: mirror of /dev/sdy /dev/sdz"
[ "$(wc -l < "$T/changed")" = 1 ] && grep -q "^create .*/dev/sdy /dev/sdz$" "$T/changed" || { echo "new server: $(cat "$T/changed")" >&2; exit 1; }
# What came there after the pool was made is not covered either.
awk '{for (i = 1; i <= NF; i++) if ($i == "mirror") print $(i - 1)}' "$T/changed" > "$T/pools"; rm "$T/changed"
[ -s "$T/pools" ]; mount -t tmpfs old /srv/magvault
run setup-folders;                                   want "a drive that came later" 1 "$at /srv/magvault: a drive is mounted there, and it is empty. Nothing was put there."
[ ! -e "$T/changed" ] || { echo "new server: the folders were begun: $(cat "$T/changed")" >&2; exit 1; }
umount /srv/magvault; rm -r /srv/magvault /srv/exports 2> /dev/null || true

# Two pools that are a server's: no third is made, and none is guessed.
printf 'vault\nvault2\n' > "$T/pools"
pool;                                                want "two pools" 1 "2 pools say they are a Magvault server's: vault, vault2; nothing was changed"
run moved-open 123;                                  want "two pools, and a third opened" 1 "2 pools say they are"
[ ! -e "$T/changed" ] || { echo "new server: two pools: $(cat "$T/changed")" >&2; exit 1; }

# An archive that came from another server: its files get this computer's accounts, and a drive
# that is mounted below it keeps its own. Here a dataset is a tmpfs with its name.
echo vault > "$T/pools"
double /usr/sbin/zfs 'for last; do :; done
at=/srv/${last#vault/}
case "$1" in list) exit 0 ;; mount) mkdir -p "$at"; mount -t tmpfs "$last" "$at" ;;
  get) case "$5" in magvault:type) echo server ;; mountpoint) echo "$at" ;; *) echo - ;; esac ;; esac'
for d in magvault magvault/config magvault/mags exports exports/magvault; do /usr/sbin/zfs mount "vault/$d"; done
printf '%s\n' "format: magvault-server/1" "host: another" "user: magvault 5001" "group: magvault 5001" > /srv/magvault/config/server.txt
mkdir /srv/magvault/mags/theirs; mount -t tmpfs guest /srv/magvault/mags/theirs
for f in magvault/mags/ours magvault/mags/theirs/film exports/magvault/ours; do : > "/srv/$f"; chown 5001:5001 "/srv/$f"; done
run setup-folders;                                   want "a moved archive" 0 "/srv/magvault/mags/theirs is not on the pool vault: what is there stays as it is"
[ "$(stat -c %u:%g /srv/magvault/mags/ours /srv/exports/magvault/ours /srv/magvault/mags/theirs/film | xargs)" = "7001:7001 7001:7001 5001:5001" ] ||
  { echo "new server: owners: $(stat -c '%n %u' /srv/magvault/mags/ours /srv/exports/magvault/ours /srv/magvault/mags/theirs/film)" >&2; exit 1; }

# sshd's lines for the clients are written though a list of who may log in names them already;
# an admin's own rules for that account stay the only ones.
double /usr/bin/systemctl 'exit 0'; double /usr/bin/setfacl 'exit 0'
keys=/etc/ssh/sshd_config.d/60-magvault-keys.conf; mkdir -p "${keys%/*}"
printf '%s\n' "Include /etc/ssh/sshd_config.d/*.conf" "Port 22" "AllowUsers anna magvaultclient" > /etc/ssh/sshd_config
run setup-door;                                      want "a list that names the clients" 0 ""
grep -q "authorized-keys" "$keys" || { echo "new server: no lines for the clients' keys: $out" >&2; exit 1; }
rm "$keys"; printf '%s\n' "Match User magvaultclient" "  AuthorizedKeysFile /etc/keys/%u" >> /etc/ssh/sshd_config
run setup-door;                                      want "an admin's own rules" 0 ""
[ ! -e "$keys" ] || { echo "new server: an admin's rules for the clients were covered" >&2; exit 1; }
echo "new server: ok"
