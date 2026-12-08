# Wave 6 step 2 (`4b38e5c`): build, deploy and short retest, 2026-12-08

Hosts: **elever** (server) and **rafiki** (client). Window: 16:13–16:22 SAST (14:13–14:22 UTC). Log times are UTC (`Z`).
Rules kept: no code changes, no commits (this report is untracked), nothing touched of zmag, the OS disks, TESTSET1 or the A039 card. No real cards, no USB sets, no full e2e. The only card was the a7 III image (loop, read-only).

## Result

All checks PASS. No version line was missing or wrong in anything written after the install.

## 1. Build and deploy

- elever: `git pull --ff-only` took the checkout from `036686d` to `4b38e5c4ea764ee4354dfb07391b2cd041ab706c`, 10 commits (`a7b470d` … `4b38e5c`). It matches `origin/main`.
- `cargo build --release` took 27.12 s, no warnings.
- `cargo test`: exit 0, 270 + 21 + 8 + 7 + 4 + 6 + 13 = **329 passed, 0 failed**.
- `cargo fmt --check` and clippy are clean. `tests/contract/run.sh`: "contract: observable behaviour unchanged" (exit 0).

| Binary | sha256 |
|---|---|
| `magvault` | `2dbec14efe3e0aef949095fa39d67d9a7a2e7ae8c681152c3f0d7bb8cac2c523` |
| `magvault-helper` | `9c48865b00a6c514eafa416fee78c907ad55f72fe3ac093591d4e475f4d06c0c` (identical to 036686d) |

- The hashes match at elever `target/release`, `/usr/local/bin`, `/usr/lib/magvault` and the running serve process (`/proc/20180/exe`). They also match at rafiki `~/mvclient-bin` and `/usr/lib/magvault`.
- The copy to rafiki went host to host (scp as elever), with the sha256 checked on both ends. Nothing went through the box. `--version` still says `magvault 0.1.0`.
- serve restarted at 14:16:43Z (16:16 SAST): PID 20180, NRestarts=0, active. Log: `encoder: GPU · default-320p-gpu · /dev/dri/renderD128`, then `serve started (client commits)`.

**Rollback points**
- elever: `/home/magvault/backup-20261208-pre4b38e5c/` (`magvault.036686d` `276d4652…a9a676`, `magvault-helper.036686d`, `config/`, `etc-magvault/`, `encoders/`, `magvault.sqlite` with integrity ok and 33 mags).
- elever snapshot: `wildraid/magvault/db@pre-4b38e5c` (14:13Z).
- rafiki: `~/mvclient-bin/old-20261208-pre4b38e5c/` (`magvault.036686d`, `magvault-helper.036686d`, `usr-lib-magvault-helper.036686d`, `mvclient-config`).

## 2. Server output: PASS

Serve rewrote the exports at its start (14:16:43Z). First lines now:

| File (`mags/.incoming/.results/`) | First line | Before |
|---|---|---|
| `projects.txt` | `format: magvault-projects/1` | no line |
| `requirements.txt` | `format: magvault-requirements/1` | no line |
| `cameras.txt` | `format: magvault-cameras/1` | no line |
| `assignments.txt` | `format: magvault-assignments/1` | no line |
| `producers.txt` | `format: magvault-producers/1` | no line (`rafiki`) |

- The gate sends the same thing: `projects`, `cameras`, `requirements` and `assignments` all start with their line, and `role` still answers `producer`.
- **New commit results** (14:18:26Z, 14:19:16Z) start with `format: magvault-commit-result/1`, then `committed`.
- **Project manager answer** (`projects requirements W3Test --require-fps 25`, refused as already 25) and **Job card answer** (`jobcard … fps=25` through the gate, refused as already 25) both start with `format: magvault-outcome/1`, then `status: refused`.
- Older result files written before the install keep no line (29 of 33 in `rafiki/`): they are not rewritten, and the readers accept them.

## 3. Client caches: PASS

After an online run (`status`, `projects`, then an ingest and a sync) on rafiki, first lines in `~/mvclient/config/`:

| File | First line | Written |
|---|---|---|
| `projects.cache` | `format: magvault-projects/1` | 16:17:25 SAST |
| `requirements.cache` | `format: magvault-requirements/1` | 16:17:25 |
| `role.cache` | `format: magvault-role/1`, then `producer` | 16:17:24 |
| `cameras.cache` | `format: magvault-cameras/1` | 16:18:36 (written by the ingest and by sync) |
| `assignments.cache` | `format: magvault-assignments/1` | 16:18:37 (written by `sync`; `status` and `projects` do not refresh it) |
| `dumps.txt` | `format: magvault-dumps/1` | after the ingest at 16:18:26 |
| `temp-projects.txt` | `format: magvault-temp-projects/1`, then the `#` header | after the new temp project W9Temp |
| `staging/.magvault/synced` | `format: magvault-synced/1` | after the ingest |

