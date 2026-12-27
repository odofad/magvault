# Magvault — Phase 4 (Zmag manager) security review

Date: 2026-12-12. Reviewed: `main` at `28bc888`. Scope: the root helper's zmag verbs
(`src/bin/magvault-helper/zmag.rs`, the shared parts of `main.rs`, `src/shared/zmag_rules.rs`),
serve's zmag worker and requests (`src/zmag/*`, `src/projects/{request,checks,apply}.rs`),
the gate verb `library-exports`, and the TUI's helper calls (`src/zmag/helper.rs`,
`src/fieldset/helper_call.rs`, `src/tui/server/zmag/mod.rs`). Measured against PLAN.md
"Threat model", "User model", "Sudo helper" and "Zmag manager".

Written by a separate review agent that had not seen the code being written; every finding
was then checked against the code before this file was committed (section "Verification").
Status: **fixed** at `cf65100` except S9 (deferred) and S12 (accepted); see "Status after fixes". The hardware recheck on the alpha server is still to run.

No repository file was changed by the review. `cargo test --offline --bin magvault-helper` passes (31 tests).
Nothing was run against disks or pools; ZFS behaviour cited below is upstream OpenZFS
behaviour, not something tested here.

## 1. Verdict

**Fail: two high findings need fixing before the phase gate closes.** The helper's own
argument checks are good: names, disks and snapshots are validated strictly, tools run
without a shell and with a fixed environment, `zmag-create` cannot reach the OS disk,
wildraid or another pool's drives, and `zmag-clear` cannot be made to follow a symlink.
The weak points are elsewhere:

- **S1.** `zmag-import` mounts whatever an untrusted pool asks for, wherever it asks, with
  setuid binaries and device nodes honoured. A hostile zmag gets root as soon as the admin
  presses `i`.
- **S2.** serve decides "admin" from the owner of a request file, in a spool where the
  producer can rename and rewrite files the admin created. The producer can therefore
  send every admin-only request, every zmag action included.

Three medium findings concern a hostile zmag writing through symlinks (S3, S4) and a chown
race in `zmag-create` (S5). The rest are low or notes.

## 2. Findings

| Id | Severity | Where | Finding | Attacker | Confidence |
|---|---|---|---|---|---|
| S1 | high | `bin/magvault-helper/zmag.rs:361–393` | `zmag-import` mounts every dataset of an untrusted pool at its own mountpoint, with setuid, devices, exec and sharenfs as the pool says | hostile zmag (plus the admin pressing `i`) | confirmed (code); ZFS import behaviour well known |
| S2 | high | `projects/request.rs:413–433, 464–483`; `projects/apply.rs:34–45`; `serve.rs:199` | Admin-only requests are accepted on file owner alone, in a group-writable spool where admin-owned 0660 files can be renamed or rewritten by the producer | producer account | confirmed |
| S3 | medium | `zmag/copy.rs:136–161`; `textfile.rs:86–100` | The manifest's temp file on the zmag is opened following symlinks, so serve overwrites any file it can write (the database, `client-keys.txt`, `path.conf`) | hostile zmag | confirmed |
| S4 | medium | `zmag/copy.rs:144–153, 240–258`; `zmag/pull.rs:173–178` | Copies to and from a zmag follow a symlinked `mags/` or `mags/<folder>/`, so a "verified" copy can be the server's own folder and the two-copy rule before clearing is defeated | hostile zmag | confirmed (top levels); deeper levels plausible |
| S5 | medium | `bin/magvault-helper/zmag.rs:214–221` | `zmag-create` chowns the mount point first, then `mags/`, following symlinks. The caller can swap `mags` for a symlink in between and take ownership of any file. | magvault account with the sudo password | confirmed order; exploit is a race |
| S6 | low | `bin/magvault-helper/zmag.rs:37–42, 376–385` | `zpool import` has a 30 s kill timeout, and a failed re-export aborts the helper; either can leave a non-zmag pool imported | hostile or foreign pool | plausible |
| S7 | low | `bin/magvault-helper/zmag.rs:401–428` | `zmag-clear` takes any absolute directory, not the mags folder | magvault account with the sudo password | confirmed |
| S8 | low | `ingest/verify.rs:53–58, 83`; `zmag/pull.rs:183–206`; `reconcile.rs:252–260` | A cold pull takes unverified `magcard.txt`, `ascmhl/` and `.magvault/` files from the zmag, of any size, and keeps unknown magcard keys | tampered genuine zmag | confirmed |
| S9 | low | `zmag/store.rs:107–119`; `zmag/copy.rs:120–132` | Any pool named like a known zmag takes over its record and marks the genuine zmag's copies suspect for good | foreign or hostile pool | confirmed |
| S10 | low | `zmag/pull.rs:225–245` | `share_with_group` checks each path and then chowns and chmods it by path, following symlinks (a race) | local member of the spool group | speculative |
| S11 | note | `tui/server/zmag/mod.rs:60–70, 233–246`; `fieldset/helper_call.rs:53–58` | Password hygiene: `Ask::Password` prints the password in Debug, copies are not wiped, `sudo` is found through PATH, and the password reaches the helper's stdin when sudo does not ask | — | confirmed |
| S12 | note (decision) | `library/gate.rs:76, 239–246` | `library-exports` gives every client key every export's id, name and project. Exports have no owner, so any key can then add to or start any export. | client key | confirmed |
| S13 | note | `bin/magvault-helper/main.rs:54, 196`; `zmag.rs:60` | The loop-device switch checks only that the file exists, not who owns it | — | confirmed |

