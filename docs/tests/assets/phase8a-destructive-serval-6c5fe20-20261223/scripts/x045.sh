cd /; Z=/srv/magvault/mags/.zfs/snapshot/magvault-auto-20261223-175937; M=$Z/20110501_Lake-Natron_VG20_video_5863d4e2-7e5d-4950-bb40-24b4c517dd23; MV=$Z/20261127_Maasai-Mara_FS7_video_9a129a62-4440-4801-ad80-72f0c788a13d/.magvault
date -u +%T; ls -ld /srv/magvault/mags/.zfs /srv/magvault/mags/.zfs/snapshot $Z
U(){ echo "\$ [$W] $*"; sudo -n -u $W bash -c "cd /; $*" 2>&1 | head -3; echo "rc=${PIPESTATUS[0]}"; }
W=mvtestreader; U "find $M -type f ! -readable | wc -l; find $M -type f -exec cat {} + | wc -c"; U ls $Z/.incoming; U ls $Z/.incoming/.clients/claude-vm; U ls $MV; U ls /srv/magvault/mags/.zfs/snapshot
for W in magvaultclient llmtest; do U ls /srv/magvault/mags/.zfs/snapshot; U ls $Z; U ls $M; U head -c1 $M/magcard.txt; done
