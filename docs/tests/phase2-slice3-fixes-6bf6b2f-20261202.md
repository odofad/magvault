# Slice 3 fixes retest of 6bf6b2f on elever + rafiki — 2 Dec 2026

Tested 23:41–23:47 SAST (UTC+2); log lines are UTC (`…Z`). Report only; no code changed. Previous report: `phase2-slice3-jobcard-c044c85-20261202.md`.

## Summary
| Step | Result |
|---|---|
| 0. Pull, back up, build, install, copy to rafiki, restart serve | **PASS** |
| 1. Normal-key refusal: one `error:`, client log, server WARN within ~5 s | **PASS** (CLI). TUI `e` also refused and logged on the client (nothing is sent, as documented). |
| 2. Producer-key change logged with the key label on both sides | **PASS** |
| 3. CLI and TUI client log lines use the same format | **PASS** |

## 0. Commit and install
- `/home/magvault/magvault` was fast-forwarded as magvault from c044c85 to **6bf6b2f** ("Slice 3 hardware-test fixes: Job card errors and logging").
- Backup: `/home/magvault/backup-20261202-pre6bf6b2f/` (includes `magvault.conf`). Snapshot: `wildraid/magvault/db@pre-6bf6b2f`.
- Built in release mode, installed, serve restarted (active). sha256, identical on elever and rafiki:
  - `magvault`: **94cd100d48601347487db54bfc254d16466bc2d7b5074b493861e35c9542005f**
  - `magvault-helper`: **84ddbcf35abd21486260078f174e4496740a85cf0825f3ca4c9046f21e6b4ae6** (unchanged)
- rafiki old pair: `~/mvclient-bin/old-20261202-pre6bf6b2f/`. Copied host to host. No client sessions were running.

## 1. Normal-key refusal
I removed the `producer_keys: rafiki` line from `/home/magvault/config/magvault.conf` (owner and mode kept: `-rw-r--r-- magvault:magvault-producer`). After ~6 s, `producers.txt` was empty and `magvault jobcard S2RetestReal` showed `this key: operator (the Job card is read-only)`.

**CLI** (`jobcard S2RetestReal --require-gop long-GOP`):
```
error: the key rafiki is not a producer key; the Job card is read-only for it
[rc=1]
```
`error:` appears once (no double prefix). Client log and server log (1 s later):
```
2026-12-02T21:42:21Z  WARN   project   Job card of S2RetestReal not changed: the key rafiki is not a producer key; the Job card is read-only for it
2026-12-02T21:42:22Z  WARN   client    rafiki  Job card by client key rafiki refused: the key rafiki is not a producer key; the Job card is read-only for it (project S2RetestReal)
```
**PASS.**

**TUI** (`j`, S2RetestReal, `e`): popup `Only a producer key can change the Job card. This key is read-only for it.` Nothing was sent. Client log:
```
2026-12-02T21:43:52Z  WARN   project   Job card of S2RetestReal not changed: this key is not a producer key; the Job card is read-only for it
```
No matching server line, which matches the doc (the TUI refuses on the client). The "why" wording differs slightly from the CLI (`this key` vs `the key rafiki`).

## 2. Producer-key change
I appended `producer_keys: rafiki` again (same owner and mode). After ~6 s, `producers.txt` held `rafiki` and the Job card showed `this key: producer (may change the Job card of an open project)`. No serve restart.

```
$ magvault jobcard S2RetestReal --require-gop long-GOP
S2RetestReal now requires 25 fps · HD · long-GOP
[rc=0]
```
Client and server (same second):
```
2026-12-02T21:44:30Z  INFO   project   Job card of S2RetestReal: S2RetestReal now requires 25 fps · HD · long-GOP
2026-12-02T21:44:30Z  INFO   project   Job card by client key rafiki: S2RetestReal now requires 25 fps · HD · long-GOP
```
The project log has `Requirements changed from 25 fps · HD · intra to 25 fps · HD · long-GOP by client key rafiki; later ingests are checked against them, old mags are not rewritten`. **PASS.**

## 3. Log line consistency
One CLI change, then one TUI change (`j`, `e`, GOP set to long-GOP) on S2RetestReal:

```
$ magvault jobcard S2RetestReal --require-gop intra
S2RetestReal now requires 25 fps · HD · intra
```
TUI answer: `S2RetestReal now requires 25 fps · HD · long-GOP`.

Client log, same format:
```
2026-12-02T21:44:52Z  INFO   project   Job card of S2RetestReal: S2RetestReal now requires 25 fps · HD · intra
2026-12-02T21:46:17Z  INFO   project   Job card of S2RetestReal: S2RetestReal now requires 25 fps · HD · long-GOP
```
Server log (both `Job card by client key rafiki: …`): `21:44:52Z` intra, `21:46:16Z` long-GOP. **PASS.**

(The TUI pty run ended with `program did not exit` after the change had already been applied and logged. The card was confirmed afterwards.)

## State
- **`producer_keys: rafiki` is left in place** at the end of `/home/magvault/config/magvault.conf`.
- S2RetestReal now requires **25 fps · HD · long-GOP**.
- Leftovers: elever backup + snapshot as above; rafiki `~/mvclient-bin/old-20261202-pre6bf6b2f/` and `~/mvtest-20261202/s3fix/`.
- Not touched: zmag, OS disks, the recovery partition, real cards. No media through the box.