## 3. Details

### S1 (high). `zmag-import` mounts an untrusted pool as root, wherever the pool says

**Where.** `src/bin/magvault-helper/zmag.rs:376`:
`capture("zpool", &["import", "-d", "/dev/disk/by-id", &id])`. The type check
(`zfs get magvault:type`) comes only after the import.

**What is wrong.** `zpool import` without `-N` mounts every dataset with `canmount=on`, as
the pool's own properties say:

- at the dataset's `mountpoint`, any absolute path;
- with `overlay` letting it mount over a directory that is not empty (the pool can set
  this itself);
- with `setuid`, `devices` and `exec` as the pool says;
- shared over NFS or SMB if `sharenfs` or `sharesmb` is set and the server runs those
  services.

The pool's content is entirely the attacker's, including root-owned setuid files.

Exporting a pool without `magvault:type=zmag` does not help. A hostile pool simply sets
that property. The pool also goes into `/etc/zfs/zpool.cache`, so it is imported and
mounted again at every boot.

**Scenario.** Someone prepares four drives with a pool named `zmag-07`. It has:

- `magvault:type=zmag` and `magvault:role=backup`;
- a child dataset with `mountpoint=/etc/cron.d` and `overlay=on`, holding a root-owned
  0644 cron file.

Other dataset choices work just as well: `/usr/lib/magvault` (replaces the helper sudo
runs), `/etc/sudoers.d`, `/home/magvault/.ssh`, or the server's own mags or db folder.

The drives come back as "an offsite zmag" (PLAN.md expects zmags to travel: "one may be
offsite"; remote stations are planned). The admin docks them, presses `i` and types the
sudo password. The helper imports and mounts the pool; the type check passes. Within a
minute cron runs the attacker's command as root. A setuid-root shell on a dataset under
`/mnt/zmags/zmag-07` also gives root to any local account: producer, magvault, or a
client if it ever had a shell.

**Threat model note.** PLAN.md puts "physical access to drives" out of scope for v1. I
read that as theft or reading of drives, not as a drive that executes code as root on the
server once it is plugged in. The brief names a hostile zmag as a realistic attacker. The
owner should confirm which reading holds. Under either reading the helper here does more
than PLAN.md says ("imports and mounts only recognised zmags").

**Fix.**

1. Import with `zpool import -N -o cachefile=none -d /dev/disk/by-id <id>`. Add
   `-o readonly=on` for a first look if wanted.
2. Check `magvault:type=zmag` on the unmounted pool.
3. List every dataset (`zfs list -H -o name,mountpoint,canmount -r`). Refuse (export
   again) any dataset whose mountpoint is not `/mnt/zmags/<name>` or below it, and any
   zvol.
4. Force safe options and mount each dataset explicitly:
   `zfs mount -o nosuid,nodev,noexec <ds>`, or set `setuid=off devices=off exec=off
   sharenfs=off sharesmb=off` before mounting. Add `setuid=off`, `devices=off` and
   `exec=off` to `FIXED_PROPS` for new zmags too.
5. Only then set the cachefile, if persistence across reboots is wanted.

Importing a hostile pool at all is still kernel attack surface (on-disk structures parsed
by the ZFS module). Accept that in the threat model, or use `readonly=on` until the pool
checks out.

### S2 (high). The producer can send every admin-only request, the zmag actions included

**Where.**
- `src/serve.rs:199` creates `.incoming/.producer` as 2770. Per `docs/phase2.md` its
  group is `magvault-producer`.
- `projects::submit` (`request.rs:464–483`) writes `<id>.tmp`, sets 0660 and renames it to
  `<id>.req`.
- `next_seq` (`request.rs:413–433`) creates `seq` and sets it to 0660.
- `apply_spool` (`apply.rs:34–45`) uses `std::fs::metadata(path).uid()` as the requester.
  It treats the request as admin when that uid is serve's.

**What is wrong.** Every file the admin's TUI creates in the producer spool is owned by
`magvault` and readable and writable by group `magvault-producer`. The directory is
group-writable and has no sticky bit, so the producer can rename any of those files and
rewrite their content. A file keeps its owner across a rename and a rewrite. serve sees
owner `magvault` and applies the request as the admin's. Two more weaknesses:

- `metadata` follows symlinks, so a `<uuid>.req` symlink to any magvault-owned file with
  suitable content also counts as admin.
- Nothing checks the link count, so a hard link counts too. `protected_hardlinks` allows
  one, because the producer can read and write the file.

**Scenario** (deterministic, no race needed):

1. As `magvault-producer`, `rm .producer/seq`.
2. Wait for the admin's next action of any kind in the server TUI (a zmag copy, an
   encoder change, approving a project). `next_seq` recreates `seq`, owned by magvault,
   mode 0660.
