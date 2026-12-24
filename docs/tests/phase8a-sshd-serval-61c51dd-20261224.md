# Hardware test: reader keys through serval's own sshd, and the cold-mag fixes

**Status: PASS with findings.** 38 steps: 38 PASS, 0 FAIL, 0 SKIPPED. 19 findings, none blocking. One "Stop at once if" came up in the first run of S03.4: a new login as `serval` failed, because sshd's PerSourcePenalties had locked out claude_vm's address after the wrong-key logins that step makes on purpose. The cause was sshd's own rule, not Magvault. The block was taken out and put back, the plan was changed (pacing), and S03.4 was run again and passed (see "The S03.4 stop"). **The block is still in place in serval's sshd** at the end.

- **Commit under test:** `61c51dd769e5d85c3fec74bb7cdfc0ef14a261d8`, the head of `main` on 24 December 2026 ("Reader keys go into serval's own sshd, with the next hardware test"). It includes `f9c2ca5` and `34bbdc7`. **Before:** `b1b6f1a`.
- **Plan:** `docs/tests/plans/phase8a-sshd-serval-20261224.md`, with the owner's three changes after the stop (below).
- **Server:** serval. **Client and "other machine":** claude_vm (the tester, a Claude bot that ran and checked every step itself).
- **When:** 2026-12-24, 12:57 to 14:35 UTC. One SSH session to serval was opened at 12:57:16, before anything else, and stayed open to the end.
- **Evidence:** `docs/tests/assets/phase8a-sshd-serval-61c51dd-20261224/` with `ev/` (command output and log lines, one file per step), `cap/` (screens, with `cap/index.md`) and `scripts/` (the scripts the steps used). Paths: the scratch folder is `<scratch>`, its copy folder `<scratch-out>`, the key folder `<keys>`, the client's folder on claude_vm `<client-dir>`, the tester's home `<home>`. Public key bodies are written `<public key>`. Addresses: serval is `<serval>`, claude_vm `<claude_vm>`, a third host `<another host>`.

## Rules

Kept:
- **/etc/ssh and ssh.service were only read.** No file in `/etc/ssh` was changed and no `systemctl` was run on ssh by the tester. The block `/etc/ssh/sshd_config.d/61-magvault-reader-keys.conf` was prepared by Courage, and taken out (13:42 UTC) and put back (13:44 UTC) by Courage after the S03.4 stop, the same four lines; ssh was reloaded by Courage (MainPID 2278), not restarted. Its sha256 is `2554d06af9db3316f98c962dac475cdc8c10b378e22ce825d8bd618bc36e3312` at S00 and at the end.
- **No `zpool` command at all**, not even a read. Pool names and health came from `magvault zmags`. No zfs command that writes: `p002.sh` reads `zfs get quota` and `zfs list -t snapshot` only.
- The password went only into Magvault's popup and its own hidden sudo prompt, by `tmux paste-buffer` from the buffer `mvpw`. It never went into a file, a log, a command line, a capture or this report. Buffers were listed only with `-F '#{buffer_name} #{buffer_size}'`. There was no wrong password.
- Only what the plan lists under "Allowed" was done on serval: Magvault's own actions; stopping and starting serve (S03.6); renames and card changes below `/srv/magvault` on test mags only (Mag27, Mag28, Mag29); zmag-02 through Magvault only (copy, eject, import); one loop zmag (two sparse 3 GB files in `/home/serval/mvloops/`, `losetup`, `/etc/magvault/allow-loop-devices`; `/home` had 14 GB free), all three gone in S06.1; as `mvtestask`, one `chmod` of its own inbox (S04.5).
- No change to the database by hand.
- Test keys were in a 0700 folder on claude_vm (not in `/tmp`) and were deleted in S06.5. No private key is in this report or a capture.
- Nothing under "Not touched" changed: the S00.3 sha256s, the snapshots, the accounts, the quotas and `magvault.conf` are the same at the end (S06.4).
- No code changes. Nothing was committed to `main`.
- The ZFS snapshot `db@pre-<commit>` of testing-guidelines §10 was **not** taken: no zfs write is allowed. The `sqlite3 .backup` stands in for it.

