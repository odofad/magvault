# Answers to MagPlay's questions

From the Magvault side, 18 December 2026, to MagPlay's `docs/magvault-questions.md` (branch `docs-house-rules`, Q1–Q19). The facts are Magvault's code at `32200ac`. **Owner** marks an answer that is a proposal until Wium decides it.

## A. The proxies

**Q1. What is in a proxy.** As `src/encoder/ffmpeg.rs` encodes them today:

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
| Pre-alpha (now) | serval (resettable) | the VM `magvault-client` on dora |
| Alpha | elever, persistent: no more wiping | real footage from a real ThinkPad client, remotely over a long WAN link |
| Beta | serilla | a dedicated logging station: an HP EliteDesk 705 G4 (AMD, integrated Radeon graphics, so Vulkan through Mesa's RADV) |

GPU tests (the owner, 18 December 2026): on **dora itself**, with its real GPU, not in the VM. The VM stays the Magvault client for the runner's tests. The LLM runner may not run commands on dora's host (only its VM control wrapper), so MagPlay's GPU tests there are run by MagPlay's agent or a person.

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

**Q18. Real proxies.** elever has a few mags with real footage and their 320p proxies (the owner, 18 December 2026). Two or three can be copied to dora by Wium; elever is outside the runner's allowed hosts, so the runner agent cannot fetch them. Serval's test mags (FX6, FS5, A7S III test cards) have 320p proxies too. Neither server has an HQ proxy yet: one has to be queued first (`magvault encoder new <mag> --profile <hq profile>`).

## F. Magvault's docs

**Q19. Magvault's plan.** Mostly done after `d0af7dc`:
- D35 now says the Logging player is MagPlay, and the old "Media playback" section points to it;
- D39 to D42 describe Logging with MagPlay, the client's proxy cache and the keys.

The Logging mockup (`docs/mockups/logging.md`) still shows mpv and 5-second arrow seeks. It is redrawn with the new fields before Phase 8, and that settles the key map. Phase 8 comes after Phase 7 and Phase 8a, so it needs MagPlay's M1–M4, with headless mode, when it starts. There is no date yet.