3. Write a full request into `seq`. For example:
   ```
   format: magvault-request/1
   request_id: <new uuid>
   action: key-add
   …
   ```
   with the producer's own public key. Or `settings-save` with new roots,
   `zmag-forget zmag-01`, `zmag-auto off`, or `mag-purge <mag>`. `mag-purge` renames a
   hot & cold mag to `.clearing-`; the admin's TUI then asks for the password to delete
   it at the next refresh (`ask_to_delete`).
4. `mv seq <new uuid>.req`.

serve logs it as "… by magvault" and applies it. Racing the `<id>.tmp`/`<id>.req` of a
real admin request works too: rewrite it in place, or hard-link it aside for later use.

The mechanism dates from Phase 2. It is in scope because it is the only thing that keeps
the Phase 4 actions admin-only, and some of them are destructive (`mag-purge`,
`zmag-forget`). PLAN.md "User model" says the producer "does not grant ZFS … rights".

**Fix.** Give admin requests their own spool, writable only by serve's account (0700). Or
at least:

- write admin requests 0640;
- in serve, open the request with `O_NOFOLLOW` and `fstat` the open file;
- for admin-only actions, require that file to be a regular file with `st_nlink == 1`,
  owner serve's uid, and no group or other write bit.

### S3 (medium). Writing the zmag manifest follows a symlink planted on the zmag

**Where.** `record` (`zmag/copy.rs:136–140`) calls `write_manifest` (`:157–162`) for every
newly seen zmag that has no `magvault-zmag.txt`, and again after every copy. That calls
`textfile::atomic_write` (`textfile.rs:86–100`), which opens `<mount>/.magvault-zmag.txt.tmp`
with `create(true).truncate(true)`: no `O_NOFOLLOW`, no `O_EXCL`.

**Scenario.** A hostile zmag (type and role set, nothing else needed) holds
`.magvault-zmag.txt.tmp` as a symlink to `/srv/magvault/db/magvault.sqlite`; the path is
the documented default and easy to guess. The admin imports it. Within five seconds
serve's zmag worker:

1. truncates the database and writes the manifest text into it;
2. renames the symlink to `magvault-zmag.txt`.

The database, the index authority, is destroyed. Other targets work the same way:
`<config>/client-keys.txt` (every client locked out), `path.conf`, `magvault.conf`. The
content written is not the attacker's, so this is destruction, not injection. It does not
depend on S1: it still works after S1 is fixed and the pool is mounted safely.

**Fix.** On any file system that is not the server's own, create temp files with
`create_new(true)` plus `O_NOFOLLOW` (`custom_flags(libc::O_NOFOLLOW)`). Remove a stale
temp file with `remove_file` first; that unlinks a symlink without following it. Better:
give `atomic_write` this behaviour everywhere.

### S4 (medium). A zmag's copy can be a symlink back to the server

**Where.**
- `copy_and_check` (`copy.rs:240–258`): `dest = <mount>/mags/<folder>`, then
  `create_dir_all`, `rsync … dest/`, and `verify_tree(&dest, …)`.
