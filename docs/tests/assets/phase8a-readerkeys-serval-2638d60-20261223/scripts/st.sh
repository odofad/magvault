source <scratch>/../tui.sh
T="tmux -L pw"
C=<scratch>/cap
c(){ $T capture-pane -p -t ${1}A > $C/cap-$2-150x42.txt; $T capture-pane -p -t ${1}B > $C/cap-$2-120x36.txt; }
show(){ for z in 150x42 120x36; do echo "#### $z"; sh_ $C/cap-$1-$z.txt; done; }
# sel SESSION PATTERN : press Down until the ▶ mags row matches
sel(){ local i; for i in $(seq 40); do $T capture-pane -p -t $1 | grep -q "║▶ .*$2" && return 0; $T send-keys -t $1 Down; sleep 0.25; done; return 1; }
