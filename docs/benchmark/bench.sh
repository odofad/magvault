#!/bin/bash
# GPU/CPU encode benchmark on the second server. Needs access to /dev/dri/renderD128 (render group, or root).
cd $HOME/enc_test
D=/dev/dri/renderD128
H=$(echo /sys/class/drm/card1/device/hwmon/hwmon*)
RES=bench_results.tsv
echo -e "name\tfps\tspeed\twall_s\tcpu_pct\tout_MiB\tout_kbps\tpsnr_avg\tssim_all\tgpu_temp_avg\tgpu_temp_max\tgpu_power_avg_W\tgpu_power_max_W\tgpu_busy_avg\tgpu_busy_max\tsclk_avg_MHz\tstart_SAST" > $RES

mk_inputs() {
  # decode-path inputs at realistic camera-card bitrates
  [ -f in_4k_h264_200M.mp4 ] || ffmpeg -hide_banner -loglevel error -y -vaapi_device $D -i src_3840x2160_crf10.mp4 -vf format=nv12,hwupload -c:v h264_vaapi -b:v 200M -maxrate 240M -g 25 -an in_4k_h264_200M.mp4
  [ -f in_4k_hevc_150M.mp4 ] || ffmpeg -hide_banner -loglevel error -y -vaapi_device $D -i src_3840x2160_crf10.mp4 -vf format=nv12,hwupload -c:v hevc_vaapi -b:v 150M -maxrate 180M -g 25 -an in_4k_hevc_150M.mp4
  [ -f in_4k_hevc10_150M.mp4 ] || ffmpeg -hide_banner -loglevel error -y -i src_3840x2160_crf10.mp4 -c:v libx265 -preset ultrafast -pix_fmt yuv420p10le -b:v 150M -x265-params log-level=error -an in_4k_hevc10_150M.mp4
  [ -f in_1080_h264_50M.mp4 ] || ffmpeg -hide_banner -loglevel error -y -vaapi_device $D -i src_1920x1080_crf10.mp4 -vf format=nv12,hwupload -c:v h264_vaapi -b:v 50M -maxrate 60M -g 25 -an in_1080_h264_50M.mp4
}