- `check_folders` (`:144–153`) uses `is_dir()`.
- `copy_back` (`pull.rs:173–178`) uses `src.is_dir()`, then `probe::walk(&src)`.

All of these follow a symlink at `<mount>/mags` or `<mount>/mags/<folder>`. `probe::walk`
refuses symlinks inside the tree, not at its root.

**Scenario.** A hostile zmag holds `mags -> /srv/magvault/mags`, the server's own mags
folder. With auto-backup on (or after `c`), each copy rsyncs the mag folder onto itself.
rsync skips the files (same size and mtime) and the hash check passes. Each placement is
recorded `complete` without a byte reaching the zmag.

Two such zmags, or one plus a genuine one, satisfy "copies on two different zmags". The
admin evicts and clears, and the originals now exist on one zmag or none. Nothing is
noticed until the hostile zmag is mounted again and `check_folders` finds the folder
missing. A symlink to tmpfs (`/dev/shm`) gives the same result through reboot instead of
clearing.

**Fix.** Before copying, pulling or counting a copy:

- `symlink_metadata` each of `<mount>`, `<mount>/mags` and `<mount>/mags/<folder>`, and
  refuse anything that is not a real directory;
- check that `st_dev` of `dest` equals `st_dev` of the pool's mountpoint, which should
  itself be `/mnt/zmags/<name>` (see S1);
- run `verify_tree` on the zmag through a path whose components were checked this way.
  Better still, walk with `openat` and `O_NOFOLLOW`.

### S5 (medium). `zmag-create` hands the caller ownership of any file (race)

**Where.** `zmag.rs:216–221`:

```rust
let mags = mp.join("mags");
std::fs::create_dir_all(&mags)…;
for p in [&mp, &mags] {
    std::os::unix::fs::chown(p, Some(uid), Some(gid))…;
}
```

`std::os::unix::fs::chown` follows symlinks. After the first `chown`, the caller (the
magvault account) owns `/mnt/zmags/<name>`, so it can rename `mags` away and put a symlink
in its place before the second `chown`.

**Scenario.** The magvault account, with the sudo password, polls `/mnt/zmags/zmag-NN` and
races the helper. When the owner changes it runs `mv mags x && ln -s /usr/lib/magvault/magvault-helper mags`.
If it wins, the helper chowns the helper binary to magvault. The account rewrites it and
runs it through sudo with the same password: full root. Other targets are `/etc/shadow`
or `/etc/sudoers.d/magvault-helper`.

The window is a few syscalls long. Each attempt needs four raw drives (loop devices on a
test machine). Even so, the helper does more than its verb says, which is in scope.

**Fix.**

- chown `mags` before the mount point;
- use `std::os::unix::fs::lchown`, or `fchown` on directories opened with `O_NOFOLLOW`;
- check afterwards with `symlink_metadata` that `mags` is the directory the helper
  created (same inode).

### S6 (low). `zmag-import` can leave a non-zmag pool imported

**Where.**
- `capture` (`zmag.rs:37–42`) runs every tool with `timeout(cmd::QUICK)` (30 s), which
  kills the tool's process group.
- `import` treats a killed `zpool import` as "not imported" (`:376–380`) and never checks
  the pool's type.
- A failing `zpool export` of a non-zmag goes through `run`, which calls `die` (`:383`):
  the pool stays imported, and the remaining candidates are left unprocessed.

**Scenario.** The pool is named `zmag-NN` but is not a zmag. Its import takes longer than
30 s: ZIL replay after an unclean export, slow or degraded drives, many datasets. Or its
export fails as busy. The pool stays imported and mounted (see S1), and in
`zpool.cache`. The helper reports "not imported".

**Fix.**

- no timeout, or a long one, for `zpool import`;
- after the loop, read `zpool list` again and export every pool imported in this run that
  is not a verified zmag;
- report an export failure for one pool without aborting the others;
- import with `-N -o cachefile=none` (S1), so nothing is mounted or persisted before the
  checks.

### S7 (low). `zmag-clear` acts on any directory the caller names

**Where.** `zmag.rs:401–428`. `dir` only has to be absolute, contain no `..`, and be a
directory; a symlinked path is accepted.

