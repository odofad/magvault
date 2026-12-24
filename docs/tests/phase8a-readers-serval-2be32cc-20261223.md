# Programs with read access on serval (D36, step 3) — 2be32cc, 2026-12-23

Plan: [plans/phase8a-readers-serval-20261224.md](plans/phase8a-readers-serval-20261224.md). SOP: [../sop/read-access.md](../sop/read-access.md).

- **Commit under test:** `2be32cccd5a0d247b30168ee4e37c5e39e54d253`, the head of `main`. It includes 45063c4, 098abb7, fc1e303 and 33c6f0b. **Before:** a8159dc.
- **Hosts:** serval is the server; claude_vm is the client (key `claude-vm`).
- **Run:** 2026-12-23, 14:30–14:56 UTC. Only log lines from 14:30 on are counted; the WARN and ERROR lines of the morning's tests (the last at 10:59:47 UTC, 12:59 SAST) are not.
- **Captures and evidence:** [assets/phase8a-readers-serval-2be32cc-20261223/](assets/phase8a-readers-serval-2be32cc-20261223/index.md).

## Status

**FAIL in one display check (A02.3, claude_vm's Settings). Every other step is PASS, with findings.** Nothing blocked the run, and serve and the client kept access to their own files throughout.

- **Read access works as the plan says.** A program with access reads every mag, proxy, export file and the catalogue, and nothing else. Every write, rename, link and mode change was refused.
- **New mags:** a new upload was readable the moment it was committed. The upload folder stayed closed while it uploaded.
- **Setting the rights:** the first setup set 1489 ACL entries and changed no older entry or mask. Mending set 2, and a second program set 0.
- **The names of people:** `p` moves an account in and out of `magvault-library`, and the library catalogue opens and closes with it.
- **Taking access away:** both programs lost access for new processes. The accounts are deleted; the two groups stay, empty.
- **The password:** one wrong password on purpose (A04.1), and the journal has exactly one sudo failure for `magvault` since 14:30.

**FAIL:** A02.3 on claude_vm. The client's Settings cuts long values in the right pane at both sizes (finding 1). It is a display fault, nothing more.

**SKIPPED:** A06.4, because no mag on serval is cold. All 23 are online.

## Rules kept

- **Before A00:** `sudo -l -U magvault` lists only `(root) /usr/lib/magvault/magvault-helper`, with no NOPASSWD rule. `/etc/sudoers.d/` has 7 files (`ev/pre-a00.txt`). It is the same at A09. serval's own password-free sudo was left as it is.
- **Accounts:** `mvtestreader` (uid 999) and `mvtestlib` (uid 995) were made beforehand by the owner, each in its own group only (`ev/pre-a00.txt`). I made no account and no group; Magvault made `magvault-readers` (980) and `magvault-library` (979). Both test accounts were removed in A09.3, and the two groups stay, empty.
- **Out of bounds:** I kept all of it, as in the phase8a-library plan.
  - No `zpool` command of any kind, and no `zfs` typed by hand. zmag-02 was seen only through `magvault zmags`: ONLINE, 4 copies, no snapshot added.
  - wildraid, zmag's drives, the OS disks, sshd, `authorized_keys`, `sudoers.d` and the orphan mag folders were not touched. The sha256 of `sshd_config`, every file in `sshd_config.d/` and `~magvaultclient/.ssh/authorized_keys` is the same at A00 and A09.
  - No ACL, owner or mode was changed by hand, except A07.1's `sudo setfacl -x g:magvault-readers -x d:g:magvault-readers /srv/magvault/bins`.
  - No package was installed.
- **ZFS and ACLs:** every ZFS folder that matters has `posixacl` (A00.4). The config is on ext4, which does not list it.
- **The password:**
  - It came from the owner straight into a tmux buffer on claude_vm, and it went only into Magvault's popup or the CLI's hidden prompt, by `tmux paste-buffer`. It was never on a command line, in a file, a log, a capture or this report.
  - There was one wrong password on purpose (A04.1, the string `not-the-pw-0`), and no other refusal by sudo.
  - Before the buffer was deleted, the report and every capture were searched for it, with no hit.
- **Secrets and names:** no key body and no `PRIVATE KEY` is in the report or the captures. The two people's names of the library catalogue are not in them either: the checks print counts only. None of the people's names is in this report.
- **Card image:** `~/Sony-NEX-VG20.img`, opened read-only (`losetup -r`, `mount -o ro`), then unmounted and detached. `losetup -a` is empty at the end.
- **Deleting:** `/tmp/mvtest-*` on serval, as the plan says, and my own scripts in serval's `/tmp`. Nothing else was deleted by hand.
- **Read first:** the brief, `CLAUDE.md`, testing guidelines §9–§11, `docs/sop/read-access.md`, the whole plan, and the "Out of bounds" and "The password" sections it points to.

### Things done that the plan does not spell out

- **ADB's stale popup (A07.1):** the 120x36 admin TUI had had the popup open since before A03, and it still said "none yet". My `a`, meant to open the popup, began an add there instead. I pressed Esc at the account prompt, so nothing was run. Closing and reopening the popup showed the true list. That is finding 7.
- **A08's refusal at 120x36:** to capture it, I added `root` in the 120x36 TUI, answered `n` and gave the password. The helper refused it, as in A04.2. It was not a wrong password, and sudo logged no failure.
- **Only one TUI ran the actions.** Each step's keys went to the 150x42 TUI only, so nothing ran twice. Captures of a 120x36 state come from walking the same screens there.

## Results

| Step | Result | What was seen |
|---|---|---|
| Pre-A00 sudo | PASS | Only the helper rule, with no NOPASSWD; 7 files in `sudoers.d` |
| A00.1 backup | PASS | `/home/magvault/backup-20261223-pre2be32cc/`, sqlite `6b409913…`, integrity ok, schema 12 |
| A00.2 start state | PASS | 22 mags (online), 9 projects, 46 clips, 309 files, 27 jobs, 7 exports, 4 placements; path.conf `246914e1…` |
| A00.3 folders | PASS | stat, getfacl and the mounts of every folder; 629 entries below `mags/` |
| A00.4 posixacl | PASS | Every ZFS folder has it; the config is on ext4 |
| A00.5 log, journal, dmesg | PASS | 0 sudo failures before the run; dmesg has no disk or GPU errors |
| A01 accounts | PASS | `id` of both recorded, each in its own group only; nothing made |
| A02.1 build, install | PASS | `magvault 0.1.0 (2be32cc)` everywhere (sha256 below). The restart at 14:37:12 had no WARN, and `answers/admin` is magvault:magvault again |
| A02.2 empty popup | PASS | "no program has read access"; the popup says "none yet". Its key line touches the border (finding 2) |
| A02.3 Settings key lines | **FAIL** (claude_vm) / PASS (serval) | serval: both key lines are right, and the "on disk" path wraps whole. claude_vm: the key lines are right, but `value /home/ubuntu/mvclient-serval/cli…` stays cut at both sizes (finding 1). Nothing was saved |
| A02.4 Library `z` | PASS | The key line has `z project to zmag`, and the popup says "Send ServalTest (16 mag(s))"; cancelled |
| A02.5 before access | PASS | `mvtestreader` is denied the mags, `share.txt`, the database, the config and `/home/magvault`. But `logs/` and today's log are readable by any account (finding 5) |
| A03.1 add, cancelled | PASS | `a`, `a`, `mvtestreader`, `n`, Esc at the password: "cancelled; nothing was run"; no group made |
| A03.2 add | PASS | Password, then Enter at 14:40:52; done in about 1 s. Groups made; "1019 folder(s) and file(s) … looked at, 1489 ACL entry(ies) set". The status line is cut in the middle (finding 3) |
| A03.3 list | PASS | `mvtestreader  archive and catalogue`, with no amber line, in the TUI and the CLI |
| A03.4 entries | PASS | As planned: r-x and a default on mags, proxies and bins; `---` on `.incoming`, db, logs and config. No older entry or mask changed. Extra: defaults on `.incoming`, `.clients` and `.clients/<label>` (see A06.1) |
| A03.5 files | PASS | The same 629 entries; only an mtime from before the setup changed (the client TUI at 14:39:03) |
| A03.6 serve and clients | PASS | serve ok, reconcile 22 ok, the client's status and projects, the producer's `projects --all` |
| A04.1 wrong password | PASS | "sudo did not accept the password; nothing was run"; one WARN and one pam failure |
| A04.2 refused accounts | PASS | root, magvault, magvaultclient, magvault-producer and `nosuchaccount` are refused with the right reason, but only after the password (finding 4) |
| A04.3 producer | PASS | CLI: "read access is the admin's to give"; TUI `s`: "Settings are the admin's…" |
| A04.4 no terminal | PASS | `</dev/null`: "needs the sudo password: on the terminal, or one line on stdin; nothing was run"; no log line, no pam failure |
| A05.1 reads | PASS | Mag14 (claude_vm), Mag13 (before Phase 8a), Mag09 (ingested on serval): the SHA-256 of each copied file is the catalogue's. `magcard.txt`, a proxy, an export file, `share.txt` and the catalogue (ro, immutable) were read. `share.txt`'s `events` is denied (a note below) |
| A05.2 counts | PASS | 22 mags with 0 unreadable files (`.magvault` aside); 46 of 46 done proxies and 133 of 133 bins files are readable |
| A05.3 closed | PASS | `.incoming` and below (by full path too), db and its file, logs and today's log, config and `path.conf`, `inbox/admin`, `answers/admin`, `inbox/claude-vm`, `library/` and its catalogue, `.magvault`: all `Permission denied` |
| A05.4 no changes | PASS | `touch -c -a`, `chmod`, `mv`, the three `mkdir`: refused. `ln` failed (another file system). `test -w`: no. The file's atime and mode are the same |
| A05.5 others | PASS | `llmtest` and `magvaultclient` cannot list a mag |
| A06.1 new mag | PASS | Mag17 was committed 14:47:39.9. 0.3 s later `mvtestreader` had read all 15 files (97,570,540 bytes). Each upload folder was denied as it appeared. No `readers` WARN |
| A06.2 its proxies | PASS | Both proxies read (280,730 bytes) |
| A06.3 export `P8a-Readers` | PASS | Created at 14:49:17, done at 14:49:21. One export (8 in all); all of it is readable. `magvault-bins` has the same entries as `P8a-Sealed` |
| A06.4 cold pull | SKIPPED | No mag is cold (23 online). None was cleared for it |
| A06.5 restart | PASS | Restart at 14:50:01, no `readers` WARN. A05.1 again on Mag17: SHA-256 equal; the catalogue's generation 17 has it |
| A07.1 mending | PASS | After the `setfacl -x`: "readers cannot read all of bins; `magvault readers setup` mends it", amber, in the CLI and the popup. `s` with the password: "2 ACL entry(ies) set", the line is gone, and bins is as in A03.4 |
| A07.2 `add mvtestlib --people` | PASS | Listed "archive, and the catalogue with the names of people". `library/` and both catalogues are readable, and `people` has 2 rows. Took 0.55 s (A03.2: about 1 s); 0 entries set |
| A07.3 `p` | PASS | "mvtestlib taken out of the group magvault-library". A new process is denied `library/`; the general catalogue is still readable |
| A07.4 `p` again | PASS | In `magvault-library` again, and `library/` is readable |
| A08 screens | PASS, with findings 2, 3, 8, 9 | Every state at both sizes: empty, two programs, the account, the names question, the password dots, a refusal, the amber line, remove. Settings' key line has `a apps`, and F1 says "a the programs that may read the archive" |
| A09.1 remove | PASS | `x`, `n`: kept. `x`, `y`, password: "mvtestlib has no read access any more…". CLI `remove mvtestreader --yes`: gone. A second remove: "the helper refused: mvtestreader has no read access" (after the password, finding 4) |
| A09.2 new processes | PASS | Both are denied a mag folder and both catalogues |
| A09.3 userdel | PASS | Both accounts are gone; `magvault-readers` and `magvault-library` stay, empty |
| A09.4 end state | PASS | As A00 plus A06: 23 mags, 48 clips, 321 files, 28 jobs, 8 exports, 4 placements. path.conf, sshd and `sudoers.d` are the same. Every folder's stat and getfacl equal A03.4's. zmag-02 ONLINE. 0 ERROR since 14:30, and exactly 1 sudo failure (14:42:43). dmesg: nothing new but an old AppArmor `who` denial |
| A09.5 report and search | PASS | This report; the search is below |

## Evidence

### Before A00

```
$ sudo -l -U magvault
User magvault may run the following commands on serval:
    (root) /usr/lib/magvault/magvault-helper
$ id mvtestreader; id mvtestlib
uid=999(mvtestreader) gid=982(mvtestreader) groups=982(mvtestreader)
uid=995(mvtestlib) gid=981(mvtestlib) groups=981(mvtestlib)
```

### A03.2: the first setup (log)

```
2026-12-23T14:40:53Z  INFO   readers   Give mvtestreader read access: the group magvault-readers made
2026-12-23T14:40:53Z  INFO   readers   Give mvtestreader read access: the group magvault-library made
2026-12-23T14:40:53Z  INFO   readers   Give mvtestreader read access by magvault: 1019 folder(s) and file(s) of the archive looked at, 1489 ACL entry(ies) set; mvtestreader may read the mags, the proxies, the exports and …
```

### A06.1: the new mag, as `mvtestreader`, polled every 0.1 s (`ev/a06-1-watch.txt`)

```
--- 14:47:27.838 upload dir 20110501_Lake-Natron_VG20_video_5863d4e2-… (2770 magvaultclient:magvault-spool)
ls: cannot open file '…/.clients/claude-vm/20110501_Lake-Natron_VG20_video_5863d4e2-…': Permission denied
--- 14:47:39.911 new in mags: 20110501_Lake-Natron_VG20_video_5863d4e2-… (750 magvault:magvault)
    files 15; unreadable as mvtestreader: []; bytes read: 97570540; done 14:47:40.219
```

The readers' default entries on `.incoming/.clients/<label>` (A03.4) are what make it work: the uploaded files carry `group:magvault-readers:r-x` into the mag when it is committed. The readers still cannot reach the upload, because `.incoming` has `group:magvault-readers:---`.

### A07.1: the mending

```
$ magvault readers
mvtestreader            archive and catalogue
WARNING: readers cannot read all of bins; `magvault readers setup` mends it
…
2026-12-23T14:51:51Z  INFO   readers   Set the readers' access on the archive by magvault: 1085 folder(s) and file(s) of the archive looked at, 2 ACL entry(ies) set
```

### A09.4: sudo failures of `magvault` since 14:30

```
2026-12-23T14:42:43+00:00 serval sudo[1969031]: pam_unix(sudo:auth): authentication failure; logname=serval uid=1001 euid=0 tty=/dev/pts/1 ruser=magvault rhost=  user=magvault
```

That is A04.1's, and the only one.

### Notes, not findings

- **`events` in `share.txt` is denied to a reader** (A05.1). This is as designed: `docs/app-access.md` says a program that wants events joins `magvault-scripts`. A comment in `share.txt`, or a line in the popup, could say so.
- **The new mag's top folder** has `default:other::r-x`; the older mags have `default:other::---`. The folder is 750, and every file below it has `other::---`, so nobody else can get in.
- **The refusal notice:** one key closed both the notice and the popup at 120x36 (A08).

## Screen review (§11)

- **Sizes:** 150x42 and 120x36, for each popup state and for Settings, the Library and F1. Every key the plan names is there: `a`, `p`, `x`, `s`, `y`/`n`, Enter and Esc.
- **Popup key line:** `↑↓ · a add · p names of people yes/no · x remove (asks) · s set the access again · Esc║`. It runs into the border at both sizes, and `Esc` has no word after it, unlike the other keys (finding 2).
- **Status line:** after an action it is cut in the middle with `…` at 150x42, e.g. `1489 ACL entry(ies) s… the mags` (A03.2, A07.3, A07.4; finding 3).
- **claude_vm's Settings:** the right pane cuts long values at both sizes (finding 1).
- **Prompts:** the password prompt shows dots only. Its help line, "Enter run · Esc cancel (nothing is run) · the password goes to sudo only", fits at both sizes.
- **Refusal notice:** it wraps whole ("…a reader has its own / account").
- **Amber line:** escape code `38;5;3` at both sizes (`cap-a07-1-amber-*.ans`).

## Findings

1. **The client's Settings cuts long values** in the right pane, at both sizes (A02.3 on claude_vm). `value /home/ubuntu/mvclient-serval/cli…` never shows whole, though serval's Settings now wraps its "on disk" path. *Fix:* wrap the value in the right pane the way serval's "on disk" line does.
2. **The Apps popup's key line touches the right border,** and its last key `Esc` has no word, at both sizes. *Fix:* end with `Esc close` and shorten the rest (for example `p names yes/no · s set again`), or put the keys on two lines.
3. **The popup's result line is cut in the middle** at 150x42 (`… ACL entry(ies) s… the mags`), so the important end of the sentence is lost. *Fix:* put the counts on one line and what the program may read on another, or wrap it in the popup and keep the bottom line short.
4. **Plain refusals ask for the sudo password first.** root, magvault, magvaultclient, an account in `magvault-producer`, an account that does not exist, and removing an account that has no access all ask for it. Only then does the helper refuse. *Fix:* run the same checks as the user, before sudo (`getent passwd`, the groups, the current list), and keep the helper's checks as the guard.
5. **`logs/` and its files can be read by any account on the server** (755 and 644). A reader is kept out by a `---` entry, but `llmtest` or any other local account can read the log. *Fix:* make `logs/` 750 (or 2750 with a group of its own), and the files 640, at serve's start, as was done for `answers/admin`.
6. **Nothing to fix:** the readers' defaults on `.incoming`, `.clients` and `.clients/<label>`, noted in A03.4, are what make a new mag readable when it is committed (A06.1). `.incoming`'s `---` keeps the upload closed. *Suggestion:* say so in `docs/app-access.md`, so the next reader of a `getfacl` does not take them for a leak.
7. **The popup does not re-read the list in a TUI that stays open.** The 120x36 admin TUI had had the popup open since before A03, and an hour later it still said "none yet". My `a` there began an add, which I cancelled. *Fix:* read the list again on each key, or on `r`, or every few seconds, like the Dashboard.
8. **The popup and `magvault readers` always name `readers/share.txt`,** even for a program with the names of people, whose file is `library/share.txt` (A07.2–A09.1). *Fix:* name `library/share.txt` next to each program that has the names, or print both lines.
9. **The password line for `p` does not say which way it goes.** It reads "Give mvtestlib read access needs your sudo password" both when the names are taken away and when they are given back. *Fix:* "Take the names of people from mvtestlib …" and "Let mvtestlib read the names of people …".

## sha256

| File | sha256 |
|---|---|
| `magvault` (the build, `/usr/local/bin`, serve's `/proc/<pid>/exe`, claude_vm's client) | `61497d6a2560267ee083e5029a593b8dc988dadf18e5eeeb40521e696e666019` |
| `magvault-helper` (the build, `/usr/lib/magvault/`) | `3cdb334120b22322afc6a3efb4d0ad0ecbc6e42357d01feb6577ea4e7b0db4b7` |
| `path.conf` (A00 and A09) | `246914e159fed0d73eb8095bbc9c41dea528b4dab757dafff217b23a09d33b3b` |
| `~magvaultclient/.ssh/authorized_keys` (A00 and A09) | `783f5983a3a20cea9c5faf07e5c4c4a7ff8d407860442367ad0ed509d2598774` |
| `/etc/ssh/sshd_config` (A00 and A09) | `f5f0b40412fd9a84b787d967efbcb576728d398e8d40d0d32c825004a04a4999` |
| `sshd_config.d/60-magvault-keys.conf` (A00 and A09) | `ec77b2e5f4d5a07c2442f5a887717905d3b4966a49307b49f586e740fadd1dfb` |

## Backup

`/home/magvault/backup-20261223-pre2be32cc/` on serval (0700 magvault) holds:
- the database (`.backup`; sha256 `6b409913…`, integrity ok, schema 12);
- the old `magvault` (`da994e11…`, a8159dc) and `magvault-helper` (`88eabd4d…`);
- the config, `/etc/magvault` and serve's unit files.

No ZFS snapshot was taken, because the brief forbids `zfs` typed by hand.

## The search

The report and every file in the assets were searched:
- **The password:** `grep -rF -f <(tmux show-buffer …)`, with the pattern taken from the buffer and never written to a file. 0 hits.
- **Secrets:** `PRIVATE KEY` and SSH key bodies. 0 hits.
- **People's names:** the two names of the library catalogue. 0 hits.

The buffer was then deleted.
