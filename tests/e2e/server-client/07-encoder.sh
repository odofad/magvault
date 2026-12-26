# Part of tests/e2e-server-client.sh, sourced in order after the parts before it.
# The Encoder: 320p proxies, ad-hoc jobs, queue actions, GPU to CPU fallback (needs ffmpeg and ffprobe).

echo "== Encoder (serve's worker): 320p proxies, ad-hoc jobs, queue actions, GPU → CPU fallback"
if command -v ffmpeg >/dev/null && command -v ffprobe >/dev/null; then
ENC="$SCFG/encoders"
# ffprobe one value: <file> <stream selector> <entries>
fp() { ffprobe -v error -select_streams "$2" -show_entries "$3" -of csv=p=0 "$1" | paste -sd, -; }
job_of() { sql "select j.id from encoder_jobs j join mags m on m.id=j.mag_id where m.folder='$1' and j.type='$2' order by j.created_at desc limit 1"; }
# A mag's display name (PLAN.md D2), as `encoder show` gives it for one of its jobs.
name_of() { ms encoder show "$(job_of "$1" "$2")" | sed -n 's/^  mag       //p'; }
job_status() { sql "select status from encoder_jobs where id='$1'"; }
wait_job() { # <job> <status> [seconds]
  for _ in $(seq $(( ${3:-60} * 10 ))); do [ "$(job_status "$1")" = "$2" ] && return 0; sleep 0.1; done
  ms encoder status; sql "select status, error from encoder_jobs where id='$1'"; fail "job ${1:0:8} not $2"; }
wait_idle() { # every job finished (other mags' 320p jobs too)
  for _ in $(seq 1200); do [ "$(sql "select count(*) from encoder_jobs where status in ('queued','running')")" = 0 ] && return 0; sleep 0.1; done
  ms encoder status; fail "the queue did not finish"; }
if [ -w /dev/dri/renderD128 ] && [ -r /dev/dri/renderD128 ]; then GPU=1; else GPU=0; fi

st=$(ms encoder status)
grep -qx "queue    PAUSED (p resumes)" <<<"$st" || { echo "$st"; fail "status: queue not paused"; }
if [ "$GPU" = 1 ]; then
  grep -q "^encoder  GPU · default-320p-gpu · /dev/dri/renderD128$" <<<"$st" || { echo "$st"; fail "status: GPU backend"; }
else
  grep -q "^encoder  CPU · default-320p (GPU not usable: /dev/dri/renderD128: " <<<"$st" || { echo "$st"; fail "status: CPU backend and why"; }
fi
N1=$(name_of "$F1" 320p)
[ -n "$N1" ] && [ "$N1" != "$F1" ] || fail "the job's mag has its display name ($N1)"
ms encoder show "$(job_of "$F1" 320p)" | has -x "  folder    $F1" || fail "encoder show: the folder line"
grep -q "  320p   $N1  Field  default-320p  waiting  prio +0  1 clip(s)" <<<"$st" || { echo "$st"; fail "status: waiting 320p job of $N1"; }
pass "encoder status: backend ($([ "$GPU" = 1 ] && echo GPU || echo "CPU, GPU not usable")), queue PAUSED, waiting jobs listed"

# A 50 fps card with two audio streams (mono and 4 channels) and a non-16:9 picture.
ms projects create EncTest --require-fps 50 >/dev/null || fail "EncTest project"
E1="$W/enc/A7SIII_E"; mkdir -p "$E1/PRIVATE/M4ROOT/CLIP"
ffmpeg -v error -y -f lavfi -i testsrc=size=720x576:rate=50 -f lavfi -i sine=frequency=440:sample_rate=48000 -f lavfi -i sine=frequency=880:sample_rate=48000 \
  -map 0 -map 1 -map 2 -ac:a:0 1 -ac:a:1 4 -t 2 -c:v libx264 -g 50 -c:a aac -f mov "$E1/PRIVATE/M4ROOT/CLIP/C0001.MP4"