**What is wrong.** The verb is described as "delete the cleared mags waiting *in the mags
folder*", but the helper does not know or check the mags folder. It deletes, as root, any
directory named `.clearing-YYYYMMDD_<uuid>` in any directory the caller names. That
includes directories of other users (e.g. `/tmp`, `/home/<other>`, client spools) and
files inside them that the caller could not delete itself. `remove_dir_all` also
descends into any file system mounted below such a directory.

**What is fine.** The checks hold up:

- the name filter is strict;
- a `.clearing-` entry that is a symlink is left alone;
- Rust 1.97's `remove_dir_all` uses `openat`/`O_NOFOLLOW` (the CVE-2022-21658 fix), so
  swapping the directory for a symlink after the check does not redirect it;
- hard links only lose a link;
- unprivileged users cannot make bind mounts;
- a FUSE mount without `allow_other` refuses root, and the helper then stops.

Within the real mags folder, the magvault account (with the password) can rename any
online mag to `.clearing-…` and have root delete the client-owned camera folders. The
"cold, two copies" rule lives only in serve. That is the design (the admin is trusted),
but it should be written down.

**Fix.** Read the mags root from root-owned configuration (PLAN.md D21: "The root helper
only ever reads its settings from `/etc/magvault`") and accept only that path, compared
after `canonicalize`. Then open it with `O_NOFOLLOW|O_DIRECTORY` and use `unlinkat` on the
fd. Optionally refuse to cross `st_dev` while deleting.

### S8 (low). A cold pull trusts the zmag's own Magvault files

**Where.**
- `verify_tree` drops `internal()` paths (`magcard.txt`, `ascmhl/…`, `.magvault/…`)
  before it checks anything (`verify.rs:53–58, 83`).
- `copy_back` rsyncs everything `probe::walk` lists (`pull.rs:192–198`) after a
  free-space check that counts only the database's `m.size` (`:183–187`).
- `rewrite_from_db` (`reconcile.rs:252–260`) keeps the old card's `camera_model` and every
  header key it does not know, and keeps the zmag's card as the `.backup`.

**Scenario.** A genuine zmag (same pool GUID; an impostor's copies are already suspect,
see S9) is altered while offsite. It gets a multi-TB file under
`mags/<folder>/.magvault/`, a forged `ascmhl/` history, and a `magcard.txt` with extra
header keys and a false `camera_model`. A client's export of that mag triggers the pull.
serve copies everything into `incoming`: the shared data set fills up, or the forged
chain-of-custody files and card keys land in the server's mag folder unchecked.

**Fix.**

- on a pull, copy only the files the database lists plus a regenerated card (rsync
  `--files-from` with the database's list, not the zmag's walk);
- regenerate `ascmhl/` or skip it;
- or at least cap the size of `internal()` files and count them in the free-space check;
- do not carry unknown keys or `camera_model` over from a card that came from a zmag.

### S9 (low). A pool with a known zmag name takes over that zmag's record

**Where.** `store::seen` (`store.rs:107–119`) runs for every mounted pool with
`magvault:type=zmag` and a role (`copy.rs:120–132`). It updates `pool_guid` and marks all
complete copies of that name suspect ("pool made again").

**Scenario.** This needs no malice. A second site's zmag, an old pool from a test
install, or a hostile pool named `zmag-01` is imported while the genuine `zmag-01` is
offsite. Every copy recorded on the genuine `zmag-01` becomes `suspect`. When the
genuine pool returns, its GUID differs again and the copies stay suspect. Nothing turns
them back to complete except copying again, which is impossible for a cold mag that was
cleared. Cold pulls then find "no zmag holds a copy", though the data is on the shelf.
Auto-backup also starts filling the impostor under the genuine zmag's name.

**Fix.** Do not take over a known name with an unknown GUID. Record the impostor as
"unknown pool named zmag-01 (GUID …)", copy nothing to it, and leave the genuine record
and its placements alone. Treat "pool made again" as an explicit admin action (or
`zmag-forget`), not an automatic one.

### S10 (low). `share_with_group` changes permissions by path after a check

**Where.** `pull.rs:225–245`. `symlink_metadata(path)` is followed by
`chown(path, None, gid)` and `set_permissions(path, …)`, both of which follow symlinks.
The loop goes top-down and makes each directory group-writable (2770) before visiting its
children.

**Scenario.** A local account in the spool group with a shell (on the alpha server the admin's own
login account is in `magvault-spool`; `magvaultclient` has only the forced command) swaps
a child directory for a symlink between the check and the `chown`. The symlink's target,
any magvault-owned file such as `magvault.sqlite`, `client-keys.txt` or `path.conf`, then
gets the spool group and mode 0660. The window is small and needs a shell in the group.

**Fix.** Use `fchownat`/`fchmodat` with `AT_SYMLINK_NOFOLLOW` (`std::os::unix::fs::lchown`;
for the mode, open with `O_NOFOLLOW` and `fchmod`). Or set the modes in `staging` before
the rename into `mags/`, while only serve can reach the tree.

### S11 (note). Password handling

The core is right:

- the password goes only to `sudo -k -S -p ''` on stdin, never into argv, files, logs or
  the screen (dots);
- `Pw` and `Secret` print `***` in Debug;
- the debug log records only the verb and its arguments.

Small gaps:

- **Debug shows the password.** `Ask::Password { op, text: String }`
  (`tui/server/zmag/mod.rs:68–70`) derives `Debug`, and `App`/`Zmags` derive `Debug`.
  Any `{:?}` of the app state or of `ask` (a panic message, a test, a future debug line)
  prints the password as typed. Use `Pw` for `text`.
- **Copies are not wiped.** The password exists as `text`, `Pw`, `Secret`,
  `format!("{pw}\n")`, `Cmd.stdin` and that buffer's clone in `Cmd::output`, and none of
  them is zeroed on drop. A swap file or core dump could hold it. Keep one buffer, pass
  it by reference, and overwrite it after the write to sudo's stdin.
- **sudo is found through PATH.** `Cmd::new("sudo")` (`helper_call.rs:56–58`) relies on
  the magvault user's PATH; Ubuntu's `.profile` puts `~/bin` and `~/.local/bin` first.
  Anyone who can write the magvault account's files can plant a fake `sudo` and collect
  the password. Use `/usr/bin/sudo`.
- **The password can reach the helper's stdin.** If sudo does not ask (the account has
  NOPASSWD, or a policy change), the password line stays in the pipe and becomes the
  helper's stdin, which its tools inherit (`run` uses `Stdio::inherit`). Run the helper's
  tools with stdin from `/dev/null`.

