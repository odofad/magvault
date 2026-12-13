# Assets: serval retest at 5a74744 (13 Dec 2026)

Report: ../../serval-gpu-events-5a74744-20261213.md

- cap-*.txt: tmux captures of the server TUI, 150x42 unless the name says 120x36.
- ffargs_<job>.txt and ffargs_step3.txt: ffmpeg command lines taken during each 320p job.
- samples_step2.log and samples_step3.log: the sampler, all times UTC. The columns are:
  - ts_utc
  - load
  - memAvail (MB) and swap (MB)
  - ARC (MB)
  - cpu us sy wa id
  - gpu_busy
  - ffmpeg cpu% and rss (MB)
  - mirror rd and wr (MB/s)
  - ata_err
- step2-proxy-ffprobe.txt and step3-proxy-ffprobe.txt: ffprobe of each source next to its proxy.
- step3-client-ingest.txt: serihopper's ingest output (rsync progress trimmed), then status and cards.
- step3-modes.txt: modes and owners in the new mag folder.
- step3_server.sha, FS5.serihopper.sha and FS5.serval.sha: the card hashes on serval's mag, on serihopper's copy, and on the read-only image mount.
- events/: copies of all 7 event files (made 0644 for the repo; on serval they are 0640 magvault:magvault-scripts).
- serve-log-excerpt.txt: serve's log from 16:20 to 16:49 UTC.
- step6-end-state.txt: scrub, SMART, dmesg, DB and serve at the end.
