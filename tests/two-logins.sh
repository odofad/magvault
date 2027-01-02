#!/usr/bin/env bash
# A field set that one login filled is read, sent and shown as sent under another login with
# another number, and added to only under its own (Forgejo issue 98, PLAN.md D86): the real
# program under two accounts, the real root helper through sudo, and a server. It runs as root
# in a mount namespace of its own, where /etc and /media are copies and the two drives are
# file systems in memory. No drive of this computer is used.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$(id -u)" != 0 ]; then echo "two logins: skipped, it needs root"; exit 0; fi
for t in rsync setpriv sudo openssl python3; do
  command -v "$t" >/dev/null || { echo "two logins: skipped, no $t here"; exit 0; }
done
mine=$(readlink /proc/self/ns/mnt)
if [ "${1:-}" != inside ]; then
  cargo build --offline --quiet --manifest-path "$REPO/Cargo.toml" --bin magvault-helper --bin magvault
  exec unshare --mount --propagation private bash "$0" inside "$mine"
fi
# It mounts over /etc and /media: never where the computer itself would see it.
if [ -z "$mine" ] || [ "$mine" = "$(readlink /proc/1/ns/mnt)" ] || [ "$mine" = "${2:-$mine}" ]; then
  echo "two logins: this is not a mount namespace of its own; start it without an argument" >&2; exit 1
fi
mount --make-rprivate /
T=/mnt; mount -t tmpfs tmpfs "$T"; mount -t tmpfs tmpfs /media
mkdir -p "$T/etc/up" "$T/etc/work"
mount -t overlay overlay -o "lowerdir=/etc,upperdir=$T/etc/up,workdir=$T/etc/work" /etc
rm -rf /etc/magvault
bin="${CARGO_TARGET_DIR:-$REPO/target}/debug"
mkdir "$T/bin"; cp "$bin/magvault" "$T/bin/magvault"; cp "$bin/magvault-helper" "$T/bin/helper"; cp "$REPO/tests/tui_pty.py" "$T/bin/"
MV="$T/bin/magvault"
no() { echo "two logins: $*" >&2; exit 1; }
sees() { grep -qF -- "$2" <<<"$1" || no "not said: $2"$'\n'"$1"; }

# Two people; the second one is an administrator.
sed -i '/^\(anna\|ben\):/d' /etc/passwd /etc/shadow /etc/group
printf '%s:x:%s::%s:/bin/bash\n' anna 7003:7003 "$T/anna" ben 7004:7004 "$T/ben" >> /etc/passwd
printf '%s:x:%s:\n' anna 7003 ben 7004 >> /etc/group
echo "ben:$(openssl passwd -6 test-word):20000:0:99999:7:::" >> /etc/shadow
echo "ben ALL=(ALL:ALL) ALL" > /etc/sudoers.d/ben; chmod 440 /etc/sudoers.d/ben
for who in anna ben; do install -d -o "$who" -g "$who" "$T/$who"; done
as() { local who=$1; shift; setpriv --reuid "$who" --regid "$who" --groups 7005 env -i PATH="$PATH" HOME="$T/$who" USER="$who" TERM=xterm "$@"; }

# A server; its uploads folder is open to both here, as there is no ssh between them.
"$MV" --config "$T/server" init --root "$T/srv" > /dev/null
printf 'format: magvault-locations/1\nField | in use | 2026-12-21T00:00:00Z | test\n' > "$T/server/locations.txt"
"$MV" --config "$T/server" serve > "$T/serve.log" 2>&1 & serve=$!
trap 'kill $serve 2>/dev/null || true; wait $serve 2>/dev/null || true' EXIT
answers="$T/srv/event_folder/answers"
for _ in $(seq 200); do grep -qs ^alive "$answers/serve.alive" && grep -qs ^alive "$answers/producer/serve.alive" && break; sleep 0.1; done
"$MV" --config "$T/server" projects create Test --require-fps 25 > /dev/null
for who in anna ben; do
  as "$who" "$MV" --config "$T/$who/mv" init --mode client --root "$T/$who/files" > /dev/null
  cat >> "$T/$who/mv/path.conf" <<CONF
server_transport: local
local_spool: $T/srv/mags/.incoming/.clients
local_results: $answers
local_label: $who
usb_helper: $T/bin/helper
CONF
  install -d -o "$who" -g "$who" "$T/srv/mags/.incoming/.clients/$who"
