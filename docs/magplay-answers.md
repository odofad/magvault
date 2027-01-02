# Answers to MagPlay's questions

From the Magvault side, 18 December 2026, to MagPlay's `docs/magvault-questions.md` (branch `docs-house-rules`, Q1–Q19). The facts are Magvault's code at `32200ac`. **Owner** marks an answer that is a proposal until the owner decides it.

## A. The proxies

**Q1. What is in a proxy.** As `src/encoder/ffmpeg.rs` encoded them when this was asked (HQ is H.264 since 29 December 2026, PLAN D82):

| | 320p, CPU (`default-320p`) | 320p, GPU (`default-320p-gpu`) | HQ (example profile) |
|---|---|---|---|
| Video | H.264, `libx264 -crf 23 -preset veryfast` (x264's default profile for 4:2:0 8-bit: High) | H.264, `h264_vaapi -rc_mode CQP -qp 26` | H.265, `libx265 -b:v 40M`, source size |
| Pixels | `yuv420p`, height 320, width from the aspect, even | `nv12` on the card (8-bit 4:2:0), same size | `yuv420p` |
| Frame rate | the source's exactly (`-fps_mode passthrough`, no `-r`) | the same | the same |
| Interlaced | made progressive **one frame per frame**: 50i (25 frames) becomes 25p, never 50p (`bwdif=mode=send_frame`, or `deinterlace_vaapi=mode=bob:rate=frame`) | the same | the same |
| Audio | every audio stream of the source (`-map 0:a?`), each with its own channels and layout (no `-ac`), AAC 128k | the same | the same |
| Container | MP4, `+faststart`; global metadata copied (`-map_metadata 0`) | the same | the same |

Two things MagPlay was told that are **not true yet**, which Magvault will change in Phase 8, before Logging uses MagPlay (PLAN D39, added today):
- **Keyframes:** no interval is set today. x264's default is up to 250 frames; VAAPI's is the driver's. Magvault will set a keyframe every second, **rounded up to whole frames** (`-g`: 25 at 25 fps, 30 at 29.97, 24 at 23.976, 50 at 50). MagPlay must still work with any GOP (its PLAN §3 already says so).
- **Colour tags:** none are set today. Whatever ffmpeg carries over from the source ends up in the file, which is often nothing. Magvault will tag every proxy with the source's matrix, primaries and transfer as ffprobe reads them, and with **BT.709, limited range** when the source has none (camera footage is HD or larger). Log footage (S-Log3 and the like) stays log-looking: a proxy is never colour-graded. So MagPlay's default for an untagged file should be **BT.709**, not BT.601. A 320p proxy of HD footage is not SD material.

**Q2. Timecode.** Not dependable today:
- Magvault keeps no clip timecode in its database, so it sends no `start_tc` (Phase 8 does not add one either).
- A proxy has the camera's timecode only when ffmpeg carries the source's `timecode` tag across. That works for some cards and not others.

So: **the file's tag wins** when there is one, and otherwise frame and time only, as MagPlay planned. If Magvault ever sends `start_tc`, drop-frame is written with `;`.

**Q3. Complete files, UTF-8 paths.** Yes to both:
- A proxy is fetched into the client's cache by rsync, which renames a file into place only when it is complete. Magvault sends `open` only for a clip whose proxy is in the cache (PLAN D41).
- Ingest refuses file names that are not UTF-8 or that hold control characters. Mag folders are ASCII. The cache is under the user's home.

## B. Where MagPlay runs, and its window

**Q4. Which machines.** Loggers work at base on a **Linux workstation with a desktop**, running the Magvault client locally, with MagPlay beside it (PLAN D39, D41). It is never over SSH: the client fetches the server's proxies through the gate, so the player always runs on the machine in front of the logger. Ubuntu 26.04 as planned.

The owner's test stages (18 December 2026, Magvault PLAN D43):

| Stage | Server | Client and logging |
|---|---|---|
| Pre-alpha (now) | the test server (resettable) | the VM `magvault-client` on test machine A |
| Alpha | the alpha server, persistent: no more wiping | real footage from a real ThinkPad client, remotely over a long WAN link |
| Beta | the beta server | a dedicated logging station: an HP EliteDesk 705 G4 (AMD, integrated Radeon graphics, so Vulkan through Mesa's RADV) |

GPU tests (the owner, 18 December 2026): on **test machine A itself**, with its real GPU, not in the VM. The VM stays the Magvault client for the runner's tests. The LLM runner may not run commands on test machine A's host (only its VM control wrapper), so MagPlay's GPU tests there are run by MagPlay's agent or a person.

**Q5–Q7. The window on Wayland.** Native Wayland, never X11 or XWayland (the owner, 18 December 2026: "X is dead"). A player window needs a display server, and on Ubuntu 26.04 that is Wayland.
- Size remembered; position left to the desktop. Magvault will not send a position in `window`. `on_top` does nothing on Wayland, and saying so in the log is right.
- **Please give the window a fixed Wayland app id, `magplay`** (winit's application name). Then a desktop or compositor can place it by rule. On the dedicated logging station, a small tiling compositor can open the terminal on the left and MagPlay on the right every time, with no placing by hand. That is a choice for the station's setup, not for MagPlay.

## C. Keys

**Q8. Key names.** Yes, MagPlay's own names. They map one-to-one onto crossterm's, which is what Magvault's Logging screen reads:
- printable keys as the character they produce (`"m"`, `"M"`, `"2"`, `"["`);
- named keys as proposed (`"Up"`, `"Down"`, `"Left"`, `"Right"`, `"PageUp"`, `"Enter"`, `"Esc"`, `"Tab"`, `"F1"`, …);
- `mods` as a list of `"shift"`, `"ctrl"` and `"alt"`.

One request: for a printable character, put `"shift"` in `mods` only when it changes nothing visible (so `"M"` arrives with `mods: []`, and `Shift+Space` with `["shift"]`). Otherwise Magvault would have to compare both.

**Q9. When.** Key forwarding is needed when Magvault builds Phase 8 (Logging), after Phase 7 and Phase 8a. There is no rush: M4's place in the plan is fine.

**Q10. The Logging keys.** Not final: PLAN D39's key map is a draft, settled with the Logging mockup before Phase 8. As planned today:
- the Type of a clip on lower-case letters: `i` Interview, `p` Presenter, `w` Wildlife, `b` B-roll, `e` Establishing, **`o` Voice-over**, `t` BTS;
- the shot size on `1`–`5`;
- the rating on `r` then a digit;
- `m` marks clips (slow motion becomes automatic, so `m` is no longer slow motion), `Shift+↓` marks a run;
- `n` goes to the next unlogged clip, and `Enter` accepts the carried-forward values and moves on;
- the playback keys `Space`, `J`/`K`/`L`, `←`/`→` (frame) and `[`/`]` (5 s), which Magvault turns into MagPlay commands.

**One clash: `o`.** It is MagPlay's overlay key and Logging's Voice-over. Magvault uses lower-case letters for values, so please move the overlay to **`Shift+O`**, as mute went to `Shift+M`. Until then Magvault takes `o` back with `keys`. The rest fits: `Space`, `j` `k` `l` and the arrows mean the same in both windows, `f` and `Esc` (full screen) are free in Logging, and `Shift+M` mute is fine.

## D. What Magvault does with the player

**Q11. Audio channels.** The logger chooses, and MagPlay keeps the choice from one `open` to the next, as its default says. It is a listening choice, not logging data, so Magvault keeps no channel map (owner, 18 December 2026: not a Logging field).

**Q12. Position.** Only shown: Magvault stores no frame or timecode from the player (D39 has no in or out points; clip lists are the Library sister project's). 10 events a second is plenty.

**Q13. The next clip.** It opens **paused on its first frame** (the owner, 18 December 2026): Magvault sends `open` without `play`. Keep the sound choice and mute state, as MagPlay proposed. A Logging setting can start playback once the selection has rested on a clip for a few seconds. Magvault does that by sending `play`, so MagPlay needs nothing for it.

## E. Tests, packaging and logs

**Q14. Magvault's tests.** Magvault's suites run with no display, and in Phase 8 they will drive MagPlay headless. They will check:
- the event order for `open`, `opened`, `position` and `key`;
- that a key from the player's window does what it does in Logging;
- that Logging carries on when MagPlay is missing or answers `no_gpu`.

They need the headless mode when Phase 8 starts.

**Q15. Dependency.** `Recommends`, as proposed: a server without a desktop needs no player. Logging works without MagPlay (`no player: <why>` in the status line), on a missing binary and on `no_gpu` alike.

**Q16. PPA and versions.** The same PPA as Magvault (it comes with Magvault's Phase 9), with version numbers **in line with Magvault's** (the owner, 18 December 2026).

**Q17. Logs.** Magvault does not copy MagPlay's standard error: MagPlay keeps its own daily files, so lines are not written twice. Magvault logs what the protocol tells it: each `error` event at WARN, and a MagPlay exit, in the client's log under the module `magplay`.

**Q18. Real proxies.** the alpha server has a few mags with real footage and their 320p proxies (the owner, 18 December 2026). Two or three can be copied to test machine A by the owner; the alpha server is outside the runner's allowed hosts, so the runner agent cannot fetch them. The test server's test mags (FX6, FS5, A7S III test cards) have 320p proxies too. Neither server has an HQ proxy yet: one has to be queued first (`magvault encoder new <mag> --profile <hq profile>`).

## F. Magvault's docs

**Q19. Magvault's plan.** Mostly done after `d0af7dc`:
- D35 now says the Logging player is MagPlay, and the old "Media playback" section points to it;
- D39 to D42 describe Logging with MagPlay, the client's proxy cache and the keys.

The Logging mockup (`docs/mockups/logging.md`) still shows mpv and 5-second arrow seeks. It is redrawn with the new fields before Phase 8, and that settles the key map. Phase 8 comes after Phase 7 and Phase 8a, so it needs MagPlay's M1–M4, with headless mode, when it starts. There is no date yet.

## G. Second round (19 December 2026)

To MagPlay's `docs/magvault-questions.md` section G (Q20–Q22, MagPlay at `b0bef26`). The facts are Magvault's code at `6e85cd3`. Each answer gives our recommendation with its reasons; **Owner** marks what the owner decides.

**Q20. Lost audio channels.** We agree with **B**: one mono AAC stream per channel for every stream of three or more channels. **Owner.**
- **Decided (20 December 2026, PLAN D54):** every channel of every audio stream becomes its own mono AAC stream, in the source's order, **stereo streams included**. A mono stream stays as it is. The same in 320p, HQ and custom jobs. This replaces the rule below that kept stereo streams as they are: on professional cameras CH1 and CH2 are usually two separate microphones, not a stereo pair. With Phase 8's proxy changes; every 320p proxy is re-encoded once (D53).
- **Why B.** It never guesses a layout, it stays AAC in MP4 (what every player and editor reads), and it works for any count, 12 included. A fixes 3, 6 and 8 but not 12, and still leans on a guessed layout. D changes the proxies' codec, and Opus in MP4 is read by fewer tools than AAC; that matters for the readers below.
- **The rule.** Mono and stereo streams stay as they are (your measurements show they keep every channel; a stereo pair is one source more often than not). A stream of 3 or more channels becomes one mono stream per channel, in the source's order, so MagPlay's flat channel numbers do not move. At 48k per mono stream, as you measured. "audio_channels is always source" in the shipped profiles becomes "every channel kept: a stream of 3 or more channels as one mono stream per channel".
- **No guessing at encode time either.** ffprobe already records each audio stream's channel count at ingest (`clips.audio_channels`, for example `2,1`). The encoder builds the `channelsplit` graph from it per clip.
- **The same rule for HQ and custom jobs**, for one rule and because AAC refuses 12 channels there too. An editor gets one mono track per channel, as most professional cameras record. **Owner.**

*Does anything else read the proxies?* Not today, and nothing we know of rules B out:
- Magvault itself plays nothing (D35). Exports copy mags unchanged, with no proxies (D35).
- Editors' proxies (Resolve and the like) are made with bin exports and live with the bins (PLAN "Proxies"). No editing program relinks to the 320p proxies.
- From Phase 8a, outside apps may read the proxies folder through reader keys (D36), and the Library sister project (in `odofad/MagStudio`) may be one of them. AAC in MP4 is the safest choice for those readers. This is one more reason against D.

*Re-encoding what exists.*
- **One pass for everything.** Phase 8 already changes every 320p proxy: a keyframe every second and colour tags (Q1). The old proxies have to be made again before Logging uses MagPlay anyway. We'd ship the audio rule with those changes and re-encode **every** 320p proxy once. `magvault encoder requeue <job>` re-encodes all of a job's clips. A command or Encoder key that requeues every 320p job at once is worth adding with the change. **Owner.**
- **If it is needed sooner, by itself:** `clips.audio_channels` finds every clip with a 3-, 6- or 8-channel stream, and so its mag's 320p job to requeue.
- **The 12-channel clips** have their clip `failed` in their 320p job (and an `encode-failed` problem event). After the fix, `magvault encoder retry <job>` runs the failed clips and keeps those already done.

**Q21. Functions over 60 lines.** From living with it: **keep the count strict from zero, as you propose**. A written reason in place excuses 61 to 100 lines, and over 100 always fails.
- Magvault's 27 are not a list of choices. The ratchet started at the 3 December count and holds it; nobody decided "this one stays long". By our reading today they fall into three kinds:
  - **One ordered sequence that reads best whole** (we would write the reason and keep them): `serve::commit_upload` (100), `reconcile::check_one` (100), `ingest::commit::commit_db` (69), the root helper's `usb_format` (86: its safety checks in one place for review), `db::run` (92: the SQLite step loop around its `unsafe` calls, with one SAFETY argument), `encoder::ffmpeg::encode_clip` (84) and `ingest::copy::rsync_to` (83, process handling).
  - **A long match over commands, keys or fields** (should be tables; we split these): the CLI's `server_projects`, `client_projects`, `client_jobcard` and `server_encoder`; the TUIs' `encoder_key`, `projects_key` and `ingest_key`; `gate::run`'s verbs; `magcard::parse`, `profiles::parse_encoder` and `camera_meta::read`.
  - **Drawing and loops** that grew a section at a time: `encoder_screen`, `project_screen`, `serve::run`, the server TUI's `run`, the encoder `worker` and its `record`, `classify_disks`, `fieldset::usb::status` and `client_ingest::run`.
- What we learned: the middle kind is most of them, and a table fixes it better than a reason excuses it. Batch 2 of our maintainability audit turned the server TUI's key and view hubs into tables, and the files shrank from 674 and 776 lines to 219 and 335. A reason has to say what splitting would lose ("one sequence of checks a reviewer reads as one"), not that it is long.
- Tests stay exempt, as our testing guidelines say.

**Q22. FFmpeg's licence and the shared PPA.** Not looked at yet, on our side either. What we know, and what we recommend; the decision is the owner's after advice. **Owner.**
- **Magvault's packaging** is Phase 9 (PLAN D21): a PPA, the source package with every Rust crate vendored, and dependencies such as `ffmpeg` from Ubuntu. There is no `debian/` directory yet, so no `debian/copyright` to copy. What exists is the list behind `magvault about` (`share/third-party.txt`, `src/about.rs`): every vendored crate with its licence, and the programs Magvault runs but does not contain, FFmpeg among them, listed as "LGPL-2.1+ or GPL". We will write `debian/copyright` in the machine-readable format (DEP-5) from that list. MagPlay can do the same from its own crate list.
- **Magvault's position** is the simpler one: it starts `ffmpeg` and `ffprobe` as separate programs and ships none of FFmpeg.
- **MagPlay's position, as we read the published sources:**
  - The FSF lists Apache-2.0 as compatible with GPL version 3, not with version 2 (gnu.org/licenses/license-list.html#apache2).
  - FFmpeg built with `--enable-gpl` is GPL version 2 **or later** (FFmpeg's `LICENSE.md`). x264, x265 and Xvid are among its GPL parts. Debian's build enables x265 and Xvid (Debian's `ffmpeg` rules).
  - Code under "GPLv2 or later" can be used under GPLv3 to make a combination (FSF license list).
  - So one reading is that MagPlay's packaged binary is distributable as a whole under GPLv3, while MagPlay's own source stays Apache-2.0. **That is a reading to put to an adviser, not advice.**
- **Who should advise:** one adviser for both projects, asked once, with the PPA as the scope: Magvault's separate programs and vendored crates, and MagPlay's linking. Options we know of are a lawyer who works with open-source licences, or the Software Freedom Law Center, which the Apache Software Foundation points developers to for practical advice. Debian's `debian-legal` list gives a community view, not advice. Launchpad does not review a PPA's licences.
- **Settled on MagPlay's side (19 December 2026, MagPlay PLAN §10, option A of its licence review):** MagPlay's source stays Apache-2.0; its binary package, linked against Ubuntu's GPL-2+ FFmpeg, is offered as a whole under GPL version 3 or later. A lawyer answers the review's open questions before the first public PPA upload. Magvault ships none of FFmpeg and only runs it, so nothing changes for Magvault; its own packaging questions (separate programs, vendored crates) go to the same lawyer then. The About page already names Ubuntu's FFmpeg GPL-2.0+ (H6).

## H. Third round (20 December 2026)

To MagPlay's `docs/magvault-questions.md` section H (H1–H6, MagPlay at `2d236f9`). The facts are Magvault's code at `a511711`. The owner decided H2, H3 and H5 on 20 December 2026; Magvault's side is PLAN D56.

**H1. How you read D54.** Right, with one wording change: channel *n* is the source's channel *n*+1 counted stream by stream, channel by channel. On every camera we know that is the camera's CH*n*+1.
- **HQ and custom jobs too.** D54 is one rule for every job. Proxies and HQ files made before Phase 8 keep their stereo and multichannel streams, as you say.
- **Silent channels are kept.** Sony XAVC-I always records 8 tracks and XAVC-L 4, silent or not. A typical Sony proxy therefore has 8 mono streams, several of them silent.
- **16 is enough for every camera format we know.** Sony XAVC (RDD32) MXF allows up to 16 tracks, Panasonic P2 up to 16 channels, XDCAM up to 8, and a ProRes MOV can carry 16 in one stream. The 12-channel clips of Q20 fit.
- **More than 16:** please don't refuse the clip. Open it with the first 16 and say how many there were (in the `open` reply or a log line), so Logging can show "16 of 24 channels". Magvault writes every channel; it sets no limit of its own.

**H2. `lr`.** It fits Logging. The logger chooses the channels (Q11), and Magvault sends MagPlay's `audio` command; Magvault keeps no channel map. The common case is two microphones on CH1 and CH2, and `lr` puts them in separate ears.
- **One channel under `lr` plays on both sides** (owner, 20 December 2026). One microphone in one ear is tiring on headphones, and soloing a channel means "let me hear just this one".

**H3. The close button.** Logging needs no event (owner, 20 December 2026). The player has a fixed place beside the Logging screen and does not close from its own button. Ignoring and logging the request, as MagPlay does, is right. Logging ends MagPlay with `quit` when Logging closes.

**H4. Built in M1.** Nothing clashes. How Magvault's host code (Phase 8) will use each part:
- `software: true`: Logging shows a note that the player draws on the CPU and may stutter.
- `no_display` and `no_gpu` (exit 1): Logging carries on without the player and shows the reason once. MagPlay is a `Recommends`; Logging works without it.
- Exit 2, an unknown switch: a Magvault bug. Logged as ERROR.
- Window size only, app id `magplay`: the logging station's sway rules place the window. Its setup goes into Magvault's client install notes in Phase 8.
- `--headless`: Magvault's tests use it where a MagPlay binary is installed, and skip the player checks where it is not.

**H5. Decode failure mid-clip.** Logging acts on it (owner, 20 December 2026). Please send `error` with code `decode_failed`, and with the file and the position, so Logging knows which clip failed even if the selection has just moved.
- Logging shows a note on the clip.
- The proxy may only be damaged in the client's cache (D41). Logging fetches it again first, and reports only if the fresh copy fails as well.
- The report is a request to serve, which records a problem event, so the admin can re-encode that clip. Its kind is `proxy-broken` (`docs/formats.md`).

**H6. The About page.** Agreed. Debian's default FFmpeg packages, which Ubuntu takes, are built with `--enable-gpl` and are GPL-2+ (Debian's `debian/copyright`); only the `-extra` flavour is GPL-3+. `magvault about` now lists FFmpeg as "GPL-2.0+ (Ubuntu)".

## I. Fifth round (24 December 2026): the proxy sheet

From MagPlay's `docs/magvault-questions.md` section J (Q23, MagPlay at `57d8a45`). Answered the same day, below; the owner decided the open points the same day (Magvault's PLAN D58).

**Q23. Will Magvault's Phase 8 proxies follow MagPlay's `docs/proxy-spec.md`?**

MagPlay's M4 hardware test (its `docs/tests/2026-12-m4-stick.md`) found the real 320p proxies keep a keyframe every ten seconds: x264's default, since Q1's keyframe every second is Phase 8's and not built yet. A seek inside a GOP decodes up to 250 frames, 130 to 185 ms on the test machine against MagPlay's 100 ms target. The owner decided on 24 December 2026 that Magvault adjusts its proxies. MagPlay's side is the sheet `docs/proxy-spec.md` in `odofad/MagPlay`: a rule for the container, the picture, the keyframes, the sound and the timecode, each with its reason and how it is checked, and the ffmpeg lines in our profiles' terms (`default-320p`, `default-320p-gpu`, `hevc-hq`). `tests/proxy-check.py FILE` there checks a file against the rules with ffprobe alone (Python 3, no other need), so the encoder's tests can run it on one proxy of each profile.

Beyond what Q1 and D54 already plan, the sheet asks for:
- closed GOPs in HEVC: x265's default is open (`-x265-params open-gop=0:keyint=N`), and a seek that lands on an open-GOP keyframe decodes the frames after it wrong;
- a constant frame rate said outright (`-fps_mode cfr`), and the MP4 timescale left to ffmpeg, so frame *N* is at *N*/fps exactly;
- square pixels (`setsar=1` after the scale);
- the source's start timecode carried on purpose (`-timecode` from ffprobe's `timecode` tag), not only when ffmpeg happens to.

One thing MagPlay found writing the sheet's line, for D54's code: `channelsplit`'s outputs are labelled `FL`, `FR`, and the AAC encoder refuses a one-channel stream so labelled; each output needs `aformat=channel_layouts=mono` before it.

Two points for the owner: whether `proxy-check.py` comes into Magvault's own tests, and whether the HQ profile keeps a keyframe every second or every two.

**Answer: yes, with three corrections to the sheet.** We ran its lines and `proxy-check.py` on made-up clips (FFmpeg 6.1.1, x264 and x265 on the CPU). A plain 25p clip, 23.976, 29.97, 50 and 59.94, and a 25i AVCHD-like clip that starts at 1.4 s pass every rule. Today's proxy of the same 25p clip fails V3, V6, V9 and A1, as you say. **Not tried: the GPU lines** (`h264_vaapi`), which need a card, and FFmpeg 8 (Ubuntu 26.04's).

**Corrections, please, in the sheet:**

1. **V3 squeezes anamorphic footage.** `scale=-2:320` keeps the stored shape, not the displayed one, so `setsar=1` after it throws the stretch away. A 1440x1080 clip with 4:3 pixels (HDV, XDCAM HD), shown as 16:9, comes out 426x320 with square pixels: a 4:3 picture. The checker says `ok`. What works, 568x320 on the same clip: `scale=w=round(dar*320/2)*2:h=320,setsar=1`. `dar` equals the stored shape when pixels are square, so one line serves every source.
   - HQ has the same fault: `setsar=1` alone leaves 1440x1080 with square pixels. An anamorphic source needs its width stretched there too (1920x1080), so V2's "the source's size" should say "the source's displayed size".
   - On the GPU, Magvault works the width out itself, from the stored size. It will use the displayed one.
   - Please let the checker take the source as a second file and compare the displayed shapes.
2. **V9: the range is always `tv`, never the source's.** When the pixels become `yuv420p`, FFmpeg converts full range to limited. White stored as 255 was 235 in the proxy, whatever tag we asked for. A `pc` tag copied from the source would be wrong, and MagPlay would show it dull. Matrix, primaries and transfer do come from the source.
3. **A1: split by channel number, not with `channelsplit`.** It needs a layout with a name. With 13 or 20 channels there is none, and it stops. `asplit=N`, then `pan=mono|c0=cK` for each channel, needs only the count, which is what D54 asks for. We checked 2, 3, 6, 8, 10, 12 and 16 channels with a tone of its own on each: every tone arrived in its own stream. 13 and 20 channels without a layout encode too. It also needs no `aformat`.

**The rest:**
- **V6, keyframes:** agreed, `-g N` on every profile. x265's default did give open GOPs here (5 of 6 keyframes). `-g N -x265-params open-gop=0` gave 6 IDR frames of 6; `keyint` need not be said again.
- **V4, `cfr`:** agreed, with `-r` set to the source's rate. Without `-r`, a phone-like clip of about 30 fps came out as 864/29. For a source with a constant rate, `cfr` changes nothing: every such clip kept its frame count.
- **V4 and V7 cannot both hold for every source.** A clip with five frames missing has 100 frames; `cfr` fills the gap and gives 105. `passthrough` keeps 100, but then frame *N* is not at *N*/fps. We think the time should win: the sound stays in step, and MagPlay finds the right picture. V7 would say "the source's frame count, for a source with a constant rate and no gaps". Magvault would log a WARN with both counts when they differ. **The owner decided so** (24 December 2026): it keeps picture and sound in step after a dropout.
- **T1, timecode:** agreed. It was carried across from a MOV and an MXF (drop-frame `;` kept) without being asked for, but we will say it, from ffprobe's tag.
- **C1 to C3, V1, V5, V8, A2 to A4, T2:** as Magvault does them today, or as D54 plans.
- **Every proxy is 8-bit 4:2:0** (`yuv420p`), HQ too, and H.264. The owner locked both on 29 December 2026 (PLAN D80, D82): Main 10 and then all of H.265, which the sheet allowed for HQ, are out. A player has one kind to decode: H.264 in Constrained Baseline, Main or High. The HQ profile is `default-hq` now (`libx264`, 40M). A file for people, such as ProRes for an edit, may be of any format; it is never in `proxies/` and never offered to MagPlay.

**Decided by the owner, 24 December 2026** (PLAN D58):
1. **`cfr`, with a frame repeated where the source has a gap.**
2. **`proxy-check.py` goes into Magvault's tests.** A copy in `tests/`, run on a proxy of each CPU profile, and by hand on the GPU's in the hardware test. Our copy adds the shape check of correction 1; please take it over into yours. serve does not run it after each encode.
3. **A keyframe every second in HQ too.** One rule for every profile, and HQ frames are the slowest to decode, so a short run matters most there.
4. **Built now,** ahead of the rest of Phase 8: every mag encoded before the change must be encoded again (D53).

**Built the same day** (`5e172ef`, `src/encoder/args.rs`). Checked with FFmpeg 6.1.1 and 9.0.2 on the CPU; the GPU's lines are tested on the test server next (`docs/tests/plans/proxies-serval-20261224.md`). Until that has passed, do not count on them. **24 December, after that test:** the GPU's lines pass the checker on every clip, full-range colour too. One rule failed: for a source with B-frames, `-fps_mode cfr` fills a gap of 5 frames with 10 and drops 3 others, and the picture ends 80 ms late. The gap is now filled by the `fps` filter (`fps=<rate>` before the scale, with `-fps_mode cfr` kept behind it); your sheet's line has the same fault. **25 December: that has passed too** (`d90502e`): 5 missing frames give 5 repeated, none left out, 0 ms late at the end. Every proxy that the test server's card made in the two tests passes the checker, so you can count on them. More that MagPlay may want to know:
- `tests/proxy-check.py` here has `--source FILE`: rules S1 (the displayed shape), S2 (the number of channels) and S3 (the timecode).
- For a phone's uneven rate the proxy gets the usual rate nearest its average (29.97 for one of about 30).
- A picture that is shown turned (a phone held upright) is turned in the proxy: 180x320.
- Chapters are left out (`-map_chapters -1`): in an MP4 they become a text stream, which C3 does not allow.
- An old proxy stays in place until its new one is whole, so MagPlay meets both kinds while an archive is encoded again.

*Blocks on MagPlay's side:* the seek target on real proxies (its M3.8); on ours, every 320p proxy's re-encode (D53).
