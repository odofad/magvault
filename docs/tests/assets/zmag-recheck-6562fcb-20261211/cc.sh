#!/bin/bash
# cc.sh NAME -> capture zmag pane into caps/cap-NAME.txt (+ .ansi) and print it trimmed
cd /workspace/magvault-zmag-recheck-6562fcb-20261211
./z.sh 'cap; echo "@@ANSI@@"; mt capture-pane -p -e -t zmag' 2>/dev/null > /tmp/mvrc-cc.$$
sed '/^@@ANSI@@$/,$d' /tmp/mvrc-cc.$$ > "caps/cap-$1.txt"; sed '1,/^@@ANSI@@$/d' /tmp/mvrc-cc.$$ > "caps/cap-$1.ansi"; rm -f /tmp/mvrc-cc.$$
./show.sh "caps/cap-$1.txt"
