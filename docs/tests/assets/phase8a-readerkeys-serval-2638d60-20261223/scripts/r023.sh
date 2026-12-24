set -u; cd /; M=20261127_Lake-Natron_A7III_video_0db3bbf1-dab1-49dc-8572-1756786be3de; F=/srv/magvault/mags/$M/PRIVATE/M4ROOT/CLIP/C0001.MP4; O=12000000
date -u +%T; sha256sum $F | cut -c1-16; b=$(dd if=$F bs=1 skip=$O count=1 2>/dev/null | od -An -tu1 | tr -d ' '); n=$(( (b+1) % 256 )); echo "byte at $O: $b -> $n"
printf "\\$(printf %o $n)" | dd of=$F bs=1 seek=$O count=1 conv=notrunc 2>/dev/null; echo dd rc $?; sha256sum $F | cut -c1-16; stat -c "%s %a %U:%G" $F
sudo -u magvault -i magvault reconcile $M --verify-hashes 2>&1 | tail -3
