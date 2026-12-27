# Test plan: Logging fixes and the proxy cache, on the test server

A short recheck of the findings of `logging-clients-serval-9d894c1-20261225` (issues 8, 9 and
10), and the first fetch of proxies from a real server (PLAN D60 step 3). Run by the bot alone.
**No drive is wiped.** The player itself is not tested: MagPlay needs a machine with a screen.

- **Server:** The test server. **Client:** The test client. **Commit under test:** the head of `dev2` on Forgejo (record it).
- **Rules:** those of `logging-clients-serval-20261225.md`. The proxies are only read on the server.
- **Report:** `logging-recheck-serval-<commit>-<YYYYMMDD>` in `odofad/test-evidence`. No commits to `dev2` while the test is open.

## Steps

### R00 Backup and start state
Binaries, config and database backed up; the counts, hashes, drives, claims and the test mag's logging as they are.

### R01 Install
The same build on both machines, serve restarted once. Schema 16 as before, counts the same, health `ok`.

### R02 `u` right after the first value (L03.4, finding 1)
A value set on the client's screen, then `u` within a few seconds: the claim's file is gone on the server, and the screen does not say that nobody is logging the mag.

### R03 Refusals and long lines (L07, finding 2)
A mag held on the server, a value on it from the client: the reason can be read at 150x42 and 120x36, with the mag's display name. No line is cut without `…`.

### R04 The small findings (3 to 8)
1. No copy of the catalogue: `magvault logging` fetches it.
2. The outbox names the mag as people see it, the clip and the change in words.
3. Server not reached: the message says so; reopened with changes waiting, the screen does not say saved.
4. `u` is not offered beside a mag that somebody else logs.
5. A claim made while serve is stopped gives one `mag-claimed` event when serve starts.
6. The dashboard and its key line name Logging.

### R05 Proxies
1. `magvault logging proxies <mag>` over SSH: every proxy is here and has the server's checksum. The server's files are unchanged.
2. The client's Logging screen fetches the selected clip's proxy, and says why there is no player.
3. Nothing outside the proxies can be read with the client's key this way.

### R06 End state
Every value taken back, no claims, the outbox empty, the client's config as it was; counts, hashes and drives as in R00; health `ok`.