run() { # name gpu(0/1) ref scaled(0/1) -- ffmpeg args... producing $name.mp4
  local name=$1 gpu=$2 ref=$3 scaled=$4; shift 4
  local out=$name.mp4
  local start=$(TZ=Africa/Johannesburg date '+%H:%M:%S')
  local sf=""
  if [ $gpu = 1 ]; then
    sf=samples_$name.log; rm -f $sf
    ( while :; do echo "$(cat $H/temp1_input) $(cat $H/power1_input) $(cat /sys/class/drm/card1/device/gpu_busy_percent) $(cat $H/freq1_input)"; sleep 0.5; done ) > $sf 2>/dev/null & local sp=$!
  fi
  /usr/bin/time -f '%e %P' -o time_$name.txt ffmpeg -hide_banner -nostdin -y "$@" $out > ff_$name.log 2>&1
  local rc=$?
  [ -n "$sf" ] && { kill $sp; wait $sp 2>/dev/null; }
  local wall cpu; read wall cpu < time_$name.txt; cpu=${cpu%\%}
  local last=$(tr '\r' '\n' < ff_$name.log | grep -E '^frame=' | tail -1)
  local fps=$(echo "$last" | sed -n 's/.*fps= *\([0-9.]*\).*/\1/p')
  local speed=$(echo "$last" | sed -n 's/.*speed= *\([0-9.]*\)x.*/\1/p')
  local kbps=$(echo "$last" | sed -n 's/.*bitrate= *\([0-9.]*\)kbits.*/\1/p')
  local mib=$(stat -c %s $out 2>/dev/null | awk '{printf "%.1f", $1/1048576}')
  local psnr=NA ssim=NA
  if [ $rc = 0 ]; then
    if [ $scaled = 1 ]; then
      ffmpeg -hide_banner -nostdin -i $out -i $ref -lavfi '[1:v]scale=1920:1080:flags=bicubic,format=yuv420p[r];[0:v]format=yuv420p[d];[d][r]psnr' -f null - > q_psnr_$name.log 2>&1
      ffmpeg -hide_banner -nostdin -i $out -i $ref -lavfi '[1:v]scale=1920:1080:flags=bicubic,format=yuv420p[r];[0:v]format=yuv420p[d];[d][r]ssim' -f null - > q_ssim_$name.log 2>&1
    else
      ffmpeg -hide_banner -nostdin -i $out -i $ref -lavfi '[0:v]format=yuv420p[d];[1:v]format=yuv420p[r];[d][r]psnr' -f null - > q_psnr_$name.log 2>&1
      ffmpeg -hide_banner -nostdin -i $out -i $ref -lavfi '[0:v]format=yuv420p[d];[1:v]format=yuv420p[r];[d][r]ssim' -f null - > q_ssim_$name.log 2>&1
    fi
    psnr=$(grep -o 'average:[0-9.]*' q_psnr_$name.log | tail -1 | cut -d: -f2)
    ssim=$(grep -o 'All:[0-9.]*' q_ssim_$name.log | tail -1 | cut -d: -f2)
  fi
  local g="NA\tNA\tNA\tNA\tNA\tNA\tNA"
  if [ -n "$sf" ]; then
    g=$(awk '{t=$1/1000;p=$2/1e6;b=$3;s=$4/1e6; n++; ta+=t; if(t>tm)tm=t; pa+=p; if(p>pm)pm=p; ba+=b; if(b>bm)bm=b; sa+=s} END{if(n) printf "%.1f\t%.1f\t%.1f\t%.1f\t%.0f\t%.0f\t%.0f", ta/n,tm,pa/n,pm,ba/n,bm,sa/n; else printf "NA\tNA\tNA\tNA\tNA\tNA\tNA"}' $sf)
  fi
  echo -e "$name\t${fps:-NA}\t${speed:-NA}\t$wall\t$cpu\t${mib:-NA}\t${kbps:-NA}\t${psnr:-NA}\t${ssim:-NA}\t$g\t$start\trc=$rc" >> $RES
  echo "done $name rc=$rc $(date +%T)"
}

S1080=src_1920x1080_crf10.mp4
S4K=src_3840x2160_crf10.mp4
mk_inputs
ls -l in_* src_*

