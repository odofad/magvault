#!/bin/bash
# both.sh NAME -> caps cap-NAME-150x42 and cap-NAME-120x36 (window back at 150x42)
cd /workspace/magvault-zmag-recheck-6562fcb-20261211
./sz.sh 150x42 >/dev/null; ./cc.sh "$1-150x42" >/dev/null; ./sz.sh 120x36 >/dev/null; ./cc.sh "$1-120x36" >/dev/null; ./sz.sh 150x42 >/dev/null; echo "captured $1"
