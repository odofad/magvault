cd /; for d in /srv/magvault/mags /srv/magvault/proxies /srv/magvault/bins; do find $d -path '*/.zfs' -prune -o -printf '%i %s %T@ %u:%g %m %p\n'; done | sort -k7