# ---- GPU: software decode + hwupload ----
run gpu_h264_1080_hwupload 1 $S1080 0 -vaapi_device $D -i $S1080 -vf format=nv12,hwupload -c:v h264_vaapi -rc_mode VBR -b:v 8M -maxrate 10M -an
run gpu_hevc_1080_hwupload 1 $S1080 0 -vaapi_device $D -i $S1080 -vf format=nv12,hwupload -c:v hevc_vaapi -rc_mode VBR -b:v 6M -maxrate 8M -an
run gpu_h264_4k_hwupload 1 $S4K 0 -vaapi_device $D -i $S4K -vf format=nv12,hwupload -c:v h264_vaapi -rc_mode VBR -b:v 35M -maxrate 45M -an
run gpu_hevc_4k_hwupload 1 $S4K 0 -vaapi_device $D -i $S4K -vf format=nv12,hwupload -c:v hevc_vaapi -rc_mode VBR -b:v 25M -maxrate 32M -an
# ---- GPU: hardware decode -> hardware encode ----
HW="-hwaccel vaapi -hwaccel_device $D -hwaccel_output_format vaapi"
run gpu_h264_1080_hwdec 1 $S1080 0 $HW -i in_1080_h264_50M.mp4 -c:v h264_vaapi -rc_mode VBR -b:v 8M -maxrate 10M -an
run gpu_hevc_1080_hwdec 1 $S1080 0 $HW -i in_1080_h264_50M.mp4 -c:v hevc_vaapi -rc_mode VBR -b:v 6M -maxrate 8M -an
run gpu_h264_4k_hwdec 1 $S4K 0 $HW -i in_4k_h264_200M.mp4 -c:v h264_vaapi -rc_mode VBR -b:v 35M -maxrate 45M -an
run gpu_hevc_4k_hwdec 1 $S4K 0 $HW -i in_4k_h264_200M.mp4 -c:v hevc_vaapi -rc_mode VBR -b:v 25M -maxrate 32M -an
run gpu_hevc_4k_hwdec_hevcin 1 $S4K 0 $HW -i in_4k_hevc_150M.mp4 -c:v hevc_vaapi -rc_mode VBR -b:v 25M -maxrate 32M -an
run gpu_hevc_4k_hwdec_hevc10in 1 $S4K 0 $HW -i in_4k_hevc10_150M.mp4 -vf scale_vaapi=format=nv12 -c:v hevc_vaapi -rc_mode VBR -b:v 25M -maxrate 32M -an
# ---- proxy: 4K -> 1080p H.264 ----
run gpu_proxy_4k_to_1080_hwdec 1 $S4K 1 $HW -i in_4k_h264_200M.mp4 -vf scale_vaapi=w=1920:h=1080:format=nv12 -c:v h264_vaapi -rc_mode VBR -b:v 5M -maxrate 6M -an
run gpu_proxy_4k_to_1080_hwdec_hevc10in 1 $S4K 1 $HW -i in_4k_hevc10_150M.mp4 -vf scale_vaapi=w=1920:h=1080:format=nv12 -c:v h264_vaapi -rc_mode VBR -b:v 5M -maxrate 6M -an
run gpu_proxy_4k_to_1080_hwupload 1 $S4K 1 -vaapi_device $D -i $S4K -vf format=nv12,hwupload,scale_vaapi=w=1920:h=1080 -c:v h264_vaapi -rc_mode VBR -b:v 5M -maxrate 6M -an
# ---- CPU ----
run cpu_h264_1080_veryfast 0 $S1080 0 -i $S1080 -c:v libx264 -preset veryfast -b:v 8M -maxrate 10M -bufsize 16M -an
run cpu_h264_1080_medium 0 $S1080 0 -i $S1080 -c:v libx264 -preset medium -b:v 8M -maxrate 10M -bufsize 16M -an
run cpu_h265_1080_fast 0 $S1080 0 -i $S1080 -c:v libx265 -preset fast -b:v 6M -x265-params log-level=error -an
run cpu_h264_4k_veryfast 0 $S4K 0 -i $S4K -c:v libx264 -preset veryfast -b:v 35M -maxrate 45M -bufsize 70M -an
run cpu_h264_4k_medium 0 $S4K 0 -i $S4K -c:v libx264 -preset medium -b:v 35M -maxrate 45M -bufsize 70M -an
run cpu_h265_4k_fast 0 $S4K 0 -i $S4K -c:v libx265 -preset fast -b:v 25M -x265-params log-level=error -an
run cpu_proxy_4k_to_1080_veryfast 0 $S4K 1 -i in_4k_h264_200M.mp4 -vf scale=1920:1080:flags=bicubic -c:v libx264 -preset veryfast -b:v 5M -maxrate 6M -bufsize 10M -an
run cpu_proxy_4k_to_1080_medium 0 $S4K 1 -i in_4k_h264_200M.mp4 -vf scale=1920:1080:flags=bicubic -c:v libx264 -preset medium -b:v 5M -maxrate 6M -bufsize 10M -an
run cpu_proxy_4k_to_1080_hevc10in_veryfast 0 $S4K 1 -i in_4k_hevc10_150M.mp4 -vf scale=1920:1080:flags=bicubic -c:v libx264 -preset veryfast -b:v 5M -maxrate 6M -bufsize 10M -an
# also proxy from the crf10 master for same-source comparison with GPU hwupload
run cpu_proxy_4k_to_1080_veryfast_crf10src 0 $S4K 1 -i $S4K -vf scale=1920:1080:flags=bicubic -c:v libx264 -preset veryfast -b:v 5M -maxrate 6M -bufsize 10M -an
echo ALLDONE $(date +%T)