done
chmod o+x "$T/srv" "$T/srv/mags" "$T/srv/mags/.incoming" "$T/srv/mags/.incoming/.clients" "$T/srv/event_folder"
# What the server answers belongs to the group of those who ask, as on a real one.
chgrp -R 7005 "$answers"; find "$answers" -type d -exec chmod g+rxs {} +
anna() { as anna "$MV" --config "$T/anna/mv" "$@" 2>&1; }
ben() { as ben "$MV" --config "$T/ben/mv" "$@" 2>&1; }

for who in anna ben; do said=$($who sync) || no "the lists for $who: $said"; done

# Two drives that anna prepared.
for d in FIELD-A_M:master FIELD-A_S:slave; do
  at="/media/${d%:*}"; mkdir "$at"; mount -t tmpfs -o size=64m drive "$at"; chown anna:anna "$at"; chmod 755 "$at"
  printf 'format: magvault-backup/1\nrole: %s\nset_id: 11111111-2222-4333-8444-555555555555\nset_size: 67108864\nlabel: FIELD-A\ncreated: 2026-12-30T10:00:00Z\nhost: test\n\n# mags\n# mag_folder | state | updated\n' "${d#*:}" > "$at/magvault-backup.txt"
  chown anna:anna "$at/magvault-backup.txt"
done
drives="/media/FIELD-A_M /media/FIELD-A_S"
card() { # <name>: a card with one new clip
  mkdir -p "$T/cards/$1/PRIVATE/M4ROOT/CLIP"; head -c 300000 /dev/urandom > "$T/cards/$1/PRIVATE/M4ROOT/CLIP/C0001.MP4"; chmod -R a+rX "$T/cards"
}
how=(--location Field --project Test --camera sony-a7siii --shoot-date 2026-11-20 --yes)
fill() { # <card>: anna copies it to the drives with a umask that closes everything to others
  card "$1"
  local said; said=$(umask 077; anna ingest "$T/cards/$1" "${how[@]}" --via set --set FIELD-A --no-sync) || no "anna's copy: $said"
  awk '/^ingested /{print $2}' <<<"$said"
}
marks() { cat /media/FIELD-A_?/magvault-backup.txt | grep -c "^$1 | $2 | " || true; }

# 1. Filled now: the other login lists it and sends it, and is told that it adds nothing.
one=$(fill one)
[ -z "$(find $drives ! -perm -o=r)" ] || no "closed to others: $(find $drives ! -perm -o=r)"
[ -z "$(find $drives -perm /o=w)" ] || no "others may write: $(find $drives -perm /o=w)"
said=$(ben usb status); sees "$said" "1 pending"
sees "$said" "Field set FIELD-A was prepared under another login. It can be read and sent from here, not added to."
card two; said=$(ben ingest "$T/cards/two" "${how[@]}" --via set --set FIELD-A --no-sync) && no "added to: $said"
sees "$said" "Field set FIELD-A was prepared under another login."; ! grep -qi "permission denied" <<<"$said" || no "$said"
said=$(ben sync) || no "ben's sync: $said"; sees "$said" "synced    $one  (field set FIELD-A)"
[ -d "$T/srv/mags/$one" ] || no "it is not on the server"
sees "$(ben usb status)" "0 pending, 1 synced"
! grep -q "synced  *$one" <<<"$(ben sync)" || no "it was sent twice"
[ "$(marks "$one" pending)" = 2 ] || no "ben's login changed the drives"
said=$(ben usb clean --yes) && no "emptied: $said"; sees "$said" "Connect it once under the login that filled it"

# 2. Its own login asks the server, and marks the drives without sending the footage again.
# The mag's number comes back from the server with it: the cards on the drives are written again,
# and stay every login's to read, whatever anna's umask is.
said=$(umask 077; anna sync) || no "anna's sync: $said"; sees "$said" "synced    $one  (field set FIELD-A)"
[ "$(marks "$one" synced)" = 2 ] || no "the drives are not marked"
for d in $drives; do [ -n "$(find "$d/$one" -name 'magcard.*.backup')" ] || no "the card on $d was not written again"; done
[ -z "$(find $drives ! -perm -o=r)" ] || no "closed again: $(find $drives ! -perm -o=r)"

