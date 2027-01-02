#!/usr/bin/env bash
# End-to-end test of a server and a client on one machine (Phases 1 to 5): card discovery,
# client ingest (staging / field set / direct / mirror), server commit of client uploads
# (`magvault serve`), reconnect-and-sync, the client gate's refusals, field sets, the Project
# manager, the Job card, the Encoder, client keys, and — when run as root — Prepare / Clean on
# real ext4 field sets built from loop devices.
#
# The checks are in tests/e2e/server-client/, one file per area, sourced in order: each builds
# on the state the ones before it left (the installs, mags, projects, keys).
#
# Server and client run on this machine. The client uses `server_transport: local` (the
# gate runs as a local process and rsync writes straight into the spool); SSH, rrsync and
# the sudo prompt are covered by the hardware checklist in docs/phase1.md.
#
# Uses the real rsync when installed, else tests/fake-bin/rsync. Root section needs
# losetup, mkfs.ext4, wipefs, mount (it creates /etc/magvault/allow-loop-devices for the
# duration of the test and removes it again if it was not there).
set -euo pipefail

# One run at a time on a computer, whichever checkout it is from: the drives that one mounts
# are seen on the screens of the other. The lock is on a folder that every account can open.
if [ -z "${E2E_LOCKED:-}" ]; then
  flock -n /run/lock true || echo "another end-to-end test runs on this computer; waiting for it"
  exec env E2E_LOCKED=1 flock -o /run/lock bash "$0" "$@"
fi

REPO="$(cd "$(dirname "$0")/.." && pwd)"
MEDIA="/media/${SUDO_USER:-root}"   # the helper mounts under /media/<sudo user>
W="$REPO/target/e2e1-work"
cleanup() {
  [ -n "${SERVE_PID:-}" ] && kill "$SERVE_PID" 2>/dev/null || true
  [ -n "${SERVE_PID:-}" ] && { wait "$SERVE_PID" 2>/dev/null || true; }
  if [ -n "${LOOPS:-}" ]; then
    for m in $MEDIA/FIELD-L_M $MEDIA/FIELD-L_S $MEDIA/FIELD-T_M $MEDIA/FIELD-T_S $MEDIA/FIELD-X_M; do mountpoint -q "$m" 2>/dev/null && umount "$m"; rmdir "$m" 2>/dev/null || true; done
    for l in $LOOPS; do losetup -d "$l" 2>/dev/null || true; done
  fi
  [ "${UDEV_PAUSED:-}" = 1 ] && udevadm control --start-exec-queue
  [ "${MADE_ALLOW:-}" = 1 ] && rm -f /etc/magvault/allow-loop-devices
  true
}
trap cleanup EXIT
pkill -f -- "--config $W/server serve" 2>/dev/null || true   # a serve left by an aborted run
rm -rf "$W"; mkdir -p "$W"

source "$REPO/tests/lib.sh"
build_release
MV="$REPO/target/release/magvault"
HELPER="$REPO/target/release/magvault-helper"
rsync_or_double

# ---------------------------------------------------------------------------------------

for part in "$REPO"/tests/e2e/server-client/[0-9]*.sh; do
  # shellcheck source=/dev/null
  source "$part"
done

echo
echo "ALL PHASE 1 E2E CHECKS PASSED"
