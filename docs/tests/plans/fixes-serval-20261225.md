# Test plan: short retest of the full test's fixes on the test server

The fixes of issues 3, 4 and 5, and of the health check's tie, on real hardware. Run by the bot
alone. **No drive is wiped.**

- **Server:** The test server. **Client:** The test client. **Commit under test:** the head of `dev2` on Forgejo (record it).
- **Rules:** `docs/testing-guidelines.md` §9–§11, and "The password", "Allowed, and not" and "Stop at once if" of `full-serval-20261225.md`, with these changes:
  - no real drive is erased; `zmags new`, `zmags replace` and the erase script are not used on one;
  - zmag-06 (the Seagate `ZC20L911` and the Toshiba `314AKTRKFWCC`) is copied to, read, ejected and imported, by Magvault only;
  - one zmag of two loop files below `/home/magvault/fixes-test/`, and `/etc/magvault/allow-loop-devices` for as long as it lives. `zmags new` gets those two loop devices by name, after `losetup` shows that they are those files;
  - bytes are changed by hand only in a `P-Full` mag's copy on the loop zmag, and in a `P-Full` mag's `INFO.TXT` or like small file online (kept first, and put back).
- **Report:** `fixes-serval-<commit>-<YYYYMMDD>` in `odofad/test-evidence`. No commits to `dev2` while the test is open.

## Steps

### R00 Backup and start state
As V00 of the full test: backup, database snapshot, the list of mags, zmags, exports and drives with serials.

### R01 Install
The same build on both machines, serve restarted. Counts as before, health `ok` after two minutes, no new WARN or ERROR.

### R02 `exports add <export> --all` (issue 3)
1. A new export of `P-Full` with `--all`: every mag of the project is added, copied and checked. `--all` again: nothing left to add.
2. A file deleted in it: `exports show` and `bins show` both say `changed`, and why. The mag added again: `done`.

### R03 Progress moves (issue 5)
1. A card ingested on the client: the copy's percentage rises, then the upload's.
2. A mag copied to zmag-06: `zmags list` shows more than one percentage above 0 on the way.

### R04 A damaged copy (issue 4)
1. A `P-Full` mag on zmag-06 and on the loop zmag. Three bytes changed in the loop zmag's copy, size and date kept. The mag evicted and cleared: `cold`.
2. zmag-06 ejected, the mag asked for: the pull fails on the hashes, nothing goes online, that copy is `suspect`, health names it, and the request stays open and asks for zmag-06.
3. zmag-06 imported: the same request goes on by itself. The mag is `warm` and every hash is right.
4. Evicting it now is refused: one good copy only.
5. `zmags copy` to the loop zmag: copied whole again. Hashed by hand against the online mag: the same. The copy counts, evicting is allowed (not done), and health is `ok`.

### R05 Health
A small file of an online `P-Full` mag changed: `reconcile` says so, health names the mag. Put back, and checked with `--verify-hashes`: health is `ok` within two minutes.

### R06 Screens (issue 5)
At 150x42 and 120x36: the Zmag manager opens on a zmag that is there, the forgotten ones last; the Logs filter keeps the last module in sight; `magvault bins` shows whole names.

### R07 End state
The loop zmag ejected and forgotten, its files gone, `allow-loop-devices` as it was. The mags of R00 all there, their stored hashes unchanged. The five drives as in R00. Config as in the backup, health `ok`, the password buffer deleted.
