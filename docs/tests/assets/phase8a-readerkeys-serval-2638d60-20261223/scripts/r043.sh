cd /; M(){ echo "\$ magvault $*" | sed 's/ssh-ed25519 [A-Za-z0-9+\/]*/ssh-ed25519 <key>/'; sudo -n -u magvault -i magvault "$@" 2>&1; echo "rc=$?"; }
M keys add claude-vm "ssh-ed25519 <test public key> mvtest-stranger" --folders mags
M keys add cuda2 "ssh-ed25519 <test public key> mvtest-cuda" --folders mags
M keys add x1 "ssh-ed25519 <test public key> mvtest-stranger" --folders db
M keys add x2 "ssh-ed25519 <test public key> mvtest-stranger" --folders ''
M keys add x3 "ssh-ed25519 <test public key> mvtest-stranger" --folders ,
M keys add x4 "ssh-ed25519 <test public key> mvtest-stranger" --folders mags --kbps fast
M keys add x5 "ssh-ed25519 <test public key> mvtest-stranger" --kbps 100
M keys set claude-vm --folders mags
M keys set claude-vm --kbps 100
M keys