mkclip "$E1/PRIVATE/M4ROOT/CLIP/C0002.MP4"
out=$(ms ingest --location E2E-Field "$E1" --project EncTest --camera sony-a7siii --shoot-date 2026-12-03 --yes </dev/null 2>&1) || { echo "$out"; fail "EncTest ingest"; }
EF=$(awk '/^ingested /{print $2}' <<<"$out")
J320=$(job_of "$EF" 320p); [ -n "$J320" ] || fail "no 320p job for $EF"
ms encoder priority "${J320:0:8}" 9 | has "^320p job ${J320:0:8} for $EF: priority 9$" || fail "priority"
grep -qx "encoder queue resumed" <<<"$(ms encoder resume)" || fail "resume"
wait_job "$J320" done 120
JF1=$(job_of "$F1" 320p); wait_job "$JF1" done 120
P="$SRV/proxies/db/$EF/PRIVATE/M4ROOT/CLIP"
[ -f "$P/C0001.MP4.mp4" ] && [ -f "$P/C0002.MP4.mp4" ] || { find "$SRV/proxies"; fail "proxy names: original name + .mp4, under proxies/db/<mag>/<path>"; }
[ -z "$(find "$SRV/proxies/db/$EF" "$SRV/proxies/db/$F1" -name '.*.partial')" ] || fail "a temp file was left"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=height)" = 320 ] || fail "proxy height"
w=$(fp "$P/C0001.MP4.mp4" v:0 stream=width); [ $((w % 2)) = 0 ] && [ "$w" -ge 398 ] && [ "$w" -le 402 ] || fail "720x576 → width $w (aspect kept, even: 400)"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=r_frame_rate)" = 50/1 ] || fail "50 fps not kept"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=nb_frames)" = "$(fp "$E1/PRIVATE/M4ROOT/CLIP/C0001.MP4" v:0 stream=nb_frames)" ] || fail "frame count differs from the source"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,1,1,1,1" ] || fail "audio streams: want each of the 1 + 4 channels as a mono stream, got $(fp "$P/C0001.MP4.mp4" a stream=channels)"
[ "$(fp "$P/C0001.MP4.mp4" v:0 stream=codec_name)" = h264 ] || fail "proxy codec"
w=$(fp "$P/C0002.MP4.mp4" v:0 stream=width); [ "$w" -ge 566 ] && [ "$w" -le 570 ] && [ $((w % 2)) = 0 ] || fail "320x180 → width $w"
[ "$(fp "$P/C0002.MP4.mp4" v:0 stream=r_frame_rate)" = 25/1 ] && [ "$(fp "$P/C0002.MP4.mp4" a stream=channels)" = 1,1 ] || fail "25 fps / stereo clip as two mono streams"
[ "$(sql "select group_concat(distinct c.proxy_status) from clips c join mags m on m.id=c.mag_id where m.folder='$EF'")" = ready ] || fail "proxy_status not ready"
F1P=$(find "$SRV/proxies/db/$F1" -name '*.mp4' | head -1); [ "$(fp "$F1P" v:0 stream=height)" = 320 ] || fail "client mag proxy"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF started: 2 clip(s), $([ "$GPU" = 1 ] && echo GPU || echo CPU) profile" "$SRV"/logs/*.log || fail "job start not logged"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the " "$SRV"/logs/*.log || fail "job done not logged"
grep -q "job ${J320:0:8} for $EF started" <<<"$(grep -m1 -E "320p job [0-9a-f]{8} for .* started" "$SRV"/logs/*.log)" || fail "priority 9 job did not run first"
pass "320p proxies: priority first, height 320, aspect kept (even width), exact fps and frame count, every audio channel its own mono stream (1 + 4 ch), <name>.mp4, proxy_status ready, logged"
[ "$GPU" = 0 ] && grep -q "WARN   encoder   GPU not used, 320p jobs run on the CPU profile default-320p: /dev/dri/renderD128" "$SRV"/logs/*.log && pass "GPU not usable at start: CPU profile, one WARN"
# An interlaced clip with motion (720x576, top field first): stored as 25/1i, its proxy
# deinterlaced one frame per frame, progressive, with every frame (serval close-out a6e31e8).
E2="$W/enc/A7SIII_I"; mkdir -p "$E2/PRIVATE/M4ROOT/CLIP"
ffmpeg -v error -y -f lavfi -i testsrc2=size=720x576:rate=25 -t 2 -vf setfield=tff -c:v libx264 -flags +ilme+ildct \
  -x264-params tff=1 -g 25 -f mov "$E2/PRIVATE/M4ROOT/CLIP/C0001.MP4"
[ "$(fp "$E2/PRIVATE/M4ROOT/CLIP/C0001.MP4" v:0 stream=field_order)" = tt ] || fail "test clip is not interlaced"
# An earlier shoot date: the Encoder TUI check below expects $EF first among EncTest's mags.
out=$(ms ingest --location E2E-Field "$E2" --project EncTest --camera sony-a7siii --shoot-date 2026-12-02 --yes </dev/null 2>&1) || { echo "$out"; fail "interlaced ingest"; }
IF=$(awk '/^ingested /{print $2}' <<<"$out"); JI=$(job_of "$IF" 320p); wait_job "$JI" done 120
[ "$(sql "select c.fps from clips c join mags m on m.id=c.mag_id where m.folder='$IF'")" = "25/1i" ] || fail "interlaced fps stored"
IP="$SRV/proxies/db/$IF/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4"
[ "$(fp "$IP" v:0 stream=r_frame_rate)" = 25/1 ] && [ "$(fp "$IP" v:0 stream=nb_frames)" = 50 ] || fail "deinterlaced proxy: 25/1 and all 50 frames"
case "$(fp "$IP" v:0 stream=field_order)" in tt|bb|tb|bt) fail "proxy still interlaced";; esac
pass "interlaced source: stored 25/1i, proxy deinterlaced at 25 fps with every frame"
# Event files for outside scripts (PLAN.md D29): the ingest and the finished job, as files
# serve writes within 2 s; init's path.conf names <root>/event_folder.
EV="$SRV/event_folder/events"; pd=""
for _ in $(seq 50); do pd=$(grep -lx "mag: $EF" "$EV"/*-proxies-done.txt 2>/dev/null | head -1); [ -n "$pd" ] && break; sleep 0.1; done
[ -n "$pd" ] || { ls -la "$EV"; fail "proxies-done event of $EF"; }
mc=$(grep -lx "mag: $EF" "$EV"/*-mag-committed.txt | head -1); [ -n "$mc" ] || fail "mag-committed event of $EF"
[ "$(head -3 "$mc" | cut -d' ' -f1 | tr '\n' ' ')" = "format: seq: event: " ] && grep -qx "format: magvault-event/1" "$mc" || { cat "$mc"; fail "event file header"; }
for want in "event: mag-committed" "project: EncTest" "project_kind: real" "camera: sony-a7siii" "clips: 2" "mag_path: $SRV/mags/$EF"; do
  grep -qxF "$want" "$mc" || { cat "$mc"; fail "mag-committed: $want"; }; done
for want in "event: proxies-done" "job: $J320" "job_kind: 320p" "clips: 2" "proxies_path: $SRV/proxies/db/$EF" "mag_path: $SRV/mags/$EF"; do
  grep -qxF "$want" "$pd" || { cat "$pd"; fail "proxies-done: $want"; }; done
s1=$(sed -n 's/^seq: //p' "$mc"); s2=$(sed -n 's/^seq: //p' "$pd"); [ "$s1" -lt "$s2" ] || fail "seq order ($s1, $s2)"
[ "$(stat -c %a "$EV")" = 2750 ] && [ "$(stat -c %a "$mc")" = 640 ] || fail "events folder 2750, files 0640"
grep -q "INFO   events    event files for outside scripts are written to $EV" "$SRV"/logs/*.log || fail "serve names the events folder"
grep -qF "INFO   events    event $s2 proxies-done written: $(basename "$pd")" "$SRV"/logs/*.log || fail "a published event is logged"
pass "event files: mag-committed and proxies-done in the events folder (magvault-event/1, seq in order, 2750 / 0640)"
[ "$GPU" = 0 ] && [ "$(cat "$SRV"/logs/*.log | grep -c "GPU not used, 320p jobs run on the CPU")" = 1 ] || [ "$GPU" = 1 ] || fail "the GPU WARN is logged more than once"

# Ad-hoc job with a bad profile: fails with ffmpeg's reason; fixed profile + retry → done.
cat > "$ENC/broken.enc" <<'EOF'
format: magvault-encoder/1
id: broken
name: Broken test profile
type: custom
codec: libnope
height: 240
rate_control: crf
crf: 20
audio_codec: aac
container: mov
EOF
out=$(ms encoder new "$EF" --profile broken --file PRIVATE/M4ROOT/CLIP/C0002.MP4) || { echo "$out"; fail "new job"; }
grep -q "^custom job [0-9a-f]\{8\} for $EF queued: 1 clip(s) to custom_encode/$EF/broken/ (not a proxy)$" <<<"$out" || { echo "$out"; fail "new job message"; }
JB=$(job_of "$EF" custom); wait_job "$JB" failed
grep -q "1 of 1 clip(s) failed; first: PRIVATE/M4ROOT/CLIP/C0002.MP4: ffmpeg exit [0-9]*: .*libnope" <<<"$(sql "select error from encoder_jobs where id='$JB'")" || { sql "select error from encoder_jobs where id='$JB'"; fail "failure reason"; }
grep -q "FAILED   1 of 1 clip(s) failed" <<<"$(ms encoder status)" || fail "status shows the failure"
[ "$(ms encoder status --all | wc -l)" -ge "$(ms encoder status | grep -vc '^… ')" ] || fail "status --all lists every job"
grep -q "WARN   encoder   custom job ${JB:0:8} for $EF failed on the CPU: " "$SRV"/logs/*.log || fail "failure not logged"
sed -i 's/^codec: libnope/codec: libx264/' "$ENC/broken.enc"
grep -q "custom job ${JB:0:8} for $EF queued again" <<<"$(ms encoder retry "${JB:0:8}")" || fail "retry"
wait_job "$JB" done
CE="$SRV/custom_encode/$EF/broken/PRIVATE/M4ROOT/CLIP/C0002.MP4.mov"
[ -f "$CE" ] && [ "$(fp "$CE" v:0 stream=codec_name)" = h264 ] || fail "custom output in custom_encode/<mag>/<profile>/"
[ "$(sql "select group_concat(distinct c.proxy_status) from clips c join mags m on m.id=c.mag_id where m.folder='$EF'")" = ready ] || fail "a custom job touched proxy_status"
[ "$(sql "select requested_by from encoder_jobs where id='$JB'")" = "$ME" ] || fail "requested_by"
pass "ad-hoc job: bad profile fails with ffmpeg's reason (status, log); fixed profile + retry → custom_encode/<mag>/<profile>/, proxies untouched"

# Queue actions on waiting jobs (queue paused): priority, cancel, re-queue; errors are clear.
ms encoder pause >/dev/null
ms encoder new "$EF" --profile broken >/dev/null; JA=$(job_of "$EF" custom)
sleep 1.1   # created_at has whole seconds: B is newer
ms encoder new "$EF" --profile default-320p >/dev/null; JC=$(job_of "$EF" custom)
ms encoder priority "${JC:0:8}" 3 >/dev/null
st=$(ms encoder status)
[ "$(grep -n "${JC:0:8}" <<<"$st" | cut -d: -f1)" -lt "$(grep -n "${JA:0:8}" <<<"$st" | cut -d: -f1)" ] || { echo "$st"; fail "higher priority not listed first"; }
grep -q "custom job ${JA:0:8} for $EF cancelled" <<<"$(ms encoder cancel "${JA:0:8}")" || fail "cancel waiting"
[ "$(job_status "$JA")" = cancelled ] || fail "not cancelled"
expect_fail "retry of a done job refused" "is done; only a failed or cancelled job is retried" ms encoder retry "${J320:0:8}"
expect_fail "priority out of range" "between -9 and 9" ms encoder priority "${JC:0:8}" 12
expect_fail "unknown job" "no encoder job ffffffff" ms encoder cancel ffffffff
expect_fail "a file that is not a clip of the mag" "nope.mov is not a clip of mag $EF" ms encoder new "$EF" --profile broken --file nope.mov
expect_fail "an unknown profile" "no valid encoder profile \"ghost\"" ms encoder new "$EF" --profile ghost
grep -q "re-queued (every clip is encoded again)" <<<"$(ms encoder requeue "${JA:0:8}")" || fail "requeue cancelled"
ms encoder resume >/dev/null
wait_job "$JC" done; wait_job "$JA" done
[ "$(grep -n "custom job ${JC:0:8} for $EF started" "$SRV"/logs/*.log | cut -d: -f1)" -lt "$(grep -n "custom job ${JA:0:8} for $EF started" "$SRV"/logs/*.log | cut -d: -f1)" ] || fail "priority 3 job did not start first"
grep -q "320p job ${J320:0:8} for $EF re-queued" <<<"$(ms encoder requeue "${J320:0:8}")" || fail "requeue done 320p"
wait_job "$J320" done
[ "$(sql "select attempts from encoder_jobs where id='$J320'")" = 2 ] || fail "requeued job attempts"
# Every mag's 320p job again (PLAN.md D53): asked first, then all of them, a proxy at a time.
expect_fail "requeue --all-320p without a yes" "add --yes to go ahead" ms encoder requeue --all-320p
expect_fail "requeue: a job and --all-320p" "not both" ms encoder requeue "${J320:0:8}" --all-320p --yes
grep -qE "^[0-9]+ 320p job\(s\), [0-9]+ clip\(s\) queued again, after every other job" <<<"$(ms encoder requeue --all-320p --yes)" || fail "requeue --all-320p"
wait_idle
[ "$(job_status "$J320")" = done ] && [ "$(sql "select attempts from encoder_jobs where id='$J320'")" = 3 ] || fail "requeue --all-320p: $J320 encoded again"
[ -f "$P/C0001.MP4.mp4" ] || fail "requeue --all-320p: the proxy is there"
wait_idle
pass "queue: priority orders waiting jobs, cancel a waiting job, re-queue cancelled / done jobs, clear refusals"

# A client fetches a mag's proxies into its own cache (PLAN.md D41).
echo "local_config: $SCFG" >> "$CCFG/path.conf"   # test only: the gate's server config
proxies_here() { mc logging fetch >/dev/null && mc logging proxies "$EF" > "$W/px.out" 2>&1 && grep -q "^2 of 2 clips of .* have their proxy here$" "$W/px.out"; }
wait_for 30 proxies_here || { cat "$W/px.out"; fail "logging proxies <mag>"; }
CP=$(find "$CLI" -path "*/db/$EF/PRIVATE/M4ROOT/CLIP/C0001.MP4.mp4")
cmp -s "$CP" "$P/C0001.MP4.mp4" || fail "the proxy in the client's cache is the server's"
out=$(mc logging proxies)
grep -qx "fetch    as you play" <<<"$out" && [ "$(wc -l <<<"$out")" = 4 ] || { echo "$out"; fail "logging proxies: the cache and its one mag"; }
expect_fail "logging proxies of a mag that is not there" "no mag" mc logging proxies 2020_nothing
pass "client: all of a mag's proxies in its cache, byte for byte, and the cache listed"