Slips (no harm, put right):
- S03.4, first run: the wrong-key logins were made seconds apart, which set off sshd's penalty (below).
- S00: a `wc -l` of the log ran without sudo on the redirect, so the line count failed and the whole log was printed to the evidence; the script was mended (`scripts/f01.sh`) and the log read from 13:07.
- S01: an `ls -la $(which magvault)` listed the working folder, because the client is not on PATH; that output was taken out of the evidence.
- S04.1: a `[ -d .magvault ]` without sudo gave wrong answers; it was done again with `sudo test`. `verify.py` was first given the wrong root (all files "missing"); done again with the mag's own folder: 12/12.
- S04.7: the first WARN count included 400 lines of the earlier run for the same mag name; counted again from 14:07: 20.

## The S03.4 stop

The first run of S03.4 stopped at **13:13:37 UTC** on the plan's first "Stop at once if": a new login as `serval` from claude_vm failed with `Connection closed by <serval> port 22`.

- 13:13:27–28: the step's refusals (cuda as `magvaultclient`, `serval` and `magvault`; claude_vm's key as `magvaultreader`) were four failed authentications from claude_vm's address within one second.
- 13:13:28, sshd's journal (read through the open session): `srclimit_penalise: <claude_vm>/32: activating ipv4 penalty of 19 seconds for penalty: failed authentication`. serval's sshd has `PerSourcePenalties crash:90 authfail:5 noauth:1 grace-exceeded:10 refuseconnection:10 max:600 min:15`.
- The last two tries of the step and the `serval` login at 13:13:37 were dropped by that penalty. The open session stayed open; ssh.service was active; nothing was changed.
- 13:14:11: a new `serval` login worked again.
- The tester stopped and reported. The block was taken out at 13:42 and put back at 13:44 UTC by Courage (same file, `sshd -t` silent, ssh reloaded, MainPID 2278).

The owner then changed the plan: (1) at least 30 seconds between wrong-key or unknown-key logins, and 30 seconds after the last failed login before any login that should work; (2) if a `serval` login fails, check `journalctl -u ssh` for `penalty: failed authentication` first, wait 30 s and try again, and take the block out only if there is no penalty line or it fails again; (3) record the stop here. S03.4 was run again from the start with that pacing (35 s) and passed; no penalty line was logged. Evidence: `ev/STOP-s03-4.txt`, `ev/s03-4-serval-check.txt`, `ev/s03-4-stop-state.txt`, `ev/s03-4-resume-state.txt`, `ev/s03-4.txt`.

## Preconditions (S00)

