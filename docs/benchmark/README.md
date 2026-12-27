# Video encoding benchmark on the second server (12 Dec 2026)

Benchmark of the AMD Radeon Pro WX 2100 hardware encoder/decoder (VA-API) against CPU
encoding on the second server, done to choose how magvault generates proxies from camera-card
footage (Sony XAVC / Panasonic, H.264 and HEVC, including 10-bit HEVC).

All runs finished between 20:12 and 22:05 SAST on 12 December 2026.

## Hardware and software

- HP ProLiant DL385p Gen8 (the second server)
- 1x AMD Opteron 6320, 8 cores (no integrated GPU or video encoder)
- AMD Radeon Pro WX 2100, Polaris12, 2 GB, PCI 05:00.0, PCIe x8 at 5 GT/s (PCIe 2.0)
- Ubuntu 26.04.1, kernel 7.0.0-48
- Mesa 26.2.4 (radeonsi), libva 2.22.0, ffmpeg 8.0.1
- amdgpu driver; VCE (encode) and UVD (decode) initialised at boot

## Files

- `make_sources.sh`: generates the synthetic source clips
- `bench.sh`: runs every benchmark, records timing, CPU %, size, PSNR/SSIM and GPU samples
- `bench_results.tsv`: raw results (reconstructed copy, see note in results file)
- `results_20261212.txt`: results with summary and caveats

## Method

- Sources: 60 s, 25 fps, `testsrc2` plus temporal and uniform noise, encoded with x264
  crf 10 (high bitrate: about 189 Mb/s at 1080p, about 757 Mb/s at 4K).
- Decode-path inputs made from those sources: 1080p H.264 about 51 Mb/s, 4K HEVC about
  168 Mb/s, 4K HEVC Main10 about 151 Mb/s. The 4K H.264 input meant to be 200 Mb/s came
  out at only about 21 Mb/s, which lowers the PSNR/SSIM of the runs that used it.
- GPU paths:
  - `hwupload`: software decode, upload to GPU, VA-API encode.
  - `hwdec`: full hardware pipeline (`-hwaccel vaapi -hwaccel_output_format vaapi`).
  - Proxy: 4K to 1080p H.264 with `scale_vaapi`.
- Targets (VBR on GPU, bitrate mode on CPU): H.264 1080p 8 Mb/s, HEVC 1080p 6 Mb/s,
  H.264 4K 35 Mb/s, HEVC 4K 25 Mb/s, proxy 5 Mb/s.
- CPU: libx264 preset veryfast and medium, libx265 preset fast.
- Quality: PSNR and SSIM against the crf10 source (proxies against a bicubic downscale).
  This ffmpeg build has no libvmaf.
- GPU temperature, power and busy sampled every 0.5 s from amdgpu hwmon and
  `gpu_busy_percent`.

## Results

| Run | fps | speed | CPU % | size MiB | PSNR dB | SSIM |
|---|---|---|---|---|---|---|
| gpu_h264_1080_hwupload | 46 | 1.84 | 567 | 62.1 | 37.24 | 0.858061 |
| gpu_hevc_1080_hwupload | 59 | 2.35 | 688 | 42.9 | 36.97 | 0.855655 |
| gpu_h264_4k_hwupload | 12 | 0.477 | 554 | 276.5 | 37.26 | 0.855065 |
| gpu_hevc_4k_hwupload | 15 | 0.616 | 748 | 178.2 | 36.98 | 0.852225 |
| gpu_h264_1080_hwdec | 46 | 1.86 | 12 | 62.1 | 37.06 | 0.858229 |
| gpu_hevc_1080_hwdec | 59 | 2.34 | 15 | 42.9 | 36.84 | 0.855335 |
| gpu_h264_4k_hwdec | 12 | 0.463 | 3 | 239.8 | 34.31 | 0.837030 |
| gpu_hevc_4k_hwdec | 21 | 0.839 | 6 | 178.4 | 34.28 | 0.837020 |
| gpu_hevc_4k_hwdec_hevcin | 16 | 0.639 | 9 | 178.6 | 36.70 | 0.850991 |
| gpu_hevc_4k_hwdec_hevc10in | 21 | 0.839 | 12 | 178.5 | 36.70 | 0.851070 |
| gpu_proxy_4k_to_1080_hwdec | 46 | 1.83 | 13 | 36.4 | 39.44 | 0.958090 |
| gpu_proxy_4k_to_1080_hwdec_hevc10in | 44 | 1.75 | 23 | 39.8 | 41.98 | 0.965795 |
| gpu_proxy_4k_to_1080_hwupload | 15 | 0.615 | 745 | 39.7 | 41.87 | 0.965146 |
| cpu_h264_1080_veryfast | 31 | 1.23 | 727 | 57.5 | 36.74 | 0.849836 |
| cpu_h264_1080_medium | 14 | 0.572 | 754 | 57.4 | 37.18 | 0.854653 |
| cpu_h265_1080_fast | 9.3 | 0.373 | 617 | 43.1 | 36.89 | 0.855053 |
| cpu_h264_4k_veryfast | 7.2 | 0.286 | 729 | 250.6 | 36.75 | 0.846615 |
| cpu_h264_4k_medium | 3.2 | 0.128 | 743 | 251.3 | 37.20 | 0.851462 |
| cpu_h265_4k_fast | 2.1 | 0.0847 | 645 | 179.5 | 36.95 | 0.851450 |
| cpu_proxy_4k_to_1080_veryfast | 55 | 2.19 | 731 | 35.0 | 39.89 | 0.959785 |
| cpu_proxy_4k_to_1080_medium | 31 | 1.22 | 679 | 34.9 | 39.92 | 0.959674 |
| cpu_proxy_4k_to_1080_hevc10in_veryfast | 15 | 0.601 | 769 | 35.7 | 42.61 | 0.965412 |
| cpu_proxy_4k_to_1080_veryfast_crf10src | 13 | 0.511 | 776 | 35.9 | 42.51 | 0.966864 |

