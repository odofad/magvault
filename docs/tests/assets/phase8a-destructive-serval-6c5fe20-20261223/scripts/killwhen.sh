# usage: GLOB=... TIMEOUT=... bash killwhen.sh
set -u
end=$(( $(date +%s) + ${TIMEOUT:-300} ))
while [ $(date +%s) -lt $end ]; do
  if compgen -G "$GLOB" >/dev/null; then
    sleep ${DELAY:-0}; pid=$(systemctl show -p MainPID --value magvault-serve)
    echo "seen: $(compgen -G "$GLOB" | head -3) at $(date -u +%T.%N | cut -c1-12)"
    kill -9 $pid; echo "kill -9 $pid rc $? $(date -u +%T.%N | cut -c1-12)"
    sleep 3; ls -d $GLOB 2>&1 | head -3
    for i in $(seq 30); do s=$(systemctl is-active magvault-serve); [ "$s" = active ] && [ "$(systemctl show -p MainPID --value magvault-serve)" != "$pid" ] && break; sleep 1; done
    echo "serve $(systemctl is-active magvault-serve) pid $(systemctl show -p MainPID --value magvault-serve) $(date -u +%T)"
    exit 0
  fi
  sleep 0.02
done
echo "timeout, not seen"
