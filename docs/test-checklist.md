# Magvault test checklist

Hardware:
- Server: elever, Dell R710 (ZFS pools wildraid and the zmags, GPU encoder/decoder). The
  first tests ran on courage, an HP DL385 G8, now retired.
- Client: rafiki (Gen8 Intel i5)

## Both machines

- [ ] Ubuntu 26.04
- [ ] Packages: `build-essential pkg-config libssl-dev libsqlite3-dev sqlite3 ffmpeg rsync zfsutils-linux smartmontools openssh-server git curl`
- [ ] Rust via rustup
- [ ] Users created:
  - Server: `magvault`, with a password: the Zmag manager's root actions need it for sudo
    (a locked account, `passwd -S` showing `L`, is refused)
  - Client: `magvaultclient` (disabled password; it logs in by SSH key only)

## Server

### ZFS datasets
- [ ] `tank/mags` → `/magvault/mags`
- [ ] `tank/proxies` → `/magvault/proxies`
- [ ] `tank/bins` → `/magvault/bins`
- [ ] `tank/db` → `/magvault/db`
- [ ] `tank/logs` → `/magvault/logs`
- [ ] `tank/cameras` → `/magvault/cameras`
- [ ] `tank/encoders` → `/magvault/encoders`
- [ ] `tank/custom_encode` → `/magvault/custom_encode`
- [ ] `tank/staging` → `/magvault/staging`
- [ ] Ownership: `magvault:magvault` on `/magvault`

### Config
- [ ] Config directory (e.g. `/home/magvault/config/` or `/etc/magvault/`)
- [ ] `path.conf` with all roots above plus:
  - `telemetry_live=/dev/shm/magvault-telemetry.json`
  - `telemetry_disk=/magvault/logs/telemetry-latest.json`

### SSH
- [ ] sshd running
- [ ] `magvaultclient` user exists (for later client tests)

### GPU (later)
- [ ] ffmpeg sees the encoder (nvenc / VAAPI / AMF)

## Client

- [ ] `/home/magvaultclient/staging`
- [ ] `/home/magvaultclient/client-proxies`
- [ ] Client `path.conf` with local paths only
- [ ] Can SSH to server as `magvaultclient` (temporary key or password until Key module exists)
- [ ] At least one USB drive available for later Prepare tests

## Phase 0 test (server, as magvault)

- [ ] Config loads and paths are correct
- [ ] SQLite schema is created
- [ ] Ingest a test folder:
  - [ ] Mag folder created as `<YYYYMMDD>_<full-uuid>`
  - [ ] SHA-256 hashes present in magcard and database
  - [ ] ASC MHL contains C4 hashes only: ASC MHL (specification 1.0; files declare hashlist version 2.0, `urn:ASC:MHL:v2.0`); C4 only.
  - [ ] Database has mag and clip rows
  - [ ] 320p job record exists
- [ ] Conflict test: change metadata, confirm old magcard is backed up to `.magvault/` and new card matches database
- [ ] Re-verify a copied file against the stored hash

## Key module hardware check (server, admin)

Do not change `sshd_config` or `~magvaultclient/.ssh/authorized_keys` for this check.