# 3. Filled by an older Magvault: closed to others. The other login opens it with the password.
old() { chmod -R o= /media/FIELD-A_?/"$1"; }
two=$(fill three); old "$two"
echo private > /media/FIELD-A_M/diary.txt; chown anna:anna /media/FIELD-A_M/diary.txt; chmod 600 /media/FIELD-A_M/diary.txt
ln -s ../diary.txt "/media/FIELD-A_M/$two/link"
said=$(ben usb status); sees "$said" "Field set FIELD-A was filled under another login and cannot be read from here yet."
sees "$(ben sync || true)" "cannot be read from here yet"
printf '%s\n' "wait assword" 'send test-word\r' "wait every login can read it" "exit 0" > "$T/screen"
owners=$(find $drives -printf '%p %U:%G\n' | sort)
as ben python3 "$T/bin/tui_pty.py" "$T/screen" -- "$MV" --config "$T/ben/mv" usb open --set FIELD-A || no "opening it"
[ "$(find $drives -printf '%p %U:%G\n' | sort)" = "$owners" ] || no "an owner changed"
[ "$(stat -c %a /media/FIELD-A_M/diary.txt)" = 600 ] || no "a file that is no mag's was opened"
[ -z "$(find $drives -perm /o=w ! -type l)" ] || no "others may write"
rm "/media/FIELD-A_M/$two/link"
said=$(ben sync) || no "ben's sync: $said"; sees "$said" "synced    $two  (field set FIELD-A)"

# The same with the drives' lists closed too, as a login whose files are its own alone left them:
# it is a set that waits to be opened, not a drive, and opening it opens the lists.
closed=$(fill closed); old "$closed"; chmod 600 /media/FIELD-A_?/magvault-backup.txt
said=$(ben usb status); sees "$said" "USB set FIELD-A  ·  both drives"
sees "$said" "Field set FIELD-A was filled under another login and cannot be read from here yet."
more=$(ben ingest "$T/cards/two" "${how[@]}" --via set --set FIELD-A --no-sync) && no "added to: $more"
sees "$more" "cannot be read from here yet. Nothing copied."
! grep -qE "USB drive .*FIELD-A|not prepared|no field backup set" <<<"$said" || no "it is said to be a drive: $said"
sees "$(ben sync || true)" "cannot be read from here yet"
printf '%s\n' "wait assword" 'send test-word\r' "wait every login can read it" "exit 0" > "$T/screen"
as ben python3 "$T/bin/tui_pty.py" "$T/screen" -- "$MV" --config "$T/ben/mv" usb open || no "opening the lists"
[ "$(stat -c %a /media/FIELD-A_M/magvault-backup.txt)" = 604 ] || no "more than reading was given"
said=$(ben sync) || no "ben's sync: $said"; sees "$said" "synced    $closed  (field set FIELD-A)"
# One of the two lists closed: both drives are there, so nothing asks for them.
chmod 600 /media/FIELD-A_S/magvault-backup.txt
said=$(ben usb status); sees "$said" "open it for every login first"
! grep -q "mount both drives" <<<"$said" || no "it asks for drives that are there: $said"
chmod 604 /media/FIELD-A_S/magvault-backup.txt

# 4. The same, and its own login connects it: opened by itself, with one line in the record.
three=$(fill four); old "$three"
anna usb status > /dev/null; anna usb status > /dev/null
[ "$(cat "$T"/anna/files/logs/*.log | grep -c "every login can read it from now on")" = 1 ] || no "the record: $(cat "$T"/anna/files/logs/*.log)"
[ -z "$(find $drives -mindepth 2 ! -perm -o=r)" ] || no "still closed"

# 5. Emptied under the other login once the drives say so: neither login shows a mag that is gone.
anna sync > /dev/null || no "anna's second sync"
printf '%s\n' "wait assword" 'send test-word\r' "wait cleaned   FIELD-A" "exit 0" > "$T/screen"
as ben python3 "$T/bin/tui_pty.py" "$T/screen" -- "$MV" --config "$T/ben/mv" usb clean --yes || no "emptying it"
[ -z "$(find $drives -mindepth 1 -maxdepth 1 -type d)" ] || no "not emptied"
for who in ben anna; do sees "$($who usb status)" "0 mags"; done

# 6. The root step takes only a mounted drive whose list is its owner's.
run() { "$T/bin/helper" "$@" 2>&1 || true; }
mkdir -p "$T/not-a-drive"; sees "$(run usb-open "$T/not-a-drive")" "is not a mounted drive under"
sees "$(run usb-open /etc)" "is not a mounted drive under"
chown ben /media/FIELD-A_M/magvault-backup.txt; sees "$(run usb-open /media/FIELD-A_M)" "has no magvault-backup.txt of its owner's"
rm /media/FIELD-A_M/magvault-backup.txt; ln -s /etc/shadow /media/FIELD-A_M/magvault-backup.txt
sees "$(run usb-open /media/FIELD-A_M)" "has no magvault-backup.txt of its owner's"
echo "two logins: a set filled under one is read, sent and shown as sent under the other"
