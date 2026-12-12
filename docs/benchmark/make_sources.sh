#!/bin/bash
# Synthetic source clips for the courage video-encode benchmark (12 Dec 2026).
# 60 s, 25 fps, testsrc2 plus temporal+uniform noise, x264 crf 10 (high bitrate, near-lossless).
set -e
mkdir -p /home/courage/enc_test && cd /home/courage/enc_test
for r in 1920x1080 3840x2160; do
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i "testsrc2=size=$r:rate=25:duration=60" \
    -vf "noise=alls=12:allf=t+u,format=yuv420p" -c:v libx264 -preset veryfast -crf 10 -threads 8 src_${r}_crf10.mp4
done
ls -l src_*
# Decode-path inputs (camera-card-like bitrates) are made by mk_inputs() inside bench.sh.
