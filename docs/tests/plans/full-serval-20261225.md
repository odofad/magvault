# Test plan: the full test on the test server, run by the bot alone

One run over all of Magvault on real hardware, without anybody at a keyboard. It wipes zmag-02
and builds zmags again from its two drives. The owner allowed that on 25 December 2026: the test server is
a test box, its zmags may be deleted, **its system drives may not be touched**.

- **Server:** The test server. **Client:** The test client. `the test server's brief` holds; where it and this plan differ, this plan wins.
- **Tester:** the Claude bot on the test client. It answers Magvault's password prompts itself (below).
- **Commit under test:** the head of `dev2` on Forgejo, with a green `tests/run.sh full` (record it).
- **Report:** `full-serval-<commit>-<YYYYMMDD>` in `odofad/test-evidence`. Each failed step becomes an issue labelled `test-failure`.
- **Rules:** `docs/testing-guidelines.md` §9–§11. No commits to `dev2` while the test is open.

## The password

`magvault`'s password on the test server is a random one, kept in one file on the test client that only the tester's account and root can read (the owner's exception to "never into a file", 25 December 2026). `load_password.sh` puts it into the tmux buffer `mvpw` of the server `pw`. From there it goes only into Magvault's popup or its hidden prompt. Never into a command line, a log, a capture or the report. The report is searched for it before it is committed.

## The drives

| Drive on the test server | WWN | Serial | In this test |
|---|---|---|---|
| Seagate 2 TB | `0x5000c500a280b904` | `ZC20L911` | zmag-02: may be erased |
| Toshiba 2 TB | `0x5000039aabb80159` | `314AKTRKFWCC` | zmag-02: may be erased |
| OCZ 56 GB SSD | `0x5e83a97bf4ecdfdf` | `OCZ-4YX542LT3VX59DF9` | **the system: never** |
| HP 2 TB | `0x5000cca224dfe3e2` | `YGJ84SWA` | **wildraid: never** |
| HP 2 TB | `0x5000cca224ec4782` | `YGK4DNBA` | **wildraid: never** |

### How a drive is proved to be a zmag's before it is erased

Only `full-serval-erase-drives.sh` erases a real drive, and Magvault itself in `zmags new`. No erasing command is typed by hand. A drive is never named by `sdX`: that can change at a boot.

**1. While the zmag is plugged in** (`--check`, changes nothing). For both drives:
- found by its WWN, and its serial is the one in the table;
- not in the table's "never" rows;
- not a drive below `/`, `/boot`, swap or LVM. The script works these out itself each time. If it finds none, it stops, because then the check is broken;
- nothing on it is mounted;
- it holds exactly what a zmag's drive holds: one ZFS partition labelled `zmag-02` and ZFS's small empty one;
- both drives carry the same pool id, no other drive carries that label, and the pool itself is marked `magvault:type=zmag`.

`magvault zmags status zmag-02` must name the same two serials. The tester compares them.

**2. Magvault ejects the zmag.**

**3. Just before erasing** (`--erase`): all of step 1 again (the mark cannot be read from an ejected pool, so the pool id must be the one of step 1), the pool is gone from the system, and the kernel gives every partition for exclusive use. It refuses that for a drive that a pool, LVM or a mount holds.

**Any doubt on either drive: nothing is erased on both, and the test stops.** The tester does not repair, and does not loosen a check.

**4. `zmags new`** gets the two names that `magvault zmags drives` lists as raw. Their serials are compared with the table just before. Magvault refuses a drive that is not raw.

The check was tried on 25 December 2026, in its reading mode: it accepts the two drives; it refuses the SSD (on the "never" list; with that list emptied, as a system drive; with that check off too, by what it holds), a wildraid drive, a WWN with another drive's serial, and one drive given twice.

## Allowed, and not

**Allowed on the test server:** Magvault's own actions; installing its two binaries; stopping and starting serve, and `kill -9` of it where a step says so; erasing zmag-02's two drives as above; zmags of loop files below `/home/magvault/full-test/` (and `/etc/magvault/allow-loop-devices` for as long as they live); test mags, projects, exports and keys, all named `P-Full…`; `debug` in `magvault.conf`.

**Not touched:** the three "never" drives; the `wildraid` pool and its datasets outside `wildraid/magvault`; `/etc/ssh`, `ssh.service`, `~magvaultclient/.ssh`; network, firewall, packages, boot files, other services and accounts; the snapshots `golden` and `before-destructive`; `/home/magvault/backup-*`; every other machine. `serval-reset` is not run. **No `zpool` command is typed**, and no `zfs` command that writes, except the database's backup snapshot of guidelines §10.

**Stop at once if** the drive check says STOP; a mag in `mags/` is lost or changed other than by the step; anything under "Not touched" changed; a login to the test server fails twice.

## Steps

### V00 Backup and start state
1. Binaries, config, `/etc/magvault`, the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`; the snapshot `db@pre-<commit>`.
2. Record: build, mags, projects, zmags, exports, encoder, snapshots, `status --check`; every file below `mags/` with size and mtime; the drive table from `lsblk` with serials.
3. **No cold mag:** every mag is `warm`, so no mag has its only copy on zmag-02. If one is not, pull it back first; if that fails, stop.
4. `sudo -l -U magvault`: only the helper, and never without the password.

### V01 Build and install
The same build on both machines, serve restarted, sha256s recorded. No new WARN or ERROR; health `ok` after two minutes. If the schema went up: the numbers of mags, clips, projects and exports are as before.

### V02 The password popup
1. One wrong password on purpose in the CLI and, 30 s later, one in the TUI: refused, nothing run, a WARN. Esc and an empty answer: nothing run.
2. The right one: `zmags smart` of a zmag-02 drive. The password is in no log.

### V03 Cards in
1. From the test client, one card image of each camera into the project `P-Full`: each is hashed, named and `warm`. One twice: "Already dumped".
2. An ingest cut off half-way (the client killed), then again: one whole mag, nothing left in `.incoming`.
3. serve killed (`kill -9`) during a commit: after its restart the mag is whole and its hashes are right.

### V04 Proxies
Both profiles for each camera. `tests/proxy-check.py --source` is `ok` for every clip, on the GPU. serve restarted during a job: the job is done again, no `.partial` is left.

### V05 Library, sorting, search, exports
1. Move, copy and remove a mag between projects; search; log a clip and give it out.
2. An export of one mag and of a project; opened by an account of `magvault-bins`; an export's folder deleted and exported again.
3. What the batch under test adds (marked mags, changed and removed exports), step by step from its own list in HANDOVER.md.

### V06 The client
Sync. serve down: the client says so, a card can still be ingested and its mag waits, and the client comes back by itself. (Corrected after the run: a client has no Library, pull or Encoder since D35.)

### V07 Wipe zmag-02, build it again
1. **Steps 1 to 3 of "The drives".** Save the script's whole output.
2. The copies of zmag-02: Magvault says it is not plugged in. `zmags forget`: its copies stop counting, and the Zmag manager shows how many each mag has left. (Corrected after the run: the health file does not name mags without a copy, D34.)
3. `zmags drives`: exactly the two drives, by serial. Then **step 4**, `zmags new … --role primary`, in the TUI. A first try is ended with Esc: nothing is written.
4. The start-state's three other drives are as before (`lsblk`: the same partitions and labels), and wildraid's state in Magvault is unchanged.

### V08 Copies, cold and back
1. All `P-Full` mags copied to the new zmag, whole and checked. A second zmag of two loop files, and the same copies.
2. Evict, purge and `zmags clear` one mag: `cold`, its space comes back with the snapshots. Evicting a mag with one copy only: refused.
3. An export with that mag: the pull asks for the zmag; eject and import it; the mag is `warm` and every hash is right.
4. A copy cut off by `kill -9` of serve: done again, whole. A changed byte in a copy on the loop zmag: found by the check, and said.
5. `zmags replace` on the loop zmag onto a third loop file; a scrub; no error.

### V09 Snapshots, readers, keys
The nightly run by hand; a mag folder deleted by mistake comes back from a snapshot; `snapshots clear`. A reading account and its key: made, used and taken away through Magvault, with logins paced as in guidelines §10. Steps that need a new system account are SKIPPED.

### V10 Screens
Every screen at 150x42 and 120x36: nothing cut, F1 right.

### V11 End state
1. The loop zmags ejected and forgotten, their files deleted, `allow-loop-devices` as it was. The new zmag on the two real drives stays, with the copies.
2. `debug: no`; config as in the backup. The mags of V00 are all there, unchanged; the `P-Full` ones stay, and are listed.
3. The drive table again: the three "never" drives are as in V00.
4. Health: `ok`, or the reason named. The password buffer deleted. The report, searched for the password and for people's names.

## What stays with the owner

Resetting the test server; sshd, accounts and the rest of its system; and wiping `mags/`, the projects or the database.
