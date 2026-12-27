# Test plan: programs with read access on the test server (D36, step 3)

Another program on the server may read the mags, the proxies, the exports and the catalogue,
and can change nothing. Settings has a popup for it, the command line has `magvault readers`,
and the root helper sets the rights. The fixes of the last test (sealing, Settings' key lines)
are checked too.

- **Server:** The test server (`ssh <test-server>`). **Client:** The test client. Read `the test server's brief` on the test client first.
- **Tester:** a Claude bot on the test client that runs and checks every step itself.
- **Commit under test:** the head of `main` (record it; it must include `45063c4`). **Before:** `a8159dc`.
- **Report:** `docs/tests/phase8a-readers-serval-<commit>-<YYYYMMDD>.md`, captures in `docs/tests/assets/<same name>/` (testing guidelines §10, §11), committed to its own branch, `claude/phase8a-readers-serval-<commit>-<YYYYMMDD>`, not to `main`.
- **Rules:** every rule in `docs/testing-guidelines.md` §9–§11. No commits to `main` while the test is open.

## The password

As in `docs/tests/plans/sudo-serval-20261223.md`, "The password", all of it, but for the one
wrong password on purpose: here it is A04.1, and there is no other. The password is `magvault`'s,
in `MV_SUDO_PW`. If it is not set, stop and ask.

## Out of bounds

As in `docs/tests/plans/phase8a-library-serval-20261223.md`, "Out of bounds". No `zpool` command
of any kind, no `zfs` command typed by hand. zmag-02 stays imported and ONLINE, with no snapshot
added. sshd, `~magvaultclient/.ssh/authorized_keys` and `/etc/sudoers.d/` stay as they are. The
orphan mag folders are not touched by hand.

**No ACL, owner or mode in the archive is changed by hand,** but for A07.1 (one entry on
the bins folder, which Magvault puts back). Everything else is Magvault's to set.

**Accounts:** A01 makes two, `mvtestreader` and `mvtestlib`, and A09 removes them. No other
account or group is made or removed by hand. The groups `magvault-readers` and `magvault-library`
are made by Magvault and stay.

**Packages:** none installed. `getfacl` is used if it is there.

## If something goes wrong

If serve cannot read or write its own files after A03, or a client can no longer upload, stop
there. Do not repair rights by hand. Record `getfacl` (or `getfattr -d -m - `) of the folder and
its parents, and report.

## Steps

### A00 Backup and start state
1. Back up the binaries, the config folder, `/etc/magvault` and the database (`sqlite3 .backup`) into `/home/magvault/backup-<date>-pre<commit>/`.
2. Record the build, `path.conf`, `id` of `magvault`, `magvaultclient`, `magvault-producer` and `llmtest`, `getent group | grep magvault`, `magvault mags`, `magvault exports`.
3. Record for `mags`, `mags/.incoming`, `mags/.incoming/.clients` and what is directly in it, `proxies`, `bins`, `db`, `logs`, the config folder, `event_folder` and its folders: `stat -c '%a %U:%G %n'` and `getfacl -p`. These are compared in A03.
4. For each of those folders, `findmnt -no TARGET,FSTYPE,OPTIONS -T <folder>`. On ZFS the options must have `posixacl`. If one has not, **stop after A02** and say which: the owner sets that property.
5. For every file below `mags/`: inode, size, mtime, owner, mode, sorted into one file (`find … -printf`). dmesg's SATA and amdgpu lines.

### A01 The two accounts
As the test server: `sudo useradd --system --no-create-home --shell /usr/sbin/nologin mvtestreader`, and the same for `mvtestlib`. Record both `id`s. Below, "as mvtestreader" is `sudo -u mvtestreader …`, run by the test server.

### A02 Build and install; the last test's fixes
1. Build; install `magvault` and `magvault-helper` on the test server and `magvault` on the test client, the same build on both. Restart serve. Record the sha256s. No ERROR and no new WARN in the log.
2. `magvault readers`: no program has read access. The Settings popup says the same (`a`, then Esc).
3. Settings on the test server (120x36, 150x42) and on the test client: Enter on a path and type: both key lines say what Enter and Esc do then. Esc. A long path of the selected line is whole on the row below. Save nothing.
4. The Library's `z` says it sends the project.
5. As `mvtestreader`: listing a mag folder and reading `event_folder/readers/share.txt` are `Permission denied`. Record what the database, the logs and the config answer.

### A03 The first program, in the TUI
1. Settings, `a`, `a`, `mvtestreader`, `n` (no names), Esc at the password: nothing ran, no group was made, no ACL changed.
2. The same again with the password. Record how long it takes, the lines it says, and the log (`readers` or the helper's module): the groups made, folders and files looked at, entries set, any that were left.
3. The popup lists `mvtestreader`, `archive and catalogue`, and no amber line. `magvault readers` says the same.
4. A00.3 again. New: the entry `group:magvault-readers`: `r-x` on `mags`, `proxies` and `bins` with a default entry; `---` on `mags/.incoming`, `db`, `logs` and the config folder. `event_folder/readers` has the group `magvault-readers`, `event_folder/library` the group `magvault-library`. Every other entry, owner and mode is as before, those of `magvault-bins`, `magvaultclient`, `magvault-producer` and `llmtest` too. **Compare effective rights, the mask counted,** not the entries alone.
5. A00.5 again: the same inodes, sizes, times and owners. Record any mode that shows differently (a new mask shows as the group's mode) with one example.
6. serve still works: `magvault status`, `magvault reconcile --all` with the known findings only. The test client: `magvault status`, `magvault projects`, `magvault mags show <one>`. As `magvault-producer`: `magvault projects --all`.

### A04 Refusals
1. The one wrong password on purpose, in the popup (`s`): refused, nothing run.
2. `magvault readers add` for `root`, `magvault`, `magvaultclient`, `magvault-producer`, `nosuchaccount`: each refused with its reason. The first ones may be refused before the password. Type the right password where it is asked.
3. As `magvault-producer`: `magvault readers` is refused, and Settings is not opened.
4. `magvault readers add mvtestreader </dev/null`: refused, nothing run.

### A05 What the program can and cannot do
As `mvtestreader`. Take one mag uploaded from the test client, one from before Phase 8a, and one ingested on the test server if there is one.
1. **Reads:** list each mag; copy one media file of each to `/tmp/mvtest-<n>` and compare its SHA-256 with `files.sha256` in the catalogue; read `magcard.txt`; one 320p proxy; one file of an export; `readers/share.txt` and each path it names; the catalogue through `python3` with `mode=ro&immutable=1`. Then delete `/tmp/mvtest-*`.
2. **Count:** every file of every mag in the catalogue is readable (`find <mag> -type f ! -readable` is empty but for `.magvault`). Every proxy with `done`, and every file in the bins too.
3. **Closed:** `mags/.incoming` and what is below, by full path too; `db/` and the database file by full path; `logs/`; the config folder and `path.conf` by full path; `event_folder/inbox/admin`, `answers/admin`, a client's inbox; `event_folder/library/`; `.magvault/` in a mag that has one: all `Permission denied`.
4. **Changes nothing,** each refused: `touch -c -a` on a media file, `chmod u+r` on it, `ln` of it to `/tmp`, `mv` of the mag folder to a new name beside it, `mkdir` in a mag, in `proxies` and in `bins`. For deleting, `test -w` on a mag folder says no; no real delete is tried. If one works, record it, undo it, FAIL.
5. `llmtest` and `magvaultclient` still cannot list a mag folder.

### A06 New mags, exports, pulls
1. Ingest a small card on the test client (`--force` if needed) and sync. After the commit, with no step in between, `mvtestreader` reads every file of the new mag. No `readers` WARN. While it uploads, the upload folder is `Permission denied`.
2. When its proxies are done, `mvtestreader` reads them.
3. Export that mag from the Library to a new export `P8a-Readers`: when it is `done`, `mvtestreader` reads it, and the group `magvault-bins` has the same rights there as in older exports (`getfacl`).
4. If a cold mag has its copy on zmag-02, ask for its pull: readable when it is back. Else SKIPPED; do not clear a mag for it.
5. Restart serve: no `readers` WARN; A05.1 once more on one mag.

### A07 A program with the names, mending, changing
1. **Mending:** as the test server, take the entry away from the bins folder alone, not from what is in it: `sudo setfacl -x g:magvault-readers -x d:g:magvault-readers <bins>`. `magvault readers` and the popup have the amber line about `bins`. `s` with the password: gone, and `getfacl` of the bins folder is as in A03.4. If `setfacl` is not there: SKIPPED.
2. `magvault readers add mvtestlib --people` at the hidden prompt: listed with the names of people. As `mvtestlib`: `event_folder/library/` and both catalogues are readable, and `people` has rows. It was quicker than A03.2: record the time and the entries set (0 or nearly).
3. The popup, `mvtestlib`, `p`, the password: only the general catalogue is left. As a new process `library/` is `Permission denied`.
4. `p` again: the names are back.

### A08 Screens
Every state of the popup at 120x36 and 150x42: empty, two programs, the account, the question about names, the password with dots, a refusal, the amber line, remove. Nothing cut, no key missing. Settings' key line shows `a apps`; F1 names it.

### A09 Taking away, end state
1. The popup, `mvtestlib`, `x`, `n`: kept. `x`, `y`, the password: gone. `magvault readers remove mvtestreader --yes` with the password at the prompt: gone. A second remove is refused.
2. As each, in a new process: a mag folder, both catalogues: `Permission denied`.
3. `sudo userdel mvtestreader`, `sudo userdel mvtestlib` (as the test server). The two groups stay, empty.
4. The state as in A00.2 and A00.3. The entries stay: that is meant. zmag-02 ONLINE. dmesg: nothing new. No ERROR in the log. The failed sudo logins of `magvault` are the one of A04.1 and no more.
5. Write the report (§10): status line, rules kept, a PASS / FAIL / SKIPPED table per step, evidence, the screen review (§11), numbered findings with a suggested fix, sha256s, the backup location. Search the report and every capture for the password as the sudo plan says, for secrets and for `PRIVATE KEY`, and say so. Leave the names of people out of the report.