All there, checked before S00.1: the block in `61-magvault-reader-keys.conf` (the SOP's four lines word for word); `/root/mvtest-sshd-before/` (`magvaultclient.txt`, `magvaultreader.txt`, `root.txt`, `serval.txt`, `ssh/`); the account `mvtestask` (995/981, `/usr/sbin/nologin`, home `/`, no group but its own); the buffer `mvpw` (8 bytes). `mvtestread` and `mvtestother` are gone. `mvtest-sshd` is inactive and nothing listens on 7022 (`ev/s00-0-ready.txt`).

## Results

| step | what | result | evidence |
|---|---|---|---|
| S00.1 | backup into `/home/magvault/backup-20261224-pre61c51dd/`; integrity ok, schema 12 | PASS | ev/s00-1.txt |
| S00.2 | state and file list: build b1b6f1a, 34 mags warm, zmag-02 ONLINE (10 copies), 4 client keys, no readers, status ok | PASS | ev/s00-2.txt, ev/s00-2-files.txt |
| S00.3 | sha256s of the files not to be touched (below) | PASS | ev/s00-2.txt |
| S00.4 | `sshd -T` for serval, root, magvaultclient the same as before; magvaultreader differs only in the three `authorizedkeys*` lines; ssh active; nothing on 7022 | PASS | ev/s00-4.txt |
| S01 | build (6m39s) and install; serve restarted 13:07:15; 0 WARN/ERROR; health ok; the client on claude_vm the same binary | PASS | ev/s01-*.txt |
| S02.1 | three new `serval` logins: 0.755, 0.725, 0.725 s; every `serval` login of the day accepted | PASS | ev/s02-1.txt, ev/s02-1-journal.txt |
| S02.2 | upload of N1 (Mag29) committed 13:08:59; the client's Library lists 35 mags | PASS | ev/s02-2.txt |
| S02.3 | key `early` before any reader: `authorized-keys` gives none ("magvaultreader has no read access"); login refused; revoked | PASS | ev/s02-3.txt |
| S03.1 | `m` with the password; cuda made in the Key module, "may ask for cold mags" ticked with Space | PASS | cap/cap-s03-1-* |
| S03.2 | the SOP's commands: `folders`, the catalogue, a mag (12/12 against `files.sha256`) | PASS | ev/s03-2.txt |
| S03.3 | refusals: shell, pty, id, sftp, scp, upload, `--remove-source-files`, `..`, a folder not given, -L/-D/-R, password login; each logged under `reader` | PASS | ev/s03-3.txt |
| S03.4 | the kinds don't mix (run 2, paced; run 1 stopped, above) | PASS | ev/s03-4.txt |
| S03.5 | cuda and cuda2 copy at once (12/12 each) while an upload (Mag30) commits | PASS | ev/s03-5.txt |
| S03.6 | serve stopped: reader keys still copy (12/12), `serval` login works; serve started | PASS | ev/s03-6.txt |
| S03.7 | revoke cuda: refused; add again: works at once; sshd untouched | PASS | ev/s03-7.txt |
| S03.8 | `readers remove magvaultreader` (the question names cuda2 and cuda): both refused; `readers add`: cuda works | PASS | ev/s03-8.txt |
| S03.9 | loginctl and the journal during and after a copy | PASS | ev/s03-9.txt |
| S04.1 | loop zmag L (zmag-05); W1 (no `.magvault`) and W2 (card changed); both copied to zmag-02 and L, then cold | PASS | ev/s04-1*.txt, cap/cap-s04-1-* |
| S04.2 | the answer names every zmag: "comes back once zmag-02 or zmag-05 is docked"; `zmags pulls` and the Dashboard too | PASS | ev/s04-2.txt, cap/cap-s04-2-* |
| S04.3 | the `u` texts, `exports show`, the `zmags` columns | PASS | ev/s04-3.txt, cap/cap-s04-3-u-* |
| S04.4 | import: W1's card not rewritten (byte-identical to both zmags), W2 keeps its backup card; event `mag-pulled` names who asked | PASS | ev/s04-4.txt |
| S04.5 | closed inbox: health and Settings, `a` say so; `s` mends it; the next request is answered | PASS | ev/s04-5.txt, cap/cap-s04-5-* |
| S04.6 | refusals: a line break in the reason, rsync `-s`, `--remove-source-files` | PASS | ev/s04-6.txt |
| S04.7 | 200 requests: 200 answers; 20 WARN lines, then "more of them are not logged" | PASS | ev/s04-7.txt |
| S04.8 | a cancelled pull: `x` asks, the export is "failed … add it again to retry"; empty `u` has no `x` | PASS | ev/s04-8.txt, cap/cap-s04-8-* |
| S04.9 | `e` on a hot & cold mag: "refused: … is not online on the server (hot & cold)" | PASS | ev/s04-9.txt, cap/cap-s04-9-* |
| S05.1 | Key module: header, form, F1, a label taken by a program refused | PASS | cap/cap-s05-1-* |
| S05.2 | Settings, `a`: long warning clear of the border, F1, `x` for a program that may ask; Settings' F1 | PASS | ev/s05-2.txt, cap/cap-s05-2-* |
| S05.3 | Dashboard with three long requests; its F1 | PASS | ev/s05-3*.txt, cap/cap-s05-3-* |
| S05.4 | `u`: list, question, empty, F1; the Zmag manager's key line | PASS | ev/s05-4.txt, cap/cap-s05-4-* |
| S05.5 | Library "missing" clear of the border; renamed back, warm, reconcile ok | PASS | ev/s05-5.txt, cap/cap-s05-5-* |
| S05.6 | the two SOPs against what happened | PASS | ev/s05-6.txt |
| S06.1 | every mag online (36 warm); L ejected and forgotten; loops detached after checking each file; mvloops and allow-loop-devices gone; zmag-02 ONLINE; health ok | PASS | ev/s06-1*.txt |
| S06.2 | cuda and cuda2 revoked; `readers remove` mvtestask and magvaultreader; nothing of theirs in `inbox/` and `answers/` | PASS | ev/s06-2.txt |
| S06.3 | the block stays; a last `serval` login and a last upload (Mag31) | PASS | ev/s06-3*.txt |
| S06.4 | as S00.2/S00.3; `reconcile --all --verify-hashes` 37 ok; S00.3 files the same | PASS | ev/s06-4*.txt |
| S06.5 | key folder, copy folder and card loop deleted on claude_vm; the password buffer deleted after the searches of this report | PASS | (below) |
| S06.6 | this report | PASS | — |

## Evidence by step

**S00.1.** `sqlite3 .backup` with integrity ok and schema 12, plus the old binaries (magvault `5e3f5bca…`, helper `eb5be7c9…`), the config and `/etc/magvault`. Database copy sha256 `64338657041653dff8e550e701007d9c5c9f53db6ca389df266a2532de9b662c`.

**S00.4.** `sshd -T -C user=…` for `serval`, `root` and `magvaultclient` is line for line the same as in `/root/mvtest-sshd-before/`. For `magvaultreader` the only lines that differ are `authorizedkeyscommand /usr/local/bin/magvault --config /home/magvault/config authorized-keys %u`, `authorizedkeyscommanduser magvault` and `authorizedkeysfile none`.

**S01.** magvault `e27f20f22bb8b8bc11e591b9e90811db40b0ee96d8d8d7acf16318f9a5087e16` in the build, in `/usr/local/bin`, as `/proc/<serve>/exe` and as the client on claude_vm (root:root 0755). Helper `1e400b2d0500dba068335165ac0c67a4a35bc1e05926dd87a6ff764b47c6382e`. `magvault --version`: `0.1.0 (61c51dd)`.

**S02.1.** No timing from before the block was there to compare with, and sshd at this log level writes no `Connection from` lines (finding 19). The three logins took 0.73–0.76 s and all 239 `serval` logins of the day in the journal were accepted.

**S02.3.** `authorized-keys magvaultreader` printed no key and, on stderr, `magvaultreader has no read access; no reader key is given`. The login: `Permission denied (publickey,password)`.

**S03.1.** The `m` popup: "All reader keys log in as magvaultreader, which exists and gets its access back"; then the hidden password prompt. In the Key module's form, Down reaches "may ask for cold mags", the key line then has "Space tick" and F1, and Space ticks it. The list: `cuda  catalogue, mags · may ask`.

**S03.2.** `folders` lists catalogue and mags and `pulls: yes`. The catalogue copied; Mag26 (`92a166ae`) copied and checked 12/12 against `files.sha256`.

**S03.3.** No pty: `PTY allocation request failed`; with `-T`: `this key only runs the Magvault gate`. `id`, sftp, scp, `scp -O`, an rsync upload: `command refused by the Magvault gate: this key only copies from the server, with rsync`. `--remove-source-files`: rrsync refuses it; the log says `refused by rrsync, an option it does not allow`. `mags/../db/`: `no .. in a path`. `proxies/`: `proxies/ is not in what this key may read (catalogue/, mags/)`. `-L` and `-D`: `administratively prohibited`; `-R`: `remote port forwarding failed`. Password login: Permission denied (`magvaultreader`'s password is locked: `passwd -S` gives `L`). Every refusal is a WARN under `reader` with the command. Note: `50-cloud-init.conf` has `PasswordAuthentication yes` (finding 5).

**S03.4 (run 2).** 35 s apart: cuda as `magvaultclient`, `serval` and `magvault`; claude_vm's client key as `magvaultreader`; the key `stranger` as `magvaultreader`: each `Permission denied`. No penalty line in the journal. Controls, each after 35 s: a `serval` login works; the client key reaches `magvaultclient`'s gate (and is refused `status` there, as it should); cuda's `folders` works.

**S03.5.** cuda copied `c199496f` (FS7) and cuda2 `31133ffc` at the same time, 13:51:55–13:53:35, 12/12 each; the upload (Mag30, `84546798`) was committed at 13:52:34 while they ran.

**S03.6.** serve stopped at 13:53:56. cuda's `folders` and a copy of W1 still worked (12/12); a `serval` login worked; serve was started again.

**S03.7–S03.8.** Revoke, `readers remove`: refused at the next login, without a change to sshd (files and MainPID the same). Add again: works at once.

**S03.9.** During a copy, `loginctl` shows a session for `magvaultreader` (uid 999) with a `systemd --user`, and `/run/user/999` exists. 60 s after the copy there is no session and no `/run/user/999`. The journal lines of the client account look as they did in the earlier run. No `session closed` line for `magvaultreader` was found by the grep (finding 6).

**S04.1.** `/home` had 14 GB free. `zl1.img` and `zl2.img` attached as loop5 and loop6; `zmags drives` listed only those two; zmag-05 made from them. W1 = Mag27 (`1e450d2f`, no `.magvault`), W2 = Mag28 (`ac9c5c3b`). The Library is read-only for clips, so W2's card was changed with `magvault logging set <W2> PRIVATE/AVCHD/BDMV/STREAM/00000.MTS 'technical_note=S04.1 card change'` (finding 18); W2 then has `.magvault/magcard.20261224-140006.backup`. Both were copied to zmag-02 and zmag-05 (complete; the zmag copy has W2's `.magvault`), then evicted, purged and cleared: cold.

**S04.2.** Both zmags ejected. `readers add mvtestask`, then `c` in Settings, `a` with the password (inbox 2770 `mvtestask:magvault`, answers 2750 `magvault:mvtestask`). mvtestask asked for W1: `status: ok`, "comes back once zmag-02 or zmag-05 is docked". The export S04-Exp was made with W1. `zmags pulls` and the Dashboard say "dock zmag-02 or zmag-05". The log line `cold pull of …: dock zmag-02` names one zmag only (finding 7).

**S04.3.** `u`: "1 mag(s) asked back from a zmag, by 2 requests"; "since" is `2026-12-24 14:02`; the program's line `ends 2026-12-31 14:02 · <reason>`. `exports show S04-Exp` names the folder and says "its zmag must be docked (`magvault zmags pulls` … names it)", with the state "pulling cold" before any zmag is docked (finding 8). The `zmags` columns stay in line.

**S04.4.** cuda's `pull <W2>`: ok. `zmags import` at 14:03:23; both mags back and verified by 14:03:43. W1 still has no `.magvault`, and its `magcard.txt` is byte-identical to both zmag copies (sha `ebb1e462…`); W2's card is as on the zmags (`5e78be97…`) and its backup card is the same (`2e12c33e…`). `reconcile` ok. Event 164 `mag-pulled`: `asked_by: program mvtestask, export S04-Exp`. S04-Exp done. W2's `.magvault` came back 750/640; it was 700/644 (finding 9).

**S04.5.** As mvtestask, `chmod 0750` of its inbox at 14:04:21. By 14:05:17 the health file said `inbox of mvtestask closed to serve`; `magvault readers` has a WARNING ending "`magvault readers setup` mends it", and Settings, `a` shows it, clear of the border at both sizes. `s` with the password put back 2770; a new request was answered; health ok. Nothing was logged when the inbox closed, and the log line of `s` does not say it opened the inbox again (finding 10). The TUI names the CLI command, not `s` (finding 11).

**S04.6.** A line break in the reason: `the reason contains a control character (newline, tab, …)`, rc 3, logged, nothing asked. rsync `-s`: `rsync's -s (--secluded-args) is not taken; leave it out`. `--remove-source-files`: rrsync refused it.

**S04.7.** 200 requests for a mag that does not exist: 200 answers; 20 WARN lines, then `program mvtestask: 20 refusals in a minute: more of them are not logged`. How many were not logged is not said (finding 12).

**S04.8.** W1 evicted and cleared again; zmags ejected; export S04-Cxl with W1. In `u`, `x` on its row asks "Cancel the pull of … for the export S04-Cxl?"; `y`. The export shows "failed cold … its cold pull was cancelled; add it again to retry" (WARN, no ERROR). The empty `u` has no `x` on its key line. Just after the eject the log had `WARN zmags not read: /usr/sbin/zfs failed (exit 1): cannot open 'zmag-05': dataset does not exist`, and the TUI briefly said "serve looks for its zmag" (finding 13).

**S04.9.** W2 selected in one TUI, evicted from the command line; `e` in that TUI: `refused: …0501_Lake-Natron_VG20_video_ac9c5c3b… is not online on the server (hot & cold); only an online mag is evicted`.

**S05.1.** The list's header is "clients", with "programs on other machines, and what they read" under it, then `cuda2` and `cuda … · may ask`. The form: Down reaches "may ask for cold mags", the key line has "Space tick", and F1 works and names asking, at both sizes. A key labelled `mvtestask`: "refused: mvtestask is a program on this server that asks for mags; choose another label", in place of "sent to serve", wrapped whole at both sizes.

**S05.2.** The people warning (cuda2 had `catalogue-people` for a moment) is clear of the border at both sizes. The popup's F1 has c, x, m and s; it says "which zmag to dock", singular (finding 16). `x` on mvtestask: "Take read access from mvtestask? its right to ask for cold mags goes too; what it asked for stays asked"; `n` kept it. Settings' own F1 has magvault.conf, `p` and `c`.

**S05.3.** Three requests for W1 (mvtestask, cuda and the export `S05-Exp-with-a-long-name-for-the-dashboard`). A wrapped row goes on under its own text at both sizes. The Dashboard's F1 has "Cold pulls: mags asked back from a zmag…". At 120x36 the first row touches the right border (`dock zmag-02│`, finding 15).

**S05.4.** The Zmag manager's strip: "Cold pulls … · and 2 more · u lists them"; its key line at 150x42 `Tab · ↑↓ · ←→ zmag · …`, at 120x36 `Tab ↑↓ ←→ · c copy … F1 · Esc` (Tab is kept). `u`: "1 mag(s) asked back from a zmag, by 3 requests". The export's long name runs into the next column, `…-for-the-dashboarddock zmag-02 or zmag-05`, and at 120x36 that row and its reason are cut with "…" (finding 17). `x` on cuda's row: "Cancel the pull of ServalTest_VG20_Mag27 asked by reader key cuda?" / "y cancel it · n / Esc it stays"; `n` kept all three. F1 is wrapped once with the border whole at both sizes. `zmags import` at 14:16:40; W1 "pulled back from zmag-05 and verified; online" at 14:16:50, event 169 `mag-pulled`; the export done. The empty `u`: "none: no mag is asked for", key line `r read again · F1 · Esc back` (no `x`); the old status line "the request stays; nothing was sent" is still shown under it (finding 14). W2 was then put back with `zmags unevict` ("online again (it was still on the server)").

**S05.5.** Mag29's folder renamed to `mags/.mvtest-<folder>` at 14:17:55 (sudo mv, test mag only). The Library shows `Mag29 missing` in the list, `state missing` in Details and `missing 1` in the footer, clear of the border at both sizes. Renamed back at 14:19:17: warm; `reconcile` ok; no WARN.

**S05.6.** Both SOPs were read against what the steps did (`ev/s05-6.txt`). `read-access.md` matches what happened, but for findings 11 and 12. `reader-keys.md` matches for set-up, the block (word for word), giving, copying, revoking and the refusals, but has findings 2–6.

**S06.1.** 36 mags warm, no pull open. `zmags eject zmag-05`, `zmags forget zmag-05` ("its 2 copy(ies) no longer count"). loop5 → `/home/serval/mvloops/zl1.img`, loop6 → `zl2.img`, each checked and then `losetup -d`. The two files and the folder deleted, `/etc/magvault/allow-loop-devices` deleted; `zmags drives`: "no raw, unused drives". zmag-02 ONLINE (12 copies: W1 and W2 added). Health ok.

**S06.2.** `keys revoke cuda`, `keys revoke cuda2`; `readers remove mvtestask` ("no read access any more, from its next start"); `readers remove magvaultreader` ("no reader key can log in any more"). `readers`: "no program has read access". `inbox/mvtestask` and `answers/mvtestask` are gone; `inbox/.reader-keys` (2770 `magvaultreader:magvault`, empty) was there at S00 already. `authorized-keys magvaultreader` gives no key. No failed login was tried here (S03.7 and S03.8 showed it).

**S06.3.** The block stays: sha `2554d06a…`, `sshd -T` for `magvaultreader` as at S00, ssh active with MainPID 2278. A new `serval` login at 14:23:01 worked. The last upload (N1 with `--force`) was committed at 14:23:23 as Mag31 (`b0019b97`); the client lists 37 mags.

**S06.4.** The S00.3 sha256s, the snapshots (names and userrefs), the accounts, the quotas, `magvault.conf`, `/etc/magvault`, no loops and S00.4 are the same as at S00. Every mag of S00 is there; new are Mag29–31 and the exports S04-Exp, S04-Cxl (failed; its `.exporting-S04-Cxl` stays in `bins/`) and S05-Exp…. Outside the test mags no file changed. `reconcile --all --verify-hashes`: 37 ok, rc 0.

**S06.5.** On claude_vm: `<keys>` (early, cuda, cuda2, stranger) and `<scratch-out>` deleted; the card image's loop unmounted and detached; the TUIs closed. The buffer `mvpw` was deleted and its tmux server killed after the searches of this report; the open session to serval was closed last.

## Screen review (§11)

Both sizes, 150x42 and 120x36, for every screen in `cap/`. Clear of the border, and wrapped where long: the Key module form and its F1 (S05.1), the "refused: … choose another label" line (S05.1), the people and closed-inbox warnings in Settings, `a` (S04.5, S05.2), the popup's F1 and Settings' F1 (S05.2), the Dashboard's wrapped rows and its F1 (S04.3, S05.3), the `u` question and F1 (S05.4), "missing" in the Library (S05.5), the Zmag manager's key lines (S05.4). Not right: the Dashboard row that touches the border at 120x36 (finding 15), the long export name in `u` and in `magvault exports` (finding 17), and the status line that stays on the empty `u` (finding 14).

## Findings

1. **sshd locks out the whole machine after a few failed logins.** serval's `PerSourcePenalties` (authfail:5, min:15) gave claude_vm's address a 19 s penalty after four failed key logins in one second, and the admin's own `serval` login from the same machine was dropped (the S03.4 stop). A program on another machine that keeps trying a revoked or wrong key will shut that machine's other logins out too, client uploads included. *Fix:* say it in `reader-keys.md` under "When something is wrong" (what the program sees, the journal line, wait and try less often), and in the plans' pacing rule; whether to change sshd is the owner's choice.
2. **`reader-keys.md` says "Not tested on serval yet".** *Fix:* the status line: tested on serval at 61c51dd (this report).
3. **`reader-keys.md` says nothing of asking for cold mags.** Not the tick "may ask for cold mags" in the form, not `--pulls yes`, not `pulls: yes` in `folders`, not `ssh magvaultreader@server pull <mag>` (cuda used it in S04.4). `read-access.md` covers only programs on the server. *Fix:* a section "Let a key ask for cold mags", with the answer and the 7 days.
4. **`reader-keys.md`: "This account is currently not available" after `readers remove`.** The program sees `Permission denied (publickey,password)` (S03.8, S06.2): the key command gives no key, so sshd never gets to the shell. *Fix:* correct the line.
5. **`reader-keys.md`: `Permission denied (publickey)`.** On serval it is `(publickey,password)`, because `50-cloud-init.conf` has `PasswordAuthentication yes`. `magvaultreader`'s password is locked, so nothing opens. *Fix:* write the message as either; note that the account's locked password is what keeps a password login out.
6. **`reader-keys.md` does not say that each reader login opens a session.** With `UsePAM`, each login makes a logind session and a `systemd --user` for `magvaultreader` (S03.9), gone 60 s after; no `session closed` line was seen for it. Harmless, but an admin sees it in `loginctl`. *Fix:* one line in the SOP.
7. **The log line of a cold pull names one zmag.** `cold pull of …: dock zmag-02`, while the answer, `zmags pulls` and the Dashboard say "zmag-02 or zmag-05". *Fix:* name every zmag in the log line too.
8. **`exports show` says "pulling cold" before any zmag is docked** and points to `magvault zmags pulls` instead of naming the zmags. *Fix:* "waits for zmag-02 or zmag-05", as `zmags pulls` says.
9. **A cold pull changes the modes of `.magvault`.** W2's came back 750/640; it was 700/644. Still closed to readers (ACL `magvault-readers ---`). *Fix:* keep the modes the mag had, or say in the docs which modes a pulled mag gets.
10. **The closing of a program's inbox is not logged, nor its mending.** The health file and the TUI show it, but the log has nothing when it closes, and the line of `s` ("Set the readers' access") does not say it opened the inbox again. *Fix:* one WARN when serve first finds it closed, one INFO when `s` mends it.
11. **The TUI's warning for a closed inbox names `magvault readers setup`, not `s`.** `read-access.md` says `s` there. *Fix:* in the TUI, "press s".
12. **"20 refusals in a minute: more of them are not logged" gives no count.** *Fix:* at the end of the minute, log how many were left out.
13. **A WARN just after an eject.** `zmags not read: /usr/sbin/zfs failed (exit 1): cannot open 'zmag-05': dataset does not exist` at 14:09:15, seconds after `zmags eject`, and the TUI briefly said "serve looks for its zmag". A race between the eject and serve's next read. *Fix:* treat a zmag that was just ejected as gone, with no WARN.
14. **The empty `u` keeps the last status line** ("the request stays; nothing was sent") after the list emptied by an import. *Fix:* clear the status line when the list is read again.
15. **At 120x36 the Dashboard's first cold-pull row touches the right border** (`dock zmag-02│`). *Fix:* keep one column free, as the other rows do.
16. **The popup's F1 in Settings, `a` says "which zmag to dock", singular.** *Fix:* "which zmags (any one of them)".
17. **A long export name runs into the next column.** In `u`, `S05-Exp-with-a-long-name-for-the-dashboard` runs into "dock zmag-02 or zmag-05" with no gap, and at 120x36 the row and the reason are cut. `magvault exports` does the same with the project column (`…-for-the-dashboardServalTest`). *Fix:* cut the name with "…" and keep a gap.
18. **Plan: the card change of W2 took another route.** The Library is read-only for clips, so the card was changed with `magvault logging set … technical_note=…`. *Fix:* the plan names that command.
19. **Plan: S02.1 could not compare login times.** No timing was taken before the block went in, and sshd at this log level writes no `Connection from` lines. *Fix:* take the baseline before the block in the next such test, or drop the comparison.

## sha256s

At S00 and the same at S06.4:

| file | sha256 |
|---|---|
| /etc/ssh/sshd_config | f5f0b404… |
| /etc/ssh/sshd_config.d/50-cloud-init.conf | 6bf43c75… |
| /etc/ssh/sshd_config.d/60-magvault-keys.conf | ec77b2e5… |
| /etc/ssh/sshd_config.d/60-magvault-keys.conf.pre-20261219 | 0101a38c… |
| /etc/ssh/sshd_config.d/61-magvault-reader-keys.conf | 2554d06af9db3316f98c962dac475cdc8c10b378e22ce825d8bd618bc36e3312 |
| /etc/sudoers.d/llm_runner | e6d7ec8d… |
| /etc/sudoers.d/llm_runner_reset | 10eb9f81… |
| /etc/sudoers.d/llm_runner_setup | 054012bd… |
| /etc/sudoers.d/magvault-zmag | 31cfeeed… |
| /etc/sudoers.d/README | 5c108b32… |
| /etc/sudoers.d/serval-test-nopasswd | 3ecfdae3… |
| /etc/sudoers.d/zfs | ee024ad9… |
| /etc/multipath.conf | fa2defca… |
| /home/magvaultclient/.ssh/authorized_keys | 783f5983… |

The full values are in `ev/s00-2.txt` and `ev/s06-4.txt` ("S00.3 sha").

Binaries at 61c51dd: magvault `e27f20f22bb8b8bc11e591b9e90811db40b0ee96d8d8d7acf16318f9a5087e16`, helper `1e400b2d0500dba068335165ac0c67a4a35bc1e05926dd87a6ff764b47c6382e`. Before (b1b6f1a): magvault `5e3f5bca93bba017324bf43214719d64126d0247adb149a80506ff1b6b0ef6c9`, helper `eb5be7c9ea266cc82cbfd6f92719f485b58a17b7b66c0d5ab88868eead51b3c1`.

## Backup

`/home/magvault/backup-20261224-pre61c51dd/` on serval: the database (`sqlite3 .backup`, integrity ok, schema 12, sha256 `64338657041653dff8e550e701007d9c5c9f53db6ca389df266a2532de9b662c`), the b1b6f1a binaries, the config, `/etc/magvault` and the serve unit. The old client on claude_vm is kept as `<scratch>/s23/client-magvault-b1b6f1a.bak`.

## Searches

This report and every file under its assets folder were searched for the password (`grep -rlF -f` from the buffer, with the buffer itself never printed), for `PRIVATE KEY`, `BEGIN OPENSSH`, `b3BlbnNzaC1` and `ssh-ed25519 AAAA`, for serval's and the other hosts' addresses (`10.66.`), for the tester's paths and e-mail, and for the names in the archive's people and producers lists. Nothing was found.

## Left in place

- The block `61-magvault-reader-keys.conf` in serval's sshd: no "Stop at once" came from Magvault; the one stop was sshd's own penalty. With no reader, it lets nobody in.
- The test mags Mag29, Mag30 and Mag31 (N1 uploads) and the exports S04-Exp, S04-Cxl and S05-Exp-with-a-long-name-for-the-dashboard; the copies of W1 and W2 on zmag-02.
- The accounts `magvaultreader` (shut: no reader access, password locked) and `mvtestask` (no read access). **Courage may remove `mvtestask` now.**