- [ ] `which ssh-keygen` prints a path (real OpenSSH)
- [ ] `CFG=$(sudo -u magvault cat ~magvault/.config/magvault/config-dir 2>/dev/null || cat /etc/magvault/config-dir)`
      (the magvault account's pointer first, as Magvault reads it); back up `$CFG/client-keys.txt` if it exists
- [ ] USB stick mounted for the magvault user with owner-only modes:
      `sudo mkdir -p /mnt/keystick && sudo mount -o uid=magvault,gid=magvault,fmask=0177,dmask=0077 /dev/sdX1 /mnt/keystick`
- [ ] `sudo -iu magvault tmux new -s keys "magvault --config $CFG ui"`, `k` opens the Key module
- [ ] `g`, label `hwtest-usb`, Enter: fingerprint, the private key with every line whole
      (70 characters; the list shrinks to a strip), then `✓ public key added to client-keys.txt`
- [ ] `u`, the stick listed, Enter: `Private key written`; with `fmask=0177` no FAT note, the
      file `-rw-------` (without it: the FAT note and a WARN `keys` line)
- [ ] `ssh-keygen -y -f /mnt/keystick/magvault-client.key` matches the `hwtest-usb` line in
      `$CFG/client-keys.txt`; `ssh-keygen -lf` on it shows the screen's fingerprint
- [ ] nothing left in `/dev/shm` or `/tmp` named `magvault-key-*`; no `PRIVATE` in `client-keys.txt`
- [ ] `sudo -u magvault magvault --config $CFG authorized-keys magvaultclient` prints the
      `restrict,command="… gate … --client hwtest-usb"` line; for `root` it prints nothing
- [ ] `g`, label `hwtest-esc`, wait for the add, Esc: gone from the list, the file and `authorized-keys`
- [ ] clean up: `x` on `hwtest-usb`; delete the key file from the stick; unmount; `sudo rmdir /mnt/keystick`

## Zmag manager hardware check (server, admin)

Needs `zfsutils-linux` and `smartmontools`, the helper installed as root
(`/usr/lib/magvault/magvault-helper`, root:root 0755) and the sudoers line
`magvault ALL=(root) /usr/lib/magvault/magvault-helper` with `Defaults:magvault timestamp_timeout=0`
(add only the `Defaults` line when `sudo -l -U magvault` already lists the helper).
`sudo passwd -S magvault` must show `P`: a locked account (`L`) cannot sudo; set a password with `sudo passwd magvault`.
Two to twelve spare drives (D33: a mirror of 2; four for the raidz1 steps below), or on a test machine
loop devices with `/etc/magvault/allow-loop-devices`; everything on them is erased. Passed on
16 December 2026 with a 2-drive mirror on serval (`docs/tests/serval-closeout-9b5eca9-20261216.md`).

- [ ] restart serve (`magvault --config $CFG serve`); with no zmag it logs nothing new for zmags
- [ ] `sudo -iu magvault tmux new -s zmag "magvault --config $CFG ui"`, `z` opens the Zmag manager:
      the online mags, `No zmag here yet.`, the operations strip
- [ ] `n`: only the spare drives listed; other pools listed as "not a zmag, ignored"; mark them
      (the confirm pane shows the layouts the count allows, `l` chooses), `←→` role primary, Enter, the password: `zmag-01 created and mounted`; it shows as a tab
      within a few seconds; `zpool get all zmag-01` has the fixed properties and `magvault:role=primary`;
      `/mnt/zmags/zmag-01` and `mags/` belong to magvault; `magvault-zmag.txt` there;
      `zpool status -P zmag-01` shows `/dev/disk/by-id/wwn-…` (or `ata-…`) paths, not `/dev/sdX`;
      the contents and health panes show about the size the create pane promised (`zfs list zmag-01`
      used + avail), not the raw `zpool list` size
- [ ] `c` on a small mag: the copy shows in 3 Operations with progress, then the mag's dot is `●`
      and its copies count 1; `ls /mnt/zmags/zmag-01/mags/<folder>` is the whole mag; the manifest
      lists the mag; the log has `copy of … started` and `… copied to zmag-01 and verified (copy 1)`
- [ ] `c` again on that mag: refused "already on zmag-01"
- [ ] `c` on a mag of several GB: the bar and its bytes move while rsync runs (the screen reads every 2 s)
- [ ] `a`: auto-backup ON; the other online mags are queued to zmag-01 and copied one by one; `a` again: off
- [ ] `s`: `sudo zfs snapshot zmag-01@hwtest` in another terminal, `r`: listed; `h` + password: hold
      `yes`; `d`: refused (held); `h` again: released; `d`, `y`, password: gone
- [ ] `p`: zmag-01 ONLINE, raidz1, four drives; Tab to the drives, `m` + password: the SMART panel;
      `t` + password: self-test started; `b` + password: the scrub line shows it running
- [ ] a wrong password: "sudo did not accept the password; nothing was run", nothing runs
- [ ] the log has an INFO `zmag` line per action with `by magvault`, and no password
- [ ] `x` + password: the zmag is exported (`zpool list` no longer shows it; the tab says not plugged in);
      `i` + password: it is imported again on by-id paths and its contents and copies are back
- [ ] with copies on two zmags, `e` on a mag: it leaves the mag list, the contents pane says `hot & cold`,
      `b` lists it; `u` puts it back online; `e` again, then `b`, `d`, `yes`, password: its folder is gone
      from mags/ (no `.clearing-` folder left), including a mag uploaded by a client
- [ ] `x` on a zmag not plugged in, its name typed: the tab says forgotten; mags whose only other copy
      was there show one copy fewer, and `e` refuses them
- [ ] an export in the Library that includes that cleared mag: the request shows `dock_needed` naming a zmag;
      import that zmag: the mag is copied back, checked, online; the request complete; its magcard rewritten;
      its folders are `2770` and files `0660`, group as the client spool's (`magvault-spool`), so `magvaultclient` can read them
- [ ] Library: leave it with an export open, come back, `a`: the name popup lists the project's exports;
      typing one's name adds the clip to it (one request, no refusal); another project's export name is
      refused in the popup; a hot & cold mag shows `hot & cold`
- [ ] multipath drive (if one is fitted): listed once as `dm-N` with "multipath (sdX sdY)"; `zpool status -P`
      shows `/dev/disk/by-id/dm-uuid-mpath-…`; pool health shows the paths beside `dm-N`; `m` reads its SMART
      (through the first path)
- [ ] a path of that drive offline (`echo offline` to its `device/state`, then `running`): pool health shows
      "multipath (sdX offline, sdY) · 1 of 2 paths up" in amber and a `[!]` line; the log has a WARN
      "… lost a path" within 5 s and an INFO "… all 2 paths up again" after; copies and scrub keep going
- [ ] `n` and `r` show each drive's serial; `r` with two or more drives preselects nothing (Enter says to
      choose first); a drive SMART calls failing is refused by the helper, naming its serial; a disk with an
      empty partition table is named under the lists ("not listed: … has a partition table")
