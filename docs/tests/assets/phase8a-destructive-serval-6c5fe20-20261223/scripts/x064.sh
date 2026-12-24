F=/home/serval/mvloops/zl3.img; date -u +%T; ls -ls $F
echo "middle MiB (1536) non-zero bytes before: $(dd if=$F bs=1M skip=1536 count=1 status=none | tr -d '\0' | wc -c)"
echo "\$ dd if=/dev/urandom of=$F bs=1M seek=1536 count=1 conv=notrunc"; dd if=/dev/urandom of=$F bs=1M seek=1536 count=1 conv=notrunc status=none; echo rc=$?
echo "non-zero after: $(dd if=$F bs=1M skip=1536 count=1 status=none | tr -d '\0' | wc -c)"
