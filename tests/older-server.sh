#!/usr/bin/env bash
# An older server's update with the real root helper and the real program: the first step, run by
# a person with sudo who is no administrator of Magvault yet, and the ACLs of its datasets. It
# runs as root in a mount namespace of its own, where /etc, /usr and /srv are copies, with
# doubles for zfs and findmnt.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$(id -u)" != 0 ]; then echo "older server: skipped, it needs root"; exit 0; fi
mine=$(readlink /proc/self/ns/mnt)
if [ "${1:-}" != inside ]; then
  cargo build --offline --quiet --manifest-path "$REPO/Cargo.toml" --bin magvault-helper --bin magvault
  exec unshare --mount --propagation private bash "$0" inside "$mine"
fi
# It mounts over /etc, /usr and /srv: never where the computer itself would see it.
if [ -z "$mine" ] || [ "$mine" = "$(readlink /proc/1/ns/mnt)" ] || [ "$mine" = "${2:-$mine}" ]; then
  echo "older server: this is not a mount namespace of its own; start it without an argument" >&2; exit 1
fi
mount --make-rprivate /

# Nothing below reaches the computer itself: every mount ends with this script.
T=/mnt; mount -t tmpfs tmpfs "$T"
cp "${CARGO_TARGET_DIR:-$REPO/target}/debug/magvault-helper" "$T/helper"
for d in etc usr srv; do
  mkdir -p "$T/$d/up" "$T/$d/work"
  mount -t overlay overlay -o "lowerdir=/$d,upperdir=$T/$d/up,workdir=$T/$d/work" "/$d"
done
rm -rf /etc/magvault /srv/magvault /etc/systemd/system/magvault-serve.service
person() { # <name> <uid>
  sed -i "/^$1:/d" /etc/passwd /etc/group
  echo "$1:x:$2:$2::/nonexistent:/bin/sh" >> /etc/passwd; echo "$1:x:$2:" >> /etc/group
}
person magvault 7001; person anna 7002; person ben 7003
sed -i '/^magvault-admins:/d' /etc/group; echo "magvault-admins:x:7004:ben" >> /etc/group
mkdir -p /etc/magvault; echo server > /etc/magvault/role
# The archive as a server set up by hand has it, away from /srv: datasets that take no ACLs (as
# ramfs does not), and no event folder.
double() { printf '#!/bin/bash\n%s\n' "$2" > "$1"; chmod 755 "$1"; }
D="$T/data"; mkdir "$D" "$T/off"
for f in mags proxies db; do mkdir "$D/$f"; mount -t ramfs "tank/$f" "$D/$f"; : > "$T/off/tank-$f"; done
chown -R magvault:magvault "$D"
rm -f /usr/sbin/zfs /usr/bin/magvault; : > /usr/bin/magvault
mount --bind "${CARGO_TARGET_DIR:-$REPO/target}/debug/magvault" /usr/bin/magvault
# What zfs would do here: a dataset whose acltype is set, or a new one, is a tmpfs, which has ACLs.
double /usr/sbin/zfs 'for last; do :; done; name=${last//\//-}
known() { grep -q "^$last " /proc/self/mounts; }
case "$1" in
  list) known && echo "$last" ;;
  get) known || exit 1
    case "$5" in type) echo filesystem ;; xattr) echo on ;;
      acltype) [ -e "'"$T"'/off/$name" ] && echo off || echo posix ;; *) echo - ;; esac ;;
  set) echo "$2 $last" >> "'"$T"'/set"; [ ! -e "'"$T"'/broken" ] || exit 0
    at=$(grep "^$last " /proc/self/mounts | cut -d" " -f2 | tail -1); rm "'"$T"'/off/$name"
    cp -a "$at" "'"$T"'/copy"; umount "$at"; mount -t tmpfs "$last" "$at"; cp -aT "'"$T"'/copy" "$at"; rm -r "'"$T"'/copy" ;;
  create) for a; do case "$a" in mountpoint=*) mkdir -p "${a#*=}"; mount -t tmpfs "$last" "${a#*=}" ;; esac; done ;;
  *) exit 1 ;;
esac'
cp /usr/bin/findmnt "$T/findmnt"
double /usr/bin/findmnt "$T"'/findmnt "$@" | sed -E "s/^(tank\S*\s+)(ramfs|tmpfs)/\1zfs/"'
account() { runuser -u magvault -- /usr/bin/magvault --config "$D/config" "$@"; }
account init --root "$D" > "$T/init"
sed -i '/^event_folder:/d' "$D/config/path.conf"; echo "$D/config" > /etc/magvault/config-dir

as() { # <who> <verb> [<argument> …]
  local who=$1; shift
  out=$(SUDO_USER=$who SUDO_UID=$(id -u "$who") SUDO_GID=$(id -g "$who") "$T/helper" "$@" 2>&1) && code=0 || code=$?
}
want() { # <what> <exit code> <words>
  [ "$code" = "$2" ] && grep -qF -- "$3" <<<"$out" || { echo "older server: $1: exit $code, $out" >&2; exit 1; }
}
refused() { ! account upgrade lists "$D/mags" 2> "$T/why"; }
as anna upgrade-look;                                want "no administrator yet" 0 mags
as ben upgrade-look;                                 want "an administrator" 0 mags
as anna snapshots-setup "$D/mags" "$D/proxies";      want "the archive's folders are not anna's" 1 "is not the caller's own folder"
chown anna "$D/mags"
as anna upgrade-look;                                want "mags that are not the archive's" 1 "is not magvault's own folder"
chown magvault "$D/mags"
# A person can be let in only where a folder takes an ACL: the update switches that on.
refused && grep -q "cannot keep a list of who may read it" "$T/why" || { echo "older server: ramfs took an ACL" >&2; exit 1; }
[ ! -e "$T/set" ] || { echo "older server: the look changed a dataset" >&2; exit 1; }
: > "$T/broken"
as anna upgrade-settings;                            want "a dataset where it does not work" 1 "cannot keep a list of who may read it"
! grep -q "^event_folder:" "$D/config/path.conf" || { echo "older server: it went on after that" >&2; exit 1; }
rm "$T/broken" "$T/set"
as anna upgrade-settings;                            want "ACLs switched on" 0 "tank/mags takes lists of who may read"
[ "$(sort "$T/set")" = "$(printf 'acltype=posixacl tank/%s\n' mags proxies)" ] || { echo "older server: set: $(cat "$T/set")" >&2; exit 1; }
account upgrade lists "$D/mags/.incoming" "$D/proxies" /srv/magvault/event_folder > /dev/null
grep -q "^event_folder: /srv/magvault/event_folder" "$D/config/path.conf"
as anna upgrade-settings;                            want "a second time" 0 "nothing to change"
[ "$(wc -l < "$T/set")" = 2 ] || { echo "older server: set again" >&2; exit 1; }
# On the pool itself nothing is changed, and that is said before anything else is done.
umount "$D/proxies"; mount -t ramfs tank "$D/proxies"; : > "$T/off/tank"; chown magvault "$D/proxies"
as anna upgrade-look;                                want "proxies on the pool itself" 1 "it is on the pool tank itself"
echo "older server: ok"