CPU % is relative to one core (800 % = all 8 cores).

Key points:

- 1080p: GPU H.264 46 fps and GPU HEVC 59 fps, versus CPU x264 veryfast 31 fps,
  x264 medium 14 fps and x265 fast 9.3 fps, at similar quality (PSNR about 37 dB).
- 4K: GPU H.264 12 fps and GPU HEVC 15-21 fps, versus CPU x264 veryfast 7.2 fps,
  x264 medium 3.2 fps and x265 fast 2.1 fps. No 4K encode reached real time (25 fps).
- Proxy 4K to 1080p H.264: the full GPU pipeline reached 46 fps from H.264 and 44 fps
  from HEVC 10-bit, using only 13-23 % CPU. CPU x264 veryfast reached 55 fps on the
  low-bitrate H.264 input, but only 15 fps on HEVC 10-bit and 13 fps on the crf10 master,
  and used about 7-8 cores throughout.

## Limits

- HEVC encode is 8-bit Main only. HEVC Main10 can be decoded but not encoded;
  a 10-bit encode attempt failed.
- No B-frames from the VA-API encoders (max reference frames l0=1, l1=0); GPU outputs
  contained only I and P frames, while x264 used B-frames.
- Encode and decode maximum is 4096x4096, so 4K is supported for H.264 and HEVC.
- vainfo listed no VP9 decode on this driver.
- ROCm does not run on this card/board combination; OpenCL (Mesa) and Vulkan work.
- `/dev/dri/renderD128` (the AMD card) is owned by group `render`. A user must be in the
  `render` group to use VA-API without root; the second server user was not, so the tests ran as root.
- Software decoding of very high bitrate 4K (the 757 Mb/s crf10 master) limits the
  hwupload paths to about 12-15 fps.
- Bogus GPU sensor samples: some sysfs reads returned garbled values.
  `gpu_hevc_1080_hwupload` shows temp 189/7996 C and huge busy figures,
  `gpu_h264_4k_hwdec` temp max 7969 C, and `gpu_hevc_4k_hwdec` and
  `gpu_proxy_4k_to_1080_hwupload` show power max about 715 W. Valid readings were
  28-40 C and about 6-17 W. `gpu_busy_percent` tracks the graphics engine, not the
  video encode/decode blocks, so it reads low during video-only work.
- The kernel log check for amdgpu/VCE errors after the runs was not completed because
  The second server went offline on the LAN afterwards. All 23 runs exited with rc=0.

## Recommendation for magvault proxies

Use the full VA-API pipeline on the WX 2100:

```
ffmpeg -hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi \
  -i INPUT -vf scale_vaapi=w=1920:h=1080:format=nv12 -c:v h264_vaapi -b:v 5M -maxrate 6M out.mp4
```

It gives about 1.8x real time for 1080p25 proxies from 4K, leaves the CPU mostly free for
checksums and copies, and decodes HEVC 10-bit in hardware.

Fallback when VA-API is unavailable: `libx264 -preset veryfast`. It is fine for H.264
sources but slow for 4K HEVC 10-bit, and it occupies the CPU.

Keep camera masters untouched; proxies are 8-bit H.264 without B-frames.
