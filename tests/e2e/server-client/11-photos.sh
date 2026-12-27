# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# Photos (PLAN.md D30, D40): a RAW and its JPEG are one photo, a burst, the previews, logging.

echo "== photos: a card of them, from the client to the server's previews"
if command -v ffmpeg >/dev/null && command -v exiftool >/dev/null; then
PH="$W/photos/A7III"; mkdir -p "$PH/DCIM/100MSDCF"
PD="$PH/DCIM/100MSDCF"
mkphoto "$PD/DSC_0001.JPG" "2026:11:27 06:41:12"
# The RAW of the pair: no picture here can be read out of it, its JPEG is the one shown.
head -c 50000 /dev/urandom > "$PD/DSC_0001.ARW"
for n in 2 3 4; do mkphoto "$PD/DSC_000$n.JPG" "2026:11:27 07:00:0$n"; done
exiftool -q -overwrite_original -n -Orientation=6 "$PD/DSC_0004.JPG"
exiftool -q -overwrite_original "-DateTimeOriginal=2026:11:27 09:00:00" "$PD/DSC_0004.JPG"
exiftool -q -overwrite_original -SubSecTimeOriginal=100 "$PD/DSC_0002.JPG"
exiftool -q -overwrite_original "-DateTimeOriginal=2026:11:27 07:00:02" -SubSecTimeOriginal=600 "$PD/DSC_0003.JPG"
out=$(ms ingest --location E2E-Field "$PH" --project PhotoTest --require-fps 25 --camera sony-a7siii --yes </dev/null 2>&1) || { echo "$out"; fail "photo ingest"; }
grep -q "files       5 (4 photos" <<<"$out" || { echo "$out"; fail "a RAW and its JPEG are one photo"; }
HF=$(awk '/^ingested /{print $2}' <<<"$out")
grep -q "_photo_" <<<"$HF" || fail "the folder says photo: $HF"
HP="'$HF'"
[ "$(sql "select c.photo_files from clips c join mags m on m.id=c.mag_id where m.folder=$HP and c.clip_number=1")" = "RAW + JPEG" ] || fail "the pair's files"
[ "$(sql "select group_concat(coalesce(c.burst,'-')) from clips c join mags m on m.id=c.mag_id where m.folder=$HP")" = "-,2,2,-" ] || { sql "select c.clip_number, c.burst, c.taken_at from clips c join mags m on m.id=c.mag_id where m.folder=$HP"; fail "photos 2 and 3 are one burst"; }
[ "$(sql "select distinct shoot_date from mags where folder=$HP")" = 2026-11-27 ] || fail "the day is the photos' own"
JH=$(job_of "$HF" 320p); wait_job "$JH" done 120
V="$SRV/proxies/db/$HF/DCIM/100MSDCF"
[ "$(ls "$V" | tr '\n' ' ')" = "$(sql "select group_concat(relative_path || '.jpg', ' ') from clips c join mags m on m.id=c.mag_id where m.folder=$HP" | sed 's,DCIM/100MSDCF/,,g') " ] || { ls "$V"; fail "one preview for each photo"; }
[ "$(fp "$V/DSC_0002.JPG.jpg" v:0 stream=width,height)" = 1024,683 ] || fail "a preview is 1024 px: $(fp "$V/DSC_0002.JPG.jpg" v:0 stream=width,height)"
[ "$(fp "$V/DSC_0004.JPG.jpg" v:0 stream=width,height)" = 683,1024 ] || fail "a photo held upright stands upright"
pass "photos: a RAW + JPEG pair is one, a burst is found, the day is their own, a 1024 px preview each, upright"
ms logging set "$HF" 2 type=landscape size=wide >/dev/null || fail "log a photo"
expect_fail "a photo has no movements" "a photo has no movements" ms logging set "$HF" 2 movements=pan
grep -q "logged   1 of 4 photos" <<<"$(ms logging show "$HF")" || { ms logging show "$HF"; fail "the count says photos"; }
pass "photos are logged as clips are, with their own types"
else
  echo "NOTICE: photos not tested (ffmpeg or exiftool is missing)"
fi
