# Captures and evidence: programs with read access, serval, 2be32cc, 2026-12-23

Report: [../../phase8a-readers-serval-2be32cc-20261223.md](../../phase8a-readers-serval-2be32cc-20261223.md).

## Screen captures (`cap/`, text from `tmux capture-pane -p`; `.ans` with colours)

| Screen | State | Size | File |
|---|---|---|---|
| Admin, Settings, Apps popup | empty; after Esc | both | `cap-a02-2-popup-empty-*`, `cap-a02-2-popup-esc-*` |
| Admin, Settings | Enter on a root, typing, Esc | both | `cap-a02-3-typing-*`, `cap-a02-3-esc-*` |
| Client (claude_vm), Settings | opened, typing, Esc | both | `cap-a02-3-client-*` |
| Admin, Library | key line; `z` popup | both; 150x42 | `cap-a02-4-library-*`, `cap-a02-4-z-popup-150x42.txt` |
| Apps popup | the account; the names question; the password; Esc | 150x42 (account both) | `cap-a03-1-*` |
| Apps popup | password dots; done | 150x42 | `cap-a03-2-*` |
| Apps popup | the list, with colours | 150x42 | `cap-a03-3-list-150x42.ans` |
| Apps popup | `s` password; wrong password refused | 150x42 | `cap-a04-1-*` |
| Producer, Settings `s` | refused | both | `cap-a04-3-producer-s-*` |
| Apps popup | amber line about bins (`.ans` with colours); mended | both | `cap-a07-1-*` |
| CLI | `readers add mvtestlib --people` | – | `cap-a07-2-cli.txt` |
| Apps popup | `p` password; names taken away; names back | 150x42 | `cap-a07-3-*`, `cap-a07-4-done-150x42.txt` |
| Apps popup | two programs | both | `cap-a08-two-programs-*` |
| Apps popup | names question, password dots, helper refusal | 120x36 | `cap-a08-people-q-*`, `cap-a08-password-dots-*`, `cap-a08-refused-*` |
| Settings, F1 | help names `a` | both | `cap-a08-f1-*` |
| Apps popup | remove question; kept; remove password; removed | both / 150x42 | `cap-a09-1-*` |
| CLI | remove; the second remove refused | – | `cap-a09-1-cli-remove*.txt` |

The actions were sent to the 150x42 TUI only, so none ran twice.

## Evidence (`ev/`)

| Step | File |
|---|---|
| Before A00: sudo, sudoers.d, the two accounts | `pre-a00.txt` |
| A00 backup, start state, sshd, log, journal, dmesg | `a00.txt` |
| A00.3, A00.4 folders, getfacl, mounts | `a00-3.txt` |
| A00.5 every entry below `mags/` | `a00-5.txt` |
| A02.1 build, install, restart | `a02-build.txt`, `a02-1.txt` |
| A02.2, A02.5 | `a02-2.txt`, `a02-5.txt` |
| A03.1 cancelled add, and the state after | `a03-1.txt`, `a03-1-state.txt` |
| A03.2 the setup | `a03-2.txt` |
| A03.4 entries per folder, against A00 | `a03-4-state.txt`, `a03-4-diff.txt`, `a03-4-perfolder.txt` |
| A03.5 files below `mags/` | `a03-5.txt`, `a03-5-compare.txt`, `a03-5-acl-example.txt` |
| A03.6 serve and the clients | `a03-6.txt` |
| A04.1–.4 refusals | `a04-1.txt` … `a04-4.txt` |
| A05 reads, counts, closed, refused writes, others | `a05.txt` |
| A06.1 ingest and sync; the watch | `a06-1-ingest.txt`, `a06-1-watch.txt` |
| A06.2 proxies | `a06-2.txt` |
| A06.3 export `P8a-Readers` | `a06-3.txt` |
| A06.5 restart; reads again | `a06-5.txt`, `a06-5-reads.txt` |
| A07.1 the entry taken away, and mended | `a07-1-before.txt`, `a07-1-after.txt` |
| A07.2–.4 `mvtestlib`, `p` twice | `a07-2.txt`, `a07-3.txt`, `a07-4.txt` |
| A09.2 new processes | `a09-2.txt` |
| A09.3 userdel | `a09-3.txt` |
| A09.4 end state, folders (equal to `a03-4-state.txt`), dmesg | `a09-4.txt`, `a09-4-folders.txt`, `a09-4-dmesg.txt` |

## Scripts (`scripts/`, as `.txt`)

Every script run on serval came from claude_vm, through `ssh serval sudo -n bash -s < script`, or was copied to `/tmp` and deleted after. `st.sh` holds the tmux helpers on claude_vm. The password never passes through any of them: it went from a tmux buffer into the TUI or the prompt with `tmux paste-buffer`.

Paths in claude_vm's scratch folder are written `<scratch>`.