The client shows project names from the cache (`magvault projects` lists `W3Test requires 25 fps` and `W9Temp (T)`).

## 4. Behaviour: PASS

- **Online ingest:** the a7 III image was ingested on the staging route into a new temp project W9Temp (`--require-fps 25 --force`). Mag `20261127_28a29fb6-…` was `committed on the server`.
- **Offline ingest, then sync:** mag `20261127_4abf2dfc-…` was ingested offline into W3Test, then synced after the restore (item 5). It committed, and its proxy ran on the GPU (job d22e328c, `done: 1 clip(s) on the GPU (default-320p-gpu) in 2 s`).
- **Hashes:**
  - For both mags, DB `files.sha256` over the 12 media files is identical to the source card's hash list (list hash `7f2050f950e5df07` for source and both mags).
  - The card's 12 file hashes and the image sha256 (`a1ce9156…9da`) are unchanged.
  - The `magcard.txt` of both mags starts `format: magvault-magcard/1`.
- Wording and flow match the earlier retests.

## 5. Issue queue: PASS

- **Misrouting:** rafiki's `path.conf` had `server_host` changed to `elever-offline.invalid` (client side only; serve kept running). `status` said `server offline … Could not resolve hostname`.
- **Offline ingest:** it queued 14 lines in `~/mvclient/config/issues.pending`, 4 of them WARN (the rest DEBUG).
- **The queue's first line was `format: magvault-issues/1`.** A WARN line in the queue: `WARN [2026-12-08T14:18:51Z] cannot reach the server: server gate refused ``ping``: ssh: Could not resolve hostname elever-offline.invalid: Name or service not known`.
- **Restore:** `path.conf` was restored and is `cmp`-identical to the saved copy.
- **Sync after the restore:** `1 synced, 0 failed`; `issues.pending` is gone (the queue is empty).
- **Server log:** the 4 queued WARN lines appear at 14:19:10Z as `WARN client rafiki [2026-12-08T14:18:51Z] …`. No `format:` / `magvault-issues` text is in the log: the gate got the lines only. DEBUG lines are filtered because serve's debug is off.

## 6. Profiles: PASS

- **Server:** the 13 existing `.cam` / `.enc` files in `/srv/magvault/cameras` and `/srv/magvault/encoders` are unchanged (13/13 sha256 match the pre-install list). They have no `format:` line (`hevc-hq.enc` starts `name: hevc-hq`).
- **They still load:** `cameras.txt` lists all 10 cameras, and serve started the GPU profile. A fresh job then ran on `default-320p-gpu`.
- **Client:** the 10 files in `~/mvclient/config/cameras/` are unchanged (10/10 sha256 match), and the ingest recognised the a7 III from them.
- **Shipped files in the 4b38e5c checkout:** `share/cameras/*.cam` (10) start `format: magvault-camera/1`, and `share/encoders/*.enc` (3) start `format: magvault-encoder/1`. I did not run `init` on the real installs, so these are what a new install would get.

## 7. Requests: PASS

The request files for the Project manager requirements request and the Job card request, captured while serve held them, were:
```
format: magvault-request/1
request_id: …
action: requirements
project: 65caf1d4-b3ac-45d5-b745-0ef7f18b474c
requirements: fps=25
```
There is no `seq:` line. In the source, `seq: Some` appears only in a test.

## 8. Logs: PASS

- **Server:** no format, version-line or "unreadable" text in the log since 14:16Z. The WARN lines in that window are the expected ones:
  - the fps warnings
  - the 4 client issues from the offline step
  - 4 refusals (2 Project manager, 2 Job card) of "W3Test already requires 25 fps"
  - no ERROR
- **Client:** no format or version text, and no ERROR. Only the expected WARNs: forced re-ingest, the fps warning, and "no field-set backup and the server has not confirmed" for the offline mag.

## Notes

1. `reconcile --all` exits 1 only because of the 14 known orphan folders; they were left untouched.
2. Test data left on the server, all in W3Test / W9Temp (T): mags `20261127_28a29fb6-…` (W9Temp) and `20261127_4abf2dfc-…` (W3Test).

## End state

- **elever:** serve is active (PID 20180, NRestarts=0) on the GPU. The checkout is at `4b38e5c` with no tracked changes, and this report untracked. `target/` is owned by magvault (0 files owned by anyone else). wildraid is ONLINE (37.1G used / 7.23T free); zmag is not imported. The DB has 35 mags. No temp or loop leftovers.
- **rafiki:** the image is unmounted and the loop detached (non-snap loops: 0); no test mounts. No reboot (up 20 h 34 m), no nvidia or nouveau module loaded. `~/backups/goofy-wireguard-*` untouched.