# The client's Logging screen with a player beside it (a test double that shows nothing).
echo "magplay: $REPO/tests/fake-bin/magplay" >> "$CCFG/magvault.conf"
cat > "$W/play.script" <<'TUI'
wait [g] Logging
send g
wait proxy ready · paused · 0:00 / 0:40 · CH1 CH2 · 8 channels
send ]
wait paused · 0:05 / 0:40
send l
wait playing · 0:05
send k
wait paused · 0:05
send .
wait · CH1 · 8 channels
send \e
wait [g] Logging
send q
exit 0
TUI
python3 "$REPO/tests/tui_pty.py" "$W/play.script" -- "$MV" --config "$CCFG" ui --scan-root "$W/mounts-none" > "$W/play.out" 2>&1 || { cat "$W/play.out"; fail "TUI Logging with the player"; }
pgrep -f "$REPO/tests/fake-bin/magplay" >/dev/null && fail "the player outlived the screen"
pass "client TUI: Logging fetches the selected clip's proxy, opens it paused, plays, jumps and picks the sound; the player ends with the screen"

# What an outside tool offers for Logging (PLAN.md D31): a file in the imports folder, seen by
# serve, shown on the client, and applied by a person on the server.
IMP="$SRV/event_folder/imports"
[ "$(stat -c %a "$IMP")" = 3770 ] || fail "the imports folder's mode"
offer() { # <source> <lines>
  printf 'format: magvault-import/1\nsource: %s\nmag: %s\ncreated: 2026-12-26T10:00:00Z\n%b' "$1" "$EF" "$2" > "$IMP/.$1"
  mv "$IMP/.$1" "$IMP/$1--$EF.txt"
}
C1=PRIVATE/M4ROOT/CLIP/C0001.MP4; C2=PRIVATE/M4ROOT/CLIP/C0002.MP4
offer speciesnet "$C1\tanimal\tLion\t0.97\n$C1\tanimal\tKoala\t0.90\n$C2\tanimal\tLion\t0.40\n"
offered() { ms logging imports "$EF" > "$W/imp.out" && grep -q "^speciesnet · 2 value(s) for 2 item(s)" "$W/imp.out"; }
wait_for 10 offered || { cat "$W/imp.out"; fail "logging imports <mag>"; }
grep -q "import speciesnet for $EF: 2 value(s) for 2 item(s); 1 passed over, not on the species list: Koala$" "$SRV"/logs/*.log || fail "the import is not in the log"
on_client() { mc logging fetch >/dev/null && mc logging imports "$EF" 2>&1 | grep -q "C0001.MP4 .*Lion .*0.97$"; }
wait_for 30 on_client || fail "the client does not show the import"
expect_fail "logging import without a yes" "add 1 value(s) to 1 clip(s)" ms logging import "$EF"
ms logging import "$EF" --yes > "$W/imp.out" 2>&1 || { cat "$W/imp.out"; fail "logging import"; }
[ "$(sql "select group_concat(c.relative_path) from clip_animals a join clips c on c.id=a.clip_id join mags m on m.id=c.mag_id where m.folder='$EF'")" = "$C1" ] || fail "the sure animal alone is on its clip"
[ ! -e "$IMP/speciesnet--$EF.txt" ] || fail "an applied import file stays"
offer speciesnet "$C1\tbehaviour\thunting\t0.97\n"
wait_for 10 test -e "$IMP/speciesnet--$EF.txt.refused" || fail "a wrong import file is not put aside"
grep -q "WARN   logging   import speciesnet--$EF.txt refused: " "$SRV"/logs/*.log || fail "the refusal is not in the log"
pass "imports: a tool's file is offered on the server and the client, applied by a person with --yes, then removed; a wrong one is refused whole"

# The producer cannot use the Encoder: a request owned by another account is refused by serve.
PRQ=$(python3 -I -c "import uuid; print(uuid.uuid4())")
printf 'format: magvault-request/1\nrequest_id: %s\naction: encoder-pause\n' "$PRQ" > "$W/$PRQ.req"
POQ=$(python3 -I -c "import uuid; print(uuid.uuid4())")   # what the producer's t sends
printf 'format: magvault-request/1\nrequest_id: %s\naction: encoder-open\n' "$POQ" > "$W/$POQ.req"
if [ "$(id -u)" = 0 ]; then
  NOBODY=$(id -un 65534)
  for q in "$PRQ" "$POQ"; do
    chown 65534 "$W/$q.req"; mv "$W/$q.req" "$SRV/event_folder/inbox/producer/"   # owned by another account before serve sees it
    for _ in $(seq 50); do [ -e "$SRV/event_folder/answers/producer/$q.result" ] && break; sleep 0.1; done
    grep -q "Encoder actions are for the admin" "$SRV/event_folder/answers/producer/$q.result" || { cat "$SRV/event_folder/answers/producer/$q.result"; fail "producer encoder request not refused"; }
  done
  for a in encoder-pause encoder-open; do
    grep -q "WARN   encoder   $a by $NOBODY refused: Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only$" "$SRV"/logs/*.log || fail "$a refusal not logged with its whole reason"
  done
  [ "$(sql "select value from meta where key='encoder_paused'")" = no ] || fail "producer paused the queue"
  pass "an Encoder request from another account (the producer, also its TUI's t) is refused by serve and logged with the whole reason"
else
  rm -f "$W/$PRQ.req" "$W/$POQ.req"
  echo "   (producer refusal needs root to own a request as another account: not run)"
fi

# Client keys never reach the Encoder; every refusal is logged (client log, or the server log
# through the gate's queue), producer key or not.
expect_fail "a client config refuses encoder, with the reason the log gives" "\`encoder\` is a server command: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client, \`mode: client\`)" mc encoder pause
grep -q "WARN   encoder   encoder pause refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (this config directory is a client)" "$CLI"/logs/*.log || fail "client refusal not in the client log"
expect_fail "the gate refuses encoder (producer key)" "command refused by the Magvault gate: the Encoder is on the server, for the admin" gate "encoder pause" dit-a
expect_fail "the gate refuses magvault encoder (normal key)" "command refused by the Magvault gate: the Encoder is on the server, for the admin" gate "magvault encoder cancel 1234abcd" dit-b
wait_for 10 server_log_has "WARN   client    dit-b  Encoder by client key dit-b refused" || true
grep -q "WARN   client    dit-a  Encoder by client producer key dit-a refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder pause)" "$SRV"/logs/*.log || fail "gate refusal (producer key) not in the server log"
grep -q "WARN   client    dit-b  Encoder by client key dit-b refused: the Encoder is on the server, for the admin; client keys (producer or not) cannot use it (command: encoder cancel 1234abcd)" "$SRV"/logs/*.log || fail "gate refusal (normal key) not in the server log"
[ "$(sql "select value from meta where key='encoder_paused'")" = no ] || fail "a client changed the queue"
pass "client keys: encoder refused on the client and by the gate, each refusal logged (client log / server log)"

TM=$(sql "select m.folder from mags m join mag_projects l on l.mag_id=m.id and l.removed_at is null join projects p on p.id=l.project_id where p.kind='temp' and m.status='online' and exists (select 1 from clips c where c.mag_id=m.id) limit 1")
if [ -n "$TM" ]; then
  expect_fail "no ad-hoc job on a temp-project mag" "ad-hoc jobs are for mags of real projects" ms encoder new "$TM" --profile default-320p
else
  echo "   (no online temp-project mag with clips here: temp refusal not run)"
fi

# GPU → CPU fallback, and cancelling a running job: a stand-in ffmpeg on serve's PATH that
# fails every VAAPI encode (the device cannot be opened), and is slow while $W/ffslow exists.
# With $W/ffgpuok a VAAPI encode "succeeds" (an empty output file, the last argument); with
# $W/ffnodecode too, GPU decoding fails; with $W/ffnoenc every VAAPI run fails, the device
# opened (a format the card cannot take).
mkdir -p "$W/ffwrap"; REAL_FF=$(command -v ffmpeg)
cat > "$W/ffwrap/ffmpeg" <<EOF
#!/bin/sh
case " \$* " in *" h264_vaapi "*)
  [ -e "$W/ffnoenc" ] && { echo "Error while opening encoder (stand-in ffmpeg: GPU run failed)" >&2; exit 1; }
  if [ -e "$W/ffgpuok" ]; then
    case " \$* " in *" -hwaccel vaapi "*) echo x >> "$W/ffhw.count"; [ -e "$W/ffnodecode" ] && { echo "Impossible to convert between the formats (stand-in ffmpeg: no GPU decode)" >&2; exit 1; };; esac
    for a; do last="\$a"; done; : > "\$last"; exit 0
  fi
  echo "Device creation failed: -22 (stand-in ffmpeg: no VAAPI)" >&2; exit 1;; esac
[ -e "$W/ffslow" ] && [ " \$1" != " -version" ] && sleep 30
exec "$REAL_FF" "\$@"
EOF
chmod +x "$W/ffwrap/ffmpeg"
kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
grep -q "^encoder  serve is not running; from magvault.conf: " <<<"$(ms encoder status)" || { ms encoder status; fail "status without serve"; }
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/null|' "$SCFG/magvault.conf"
PATH="$W/ffwrap:$PATH" "$MV" --config "$SCFG" serve > "$W/serve-enc.log" 2>&1 &
SERVE_PID=$!
wait_serve
grep -q "^encoder  GPU · default-320p-gpu · /dev/null$" <<<"$(PATH="$W/ffwrap:$PATH" ms encoder status)" || { ms encoder status; fail "GPU backend with the stand-in device"; }
# encoder status shows what serve uses: a config change without a restart is only noted.
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/dri/none|' "$SCFG/magvault.conf"
st=$(ms encoder status)
grep -q "^encoder  GPU · default-320p-gpu · /dev/null$" <<<"$st" && grep -q "^         magvault.conf changed since serve started (encoder: gpu · CPU default-320p · GPU default-320p-gpu · /dev/dri/none); restart serve to use it$" <<<"$st" || { echo "$st"; fail "status: serve's backend, and the config change noted"; }
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/null|' "$SCFG/magvault.conf"
grep -q "changed since serve started" <<<"$(ms encoder status)" && fail "config back: no note"
pass "encoder status: serve's live backend (not the caller's reading of the config); a config change is noted until serve restarts; without serve it says so"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
grep -qF "WARN   encoder   320p job ${J320:0:8} for $EF: GPU not usable (ffmpeg exit 1: Device creation failed: -22 (stand-in ffmpeg: no VAAPI) (the VAAPI device /dev/null could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)); the rest of the job runs on the CPU profile default-320p" "$SRV"/logs/*.log || fail "GPU failure WARN, with the device hint"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the CPU (default-320p)" "$SRV"/logs/*.log || fail "fallback job not done on the CPU"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,1,1,1,1" ] || fail "CPU rerun output"
[ "$(sql "select profile_id from encoder_jobs where id='$J320'")" = default-320p ] || fail "fallback job: profile"
pass "GPU → CPU: a render device that cannot be opened is logged as WARN and the rest of the job runs on the CPU profile (done)"
# A finished job names the profile it ran with (Slice 4 report): queued as the CPU default,
# done on the GPU profile.
touch "$W/ffgpuok"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
rm -f "$W/ffgpuok"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu)" "$SRV"/logs/*.log || fail "stand-in GPU run"
grep -q "^${J320:0:8}  320p   $(name_of "$EF" 320p)  .*  default-320p-gpu  " <<<"$(ms encoder status)" || { ms encoder status; fail "finished job: the profile it ran with"; }
# A format the card cannot decode: decoded on the CPU, still encoded on the GPU. The card
# is tried once per format while serve runs (one INFO line, a fixed limit, not a fault);
# a later job goes straight to CPU decoding (serval retest 5a74744, finding 1).
touch "$W/ffgpuok" "$W/ffnodecode"; rm -f "$W/ffhw.count"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu) in [0-9]* s; fell back: 2 decoded on the CPU$" "$SRV"/logs/*.log || fail "CPU decoding, GPU encoding"
said() { grep -h "INFO   encoder   the GPU cannot decode .* (PRIVATE/M4ROOT/CLIP/C000[12].MP4 in $EF: ffmpeg exit 1: Impossible to convert between the formats (stand-in ffmpeg: no GPU decode)); .* clips are decoded on the CPU, still scaled and encoded on the GPU, until serve restarts$" "$SRV"/logs/*.log | wc -l; }
tries=$(wc -l < "$W/ffhw.count"); n1=$(said)
[ "$n1" -ge 1 ] && [ "$n1" -le 2 ] && [ "$tries" = "$n1" ] || fail "GPU decode tried and said once per format (said $n1, tried $tries)"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
[ "$(wc -l < "$W/ffhw.count")" = "$tries" ] && [ "$(said)" = "$n1" ] || fail "a later job tried the GPU again on a format it cannot decode"
[ "$(grep -c "INFO   encoder   320p job ${J320:0:8} for $EF done: .* fell back: 2 decoded on the CPU$" "$SRV"/logs/*.log | awk -F: '{s+=$NF} END {print s}')" -ge 2 ] || fail "second job: CPU decoding"
rm -f "$W/ffnodecode"
# A clip the card cannot take at all: that clip on the CPU profile; the job keeps the GPU profile.
touch "$W/ffnoenc"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
rm -f "$W/ffnoenc" "$W/ffgpuok"
grep -q "INFO   encoder   320p job ${J320:0:8} for $EF done: 2 clip(s) on the GPU (default-320p-gpu) in [0-9]* s; fell back: 2 on the CPU profile default-320p$" "$SRV"/logs/*.log || fail "per-clip CPU profile"
grep -qF "WARN   encoder   320p job ${J320:0:8} for $EF: PRIVATE/M4ROOT/CLIP/C0001.MP4 failed on the GPU (ffmpeg exit 1: Error while opening encoder (stand-in ffmpeg: GPU run failed)); it runs on the CPU profile default-320p" "$SRV"/logs/*.log || fail "per-clip CPU WARN"
[ "$(sql "select profile_id from encoder_jobs where id='$J320'")" = default-320p-gpu ] || fail "per-clip fallback: the job keeps the GPU profile"
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,1,1,1,1" ] || fail "per-clip CPU output"
pass "GPU decode first; a format the card cannot decode is decoded on the CPU (one WARN per format) and still encoded on the GPU; a clip the card cannot take at all runs alone on the CPU profile"
ms encoder requeue "${J320:0:8}" >/dev/null
wait_job "$J320" done
[ "$(fp "$P/C0001.MP4.mp4" a stream=channels)" = "1,1,1,1,1" ] || fail "CPU proxy restored"
pass "a finished job names the profile it ran with (GPU), and the CPU after a fallback"
touch "$W/ffslow"
ms encoder new "$EF" --profile hevc-hq --file PRIVATE/M4ROOT/CLIP/C0002.MP4 >/dev/null; JS=$(job_of "$EF" custom)
wait_job "$JS" running 10
grep -q "cancel requested (the running clip stops)" <<<"$(ms encoder cancel "${JS:0:8}")" || fail "cancel running"
t0=$(date +%s); wait_job "$JS" cancelled 10
[ $(( $(date +%s) - t0 )) -lt 8 ] || fail "cancel took too long"
[ -z "$(find "$SRV/custom_encode" -name '.*.partial')" ] || fail "cancelled clip left its temp file"
[ ! -e "$SRV/custom_encode/$EF/hevc-hq" ] || { find "$SRV/custom_encode/$EF/hevc-hq"; fail "cancelled job left empty folders"; }
[ -d "$SRV/custom_encode/$EF/default-320p" ] || fail "cleanup removed another job's output"
# Only the stand-in's own sleep (its whole command line), not any process that mentions
# it; the init process may take a moment to reap it.
for _ in $(seq 30); do pgrep -f '^sleep 30$' >/dev/null || break; sleep 0.1; done
pgrep -f '^sleep 30$' >/dev/null && { pgrep -af '^sleep 30$'; fail "the cancelled ffmpeg's process group is still running"; }
grep -q "INFO   encoder   custom job ${JS:0:8} for $EF cancelled (0 of 1 clip(s) done)" "$SRV"/logs/*.log || fail "cancel not logged"
rm -f "$W/ffslow"
pass "cancel a running job: ffmpeg (its whole process group) stopped within seconds, temp file and empty folders removed, logged"

kill "$SERVE_PID"; wait "$SERVE_PID" 2>/dev/null || true
sed -i 's|^vaapi_device:.*|vaapi_device: /dev/dri/renderD128|' "$SCFG/magvault.conf"
"$MV" --config "$SCFG" serve > "$W/serve3.log" 2>&1 &
SERVE_PID=$!
wait_serve
# serve's start-up line uses encoder status's wording, the reason on the same line (D6).
bl=$(ms encoder status | sed -n 's/^encoder  //p' | head -1)
[ -n "$bl" ] && grep -qF "INFO   encoder   encoder: $bl" "$SRV"/logs/*.log || { ms encoder status; grep "encoder: " "$SRV"/logs/*.log; fail "start-up backend line"; }
grep -qF "INFO   encoder   encoder: GPU · default-320p-gpu · /dev/null" "$SRV"/logs/*.log || fail "start-up line with the stand-in device"
grep -q "see the next line" "$SRV"/logs/*.log && fail "start-up line points to another line"
pass "serve's start-up line: the backend as encoder status shows it, reason included ($bl)"

# Server TUI: t opens the Encoder; + twice raises the same job although the queue re-sorts
# (hardware test 2026-12-03); p pauses and resumes; n starts an ad-hoc job.
ms encoder pause >/dev/null
ms encoder new "$EF" --profile default-320p --file PRIVATE/M4ROOT/CLIP/C0001.MP4 >/dev/null; JX=$(job_of "$EF" custom)
sleep 1.1
ms encoder new "$EF" --profile default-320p --file PRIVATE/M4ROOT/CLIP/C0002.MP4 >/dev/null; JY=$(job_of "$EF" custom)
EN=$(name_of "$EF" custom)   # the mag as the screens name it (PLAN.md D2)
cat > "$W/enc.script" <<TUI
wait t  Encoder
send t
wait Queue · PAUSED · depth 2
wait Rules: aspect kept, exact fps,
down
send +
wait for $EF: priority 1
send +
wait for $EF: priority 2
send p
wait encoder queue resumed
wait Queue · running
send p
wait encoder queue paused
send p
wait encoder queue resumed
send n
wait New job · 1 of 3 · mag
# In display-name order (D2): EncTest's 2-clip mag has the newest shoot date, so it is last
# (the interlaced one is a day older). ↓ stops at the last.
$(for _ in $(seq 40); do echo down; done)
wait ▶ $EN  EncTest  · 2 clip(s)
send \\r
wait New job · 2 of 3 · files
wait [x] whole mag (2 clip(s))
send \\r
wait New job · 3 of 3 · profile
# Profiles by file name: default-320p-gpu, default-320p, hevc-hq.
wait ▶ default-320p-gpu  (320p)
down
wait ▶ default-320p  (320p)
send \\r
# The folder name is long (D37): the destination may wrap after its label.
wait Destination (fixed):
wait custom_encode/$EF/default-320p/
send y
wait custom job
# One status row: the folder's UUID is shortened and the middle cut, so its end stays.
wait ${EF: -36:8}… queued:
wait default-320p/ (not a proxy)
send e
wait Profile Editor  ·  encoder profiles
wait default-320p.enc
wait ✓ required fields present
send \\e
wait p  Profile Editor
wait m  Project manager
send q
exit 0
TUI
rm -f "$ENC/broken.enc"
python3 "$REPO/tests/tui_pty.py" "$W/enc.script" -- "$MV" --config "$SCFG" ui > "$W/enc.out" 2>&1 || { cat "$W/enc.out"; fail "Encoder TUI"; }
[ "$(sql "select priority from encoder_jobs where id='$JY'")|$(sql "select priority from encoder_jobs where id='$JX'")" = "2|0" ] || fail "TUI: the second + changed another job"
JT=$(job_of "$EF" custom); wait_job "$JT" done; wait_job "$JX" done; wait_job "$JY" done
[ "$(sql "select clips_total, requested_by from encoder_jobs where id='$JT'")" = "2|$ME" ] || fail "TUI job"
grep -q "INFO   encoder   encoder-pause by $ME: encoder queue paused" "$SRV"/logs/*.log || fail "TUI pause not logged"
pass "Encoder TUI: t opens the queue; + + raises the same job across the re-sort; p pause / resume; n mag → files → profile → custom job through serve; e opens the encoder profiles"
else
  echo "   (ffmpeg / ffprobe not installed: Encoder section not run)"
  ms encoder resume >/dev/null
fi