### S12 (note, owner decision). `library-exports` lists every export to every key

**Where.** `library/gate.rs:76, 239–246`. Any client key gets every export's UUID, name
and project id.

**Assessment.** `library-projects` already lists every project, so project ids are not
new. What is new is the export UUIDs. Exports have no owner: `export-add` and
`export-start` (`library/apply.rs:113–163`) only check that the export exists and the
clip's project matches. So once a key can list the UUIDs, it can add clips to and start
any other key's export. `export-start` files cold-pull requests, which:

- copy mags back from zmags (disk use; see S8);
- bring hot & cold mags back online, undoing an admin's eviction that only the admin may
  undo directly (`mag-unevict`).

The threat model says nothing about isolation between client keys ("multi-tenant isolation
… out of scope"), so this is not a defect. The owner should decide whether exports are
shared between all keys (then document it) or belong to the key that made them (then
filter `library-exports`, and check `created_by` in `add` and `start`).

### S13 (note). The loop-device switch

`ALLOW_LOOP` (`main.rs:54, 196`; `zmag.rs:60`) is trusted if `Path::exists()` says so. That
follows symlinks, and the owner and mode of the file and of `/etc/magvault` are not
checked. On the documented install `/etc/magvault` is root-owned with group read for the
producer (`docs/phase2.md` step 2), so only root can create the file: this is fine as
deployed. As defence in depth, require `/etc/magvault` and the switch to be root-owned and
not group- or other-writable (`symlink_metadata`). Users of an active local session can
create loop devices from their own files via udisks, so a forgotten switch lets the
helper build a pool on a file the user controls. Keep it off production servers, as the
test reports already do.

## 4. Checked and fine

- **Helper arguments.**
  - `valid_name` (`zmag-NN`), `valid_role`, `valid_disk_name` (no `/`, no partitions,
    `dm-N` only as a multipath map, `loopN` only with the switch) and `valid_snapshot`
    (zmag pool, plain characters, no `.`/`..`, cannot start with `-`) leave no room for
    option or path injection.
  - Tools run as argv, without a shell (`cmd.rs`), from fixed directories (`tool()`),
    with an empty environment plus a fixed `PATH` and `LC_ALL=C` where output is parsed.
  - sudo itself resets the environment.
- **`zmag-create` drive checks.** Whole disk; no partitions, holders, mounts or `blkid -p`
  signature; multipath maps only; two paths to one disk refused; SMART-failing drives
  refused; `-f` only for mixed sizes. The OS disk, wildraid members, LVM/MD/crypt devices
  and drives of other exported pools are all refused.
- **Scrub, export, replace, snapshots.**
  - `zmag-scrub` and `zmag-export` act only on pools whose root dataset has
    `magvault:type=zmag`.
  - `zmag-replace` requires the old drive to appear in the pool's status and the new one
    to be raw and healthy.
  - Hold, release and destroy act only on snapshots of zmags, with the fixed tag;
    destroy refuses a held snapshot and has no `-r`.
- **SMART verbs.** Only drives with a `zfs_member` label of a mounted zmag. A forged
  label at worst lets the caller read SMART of, or start a short self-test on, a drive
  they named: harmless.
- **`zmag-clear` against symlinks and races.** Covered under S7. Apart from the
  directory scope, it does not follow or delete anything else.
- **`zmag-import` pool choice.** Only names matching `zmag-NN`; by numeric id from the
  scan; never when a pool of that name is already imported. The caller passes no
  arguments, so it cannot steer which pool is imported. The problem is what an import
  does (S1, S6), not which pool it picks.
- **Which requests clients can send.**
  - Jobcard spools accept only `requirements`.
  - Client Library spools accept only Library actions (`library/apply.rs:48`).
  - No gate verb reaches a zmag action.
  - Zmag actions are admin-only by `is_admin_only` (but see S2 for how "admin" is
    decided).
- **`drive-failing`.** Admin-only; a serial of 1–40 safe characters and one line of at
  most 300 bytes; it only marks the serial. Safe to accept.
- **The manifest.** serve only writes `magvault-zmag.txt` and never parses it, so zmag
  content cannot reach serve through the manifest (apart from S3's write).
- **Untrusted files from a zmag.**
  - `probe::walk` refuses symlinks, devices, FIFOs, sockets, non-UTF-8 names and control
    characters inside a mag tree.
  - rsync runs with `--no-links --no-devices --no-specials`.
  - `verify_tree` refuses unexpected media files and checks every stored SHA-256, so
    media cannot be swapped or added.
  - Folder names come from the database, never from the zmag, so there is no path
    traversal from zmag names.
- **Cold pull staging.** `staging` is under `incoming/`, removed on failure (a symlinked
  staging is unlinked, not followed), and a pull never overwrites an existing mag folder.
- **The TUI with hostile text.** ratatui 0.30 (`ratatui-core` `set_stringn`) drops control
  characters, so SMART output, model strings or pool text cannot inject terminal escapes.
- **`drives.rs` and `paths.rs`.** sysfs and lsblk names are used for display, the log and
  as helper arguments, and the helper validates them all again as root.
- **The sudo set-up.** The sudoers rule has no NOPASSWD, the TUI runs `sudo -k`, and the
  TUI's refusal detection does not leak sudo's or the helper's lines with the password.

## Verification

Checked against the code at `28bc888` after the review, before committing this file:

| Id | Checked | Result |
|---|---|---|
| S1 | `zmag.rs:361–393`: `zpool import -d /dev/disk/by-id <id>` with no `-N`; the type check follows the import | confirmed |
| S2 | `apply.rs:34`: `std::fs::metadata` (follows symlinks) gives the owner; `request.rs:413–433`: `seq` is created by whoever sends first and set 0660; `submit` sets `<id>.tmp` 0660 before the rename; the spool is 2770 without the sticky bit | confirmed, including the symlink and hard-link variants |
| S3 | `copy.rs:157–161` → `textfile.rs:86–100`: `OpenOptions` `create` + `truncate` on `<mount>/.magvault-zmag.txt.tmp`, no `O_NOFOLLOW`, no `O_EXCL` | confirmed |
| S4 | `copy.rs:148, 247`, `pull.rs:177`: `is_dir()` and `create_dir_all` follow symlinks; nothing checks that `<mount>/mags` or `mags/<folder>` is a real directory on the zmag | confirmed. With two such zmags, evict and clear would delete the only copy, so this is a data-loss path, not only a wrong count |
| S5 | `zmag.rs:216–221`: the mount point is chowned to the caller before `mags/`, and `chown` follows symlinks | confirmed order; the exploit is a race |
| S6–S13 | read as the review describes | confirmed by reading; S10 stays speculative |

## Owner decisions

1. **S1 and the threat model.** PLAN.md puts "physical access to drives" out of scope. Zmags travel (offsite, remote stations), so a zmag that comes back is untrusted input, not physical access to the server. Recommended reading: a docked zmag is in scope; fix S1 regardless, because the helper does more than PLAN.md says it does ("imports and mounts only recognised zmags").
2. **S12, export visibility.** Today any client key can list every export and add to or start any export (which can trigger a cold pull and undo an eviction). Either accept that (one team, one archive) and say so in the threat model, or give exports an owner (the key that made them) and let other keys only read them.

## Fix plan

In this order, one commit each, the fast suite per commit and the full suite at the end:

1. **S2.** A separate admin spool (`.incoming/.admin`, 0700, serve's account only): the admin's TUI and CLI write there, serve treats only that spool as the admin's, and an admin-only action found in the producer spool is refused whoever owns the file. serve opens every request with `O_NOFOLLOW` and refuses anything that is not a regular file with one link. The producer spool gets the sticky bit (3770).
2. **S1 and S6.** Import with `-N -o cachefile=none`; check the type and every dataset's mountpoint (`/mnt/zmags/<name>` or below, no zvols) before mounting; mount with `setuid=off devices=off exec=off sharenfs=off sharesmb=off`, and add those to the fixed properties of new zmags; no kill timeout on import; a failed export is reported, not fatal. Then the cachefile.
3. **S3.** `atomic_write` removes a stale temp name without following it and creates the temp file with `create_new` and `O_NOFOLLOW`, everywhere.
4. **S4.** Before a copy, a pull or a folder check, `<mount>/mags` and `mags/<folder>` must be real directories (`symlink_metadata`) on the zmag's own file system (same device as the mount point); `verify_tree` refuses a tree on the server's mags device.
5. **S5.** Chown `mags/` before the mount point (the mount point stays root's until its children are done), with `lchown`.
6. **S7.** `zmag-clear` takes only a folder named `mags` whose parent holds Magvault's other roots, until D18's root-owned pointer file gives the helper the mags root itself.
7. **S8, S9, S10, S11, S13.** Size cap and copy-as-data for the side files on a pull; a recreated-pool record only after the admin confirms; `share_with_group` through file descriptors (`fchown`/`fchmod` on an `O_NOFOLLOW` open); the password's `Debug` redacted, `sudo` by absolute path, the buffer wiped after use; the loop switch must be root-owned and not group- or world-writable.

Then a short hardware recheck on the alpha server (helper changes: S1, S5, S6, S7) with the screen tour of the changed zmag screens, as `docs/testing-guidelines.md` section 10 and 11 say.

## Owner's answers (2026-12-12)

- **S1:** a docked zmag is untrusted input; fix as suggested. Done.
- **S12:** accepted for now (limited user control, one team); stricter per-key control comes in a later version. Written into PLAN.md "Threat model".

## Status after fixes

| Id | Status | Commit |
|---|---|---|
| S2 | fixed: admin-only actions only from `.incoming/.admin` (0700); a request that is a link is refused; producer spool sticky (3770) | `fafeebd` |
| S1, S6 | fixed: `zpool import -N -o cachefile=none`, type and every mount point checked, safe properties set, mounted `nosuid,nodev,noexec`, then the boot list; no import time limit; a failed export is reported, not fatal; new zmags made with the safe properties | `c400cb1` |
| S3 | fixed: `atomic_write` removes a leftover temp name without following it and creates it with `create_new` | `c186676` |
| S4 | fixed: `zmag::onzmag`: zmag folders must be real folders on the zmag's own file system; a copy target with links inside is made again | `6e8bbd9` |
| S5, S7 | fixed: `mags/` handed over before the mount point with `lchown`; `zmag-clear` only in the caller's own mags folder | `77ede58` |
| S11 | fixed: the typed password and `Cmd`'s stdin bytes are redacted in Debug and wiped when dropped; sudo by absolute path | `8e7a5c8` |
| S13 | fixed: the loop switch counts only as a root-owned file no one else can write | `5ae9add` |
| S8, S10 | fixed: a pull refuses more than 256 MiB beside the media; the group is set through the open file (`fchown`) | `cf65100` |
| S9 | deferred: a pool named like a known zmag marks that zmag's copies suspect; this is the safe direction (copies stop counting, nothing is deleted). Letting the genuine zmag's copies count again when it comes back needs the copies tied to the pool's GUID, planned with the Phase 7 schema change. | — |
| S12 | accepted (owner decision above) | — |