- [ ] `r` replace: the new drive resilvers, a scrub is clean, the mags on the zmag still verify
- [ ] a quick burst of `c` on several mags: each is kept while serve answers and all are queued
- [ ] clean up: `sudo zpool destroy zmag-01` by hand (eject and destroy are not in this pass); `sudo wipefs -a`
      each drive's by-id `-part1`, `-part9` and whole-disk path; a multipath drive has no partitions (ZFS labels
      the map itself), so wipe its `dm-uuid-mpath-…` path, never its sdX paths; restart serve; a zmag
      destroyed by hand still counts its copies until it is forgotten (`x` on its tab, its name typed)

## Later phases (not required for Phase 0)

- [x] Prepare formats a USB as ext4 (Phase 1, closed)
- [ ] Client can pull 320p proxies (built, not yet on hardware)
- [x] Zmag create / copy / auto-backup (`docs/tests/zmag-retest-29634aa-20261210.md`)
- [x] Zmag eject / import, evict and recycle bin, cold pull (`docs/tests/zmag-phase4-893e89c-20261211.md`;
      group access after a pull and the Library reopen: `docs/tests/zmag-group-6ce2292-20261211.md`)
- [x] Zmag drive replace and multipath failover (`docs/tests/zmag-replace-failover-6ce2292-20261211.md`;
      the path state in pool health and the safer drive lists are retested on the next build)
- [x] Logging writes back to magcard (short check at `c65eaad`)
- [ ] Export card and cold-pull request (built, not yet on hardware)
- [x] Key module generate + USB export (Key module hardware check above)
