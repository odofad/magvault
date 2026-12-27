# Test plan: Logging from a client, on the test server

Step 2 of Phase 8 (PLAN D60) on real hardware: the client's Logging screen, its copy of the
catalogue, claims, and work without the server. Run by the bot alone. **No drive is wiped.**

- **Server:** The test server. **Client:** The test client. **Commit under test:** the head of `dev2` on Forgejo (record it).
- **Rules:** those of `fixes-serval-20261225.md`, with these changes:
  - only mags of the test project are logged, and what is set there is taken back at the end;
  - the server is made unreachable **on the client only** (a wrong host in the client's own config), never by touching the test server's network or sshd;
  - a claim's file is changed by hand only in L05, only for a test mag.
- **Report:** `logging-clients-serval-<commit>-<YYYYMMDD>` in `odofad/test-evidence`. No commits to `dev2` while the test is open.

## Steps

### L00 Backup and start state
Backup of the binaries, config and database. The list of mags, zmags, exports and drives with serials. The logging of the test mags as it is.

### L01 Install and upgrade
The same build on both machines, serve restarted. Schema 15 to 16 (one line in the log), counts and hashes as before, health `ok` after two minutes. `claims/` and `claims/expired/` are there, group `magvault-spool`, 2775.

### L02 The copy arrives
`magvault logging` on the client lists the same mags with the same counts as on the server. No new right was given on the test server. The key's copy names people; the general catalogue names nobody.

### L03 Logging from the client
1. On the screen: Type, size, an animal, a rating on one clip. Within a minute the server's `magvault logging show` has the same, and the clip's name is the same on both.
2. The mag says "being logged by" the client on the server's screen.
3. `Ctrl+Z` on the client takes the last change back on the server too.
4. `u` lets the mag go: the claim's file is gone.

### L04 Without the server
1. The client cannot reach the test server. Three clips logged and one note: the screen shows them, `magvault logging outbox` lists them waiting, and `Esc` never waits.
2. The client is closed and opened: they are still there.
3. The server is back: they go out by themselves, in order, once each.

### L05 Two loggers
1. A mag held on the server: the client says who has it, and does not write over it.
2. The client logs that mag offline, then connects: refused, kept in the outbox with the reason, not shown as logged. The mag let go on the server, `outbox again`: applied.
3. A note on a held mag is added all the same.
4. A claim past its time is void: the next logger takes the mag, the old file is in `claims/expired/`, one `claim-expired` event.
5. A claim's file deleted by hand: one `claim-cleared` event.

### L06 serve stopped and started
serve stopped: a claim and a sent change are taken in. serve started: the change is applied once.

### L07 Screens
At 150x42, 120x36 and 80x24, on both sides: the keys line whole, F1 whole, no text cut without `…`.

### L08 End state
Every change of the test taken back, no claims, the outbox empty, the client's config as it was. Mags and hashes as in L00, the drives as in L00, health `ok`, the password buffer deleted if it was used.
