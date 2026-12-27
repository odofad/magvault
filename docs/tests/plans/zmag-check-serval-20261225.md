# Test plan: checking the copies on a zmag, and one request per export, on the test server

Two changes of 25 December on real hardware: `zmags check` (`v` and `V`, schema 14) and
`exports add --all` as one request. Run by the bot alone. **No drive is wiped.**

- **Server:** The test server. **Client:** The test client. **Commit under test:** the head of `dev2` on Forgejo (record it).
- **Rules:** those of `fixes-serval-20261225.md`, with these changes:
  - the loop zmag's files are below `/home/magvault/check-test/`;
  - bytes are changed by hand only in the loop zmag's copy of a `P-Full` mag.
- **Report:** `zmag-check-serval-<commit>-<YYYYMMDD>` in `odofad/test-evidence`. No commits to `dev2` while the test is open.

## Steps

### C00 Backup and start state
Backup, database snapshot, the list of mags, zmags, exports and drives with serials.

### C01 Install and upgrade
The same build on both machines, serve restarted. The database goes from schema 13 to 14 (one line in the log), counts and hashes as before, health `ok` after two minutes.

### C02 One request for a project
A new export of `P-Full`, then `exports add <export> --all`: one request in the log, every mag done, exactly one `export-done`. `--all` again: nothing left.

### C03 Check a whole zmag
1. `zmags check zmag-06`: the answer has the number of its copies. `zmags list` counts down, `zmags show` says `check waits`, then `checked <today>`. Every copy is right.
2. While it runs: ejecting zmag-06 is refused, with the reason. A mag copied to the loop zmag starts after one mag at most.
3. `V` on the screen, then `V` again: the rest is dropped, `zmags list` says none asked for.
4. serve restarted while checks wait: they go on by themselves.

### C04 A damaged copy is found
1. Two `P-Full` mags on the loop zmag. Three bytes changed in one copy, size and date kept.
2. `zmags check <loop zmag>`: that copy is `suspect`, the log names the file, health names the mag, the other copy is `checked`.
3. `zmags copy` there again: copied whole, right, health `ok`.
4. The loop zmag ejected, a check asked for: it waits. Imported: it is done by itself.

### C05 Screens
At 150x42 and 120x36: the keys line whole, `check waits` in the contents pane, the operations strip with how many are to go, F1 whole.

### C06 End state
The loop zmag ejected and forgotten, its files gone, `allow-loop-devices` as it was, the test's export deleted. Mags and hashes as in C00, the five drives as in C00, config as in the backup, health `ok`, the password buffer deleted.
