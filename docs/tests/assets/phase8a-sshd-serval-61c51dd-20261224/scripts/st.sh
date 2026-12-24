T="tmux -L pw"; C=<scratch>/s23/cap
start(){ for x in A:150:42 B:120:36; do IFS=: read n w h <<<$x; $T kill-session -t $1$n 2>/dev/null; $T new-session -d -s $1$n -x $w -y $h "TERM=xterm-256color ssh -t serval sudo -n -u $2 -i magvault ui; echo EXIT \$?; sleep 3600"; $T set -t $1$n status off; $T resize-window -t $1$n -x $w -y $h; done; sleep 4; }
k(){ local p=$1; shift; for key in "$@"; do $T send-keys -t ${p}A "$key"; $T send-keys -t ${p}B "$key"; sleep 0.35; done; sleep 1; }
k1(){ local s=$1; shift; for key in "$@"; do $T send-keys -t $s "$key"; sleep 0.35; done; sleep 1; }
cap(){ $T capture-pane -p -t ${1}A > $C/cap-$2-150x42.txt; $T capture-pane -p -t ${1}B > $C/cap-$2-120x36.txt; }
cap1(){ $T capture-pane -p -t $1 > $C/cap-$2.txt; }
sh_(){ grep -vP '^[\s│║┌┐└┘╔╗╚╝─═]*$' "$1" | sed -E 's/ {6,}/ ~ /g;s/─{8,}/──/g;s/═{8,}/══/g;s/ +$//'; }
show(){ sh_ $C/cap-$1-${2:-150x42}.txt; }
