set -u; date -u +%FT%TZ; G="sudo -n -u magvault git -C /home/magvault/magvault"
$G fetch -q origin main && $G checkout -q --detach 6c5fe20aed60b462e7566c621c77b37ed1af5cfe && $G rev-parse HEAD && $G status --porcelain | head; echo git-rc=$?
sudo -n -u magvault -i bash -lc 'cd ~/magvault && git log --oneline -1 && nice cargo build --release 2>&1 | tail -3'; echo rc=$?
date -u +%FT%TZ
