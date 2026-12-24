# Captures, reader-keys test at 2638d60 (2026-12-23)

Text captures of the TUI (tmux capture-pane), at 150x42 and 120x36 where both were taken. `.ans` files keep the colours. The private key lines of the pair screen are the only thing masked; the password prompts were captured empty, before the paste.

| Step | Capture | Files |
|---|---|---|
| R02.2 | Library with Mag18's folder renamed: the mag shows missing (summary still counts it warm) | `cap-r02-2-library-120x36.txt`, `cap-r02-2-library-150x42.txt` |
| R02.2 | Library, Mag18 selected while missing | `cap-r02-2-library-mag18-120x36.txt` |
| R02.5 | Export bins: R02-Full failed (reason not shown) | `cap-r02-5-exportbins-120x36.txt`, `cap-r02-5-exportbins-150x42.txt` |
| R02.5 | Export bins, R02-Full selected: card header says hidden: being built | `cap-r02-5-exportbins-sel-120x36.txt`, `cap-r02-5-exportbins-sel-150x42.txt` |
| R02.5 | Library: R02-Full failed | `cap-r02-5-library-150x42.txt` |
| R02.7 | Dashboard after the good run | `cap-r02-7-dash-after-150x42.ans`, `cap-r02-7-dash-after-150x42.txt` |
| R02.7 | Dashboard with magvault-snapshots.service failed: the row stays plain (FAIL) | `cap-r02-7-dash-failed-120x36.txt`, `cap-r02-7-dash-failed-150x42.ans`, `cap-r02-7-dash-failed-150x42.txt` |
| R02.7 | same, 90 s later and after a refresh | `cap-r02-7-dash-failed2-150x42.ans`, `cap-r02-7-dash-failed2-150x42.txt` |
| R02.7 | after Free all: 5 daily snapshots destroyed | `cap-r02-7-freed-150x42.txt` |
| R02.7 | snapshots popup (f): about, can be freed, per dataset | `cap-r02-7-popup-120x36.txt`, `cap-r02-7-popup-150x42.txt` |
| R02.7 | snapshots popup: the free question | `cap-r02-7-question-150x42.txt` |
| R02.7 | s: last night's snapshots are there | `cap-r02-7-s-result-150x42.txt` |
| R02.8 | Settings a a: add a program | `cap-r02-8-add-120x36.txt`, `cap-r02-8-add-150x42.txt` |
| R02.8 | F1 line about f (snapshots) | `cap-r02-8-f1-120x36.txt`, `cap-r02-8-f1-150x42.txt` |
| R02.8 | Settings a: apps with read access | `cap-r02-8-readers-120x36.txt`, `cap-r02-8-readers-150x42.txt` |
| R02.8 | Settings a a root: refused before the names question | `cap-r02-8-root-120x36.txt`, `cap-r02-8-root-150x42.txt` |
| R03.1 | Key module before the account: reader keys cannot log in | `cap-r03-1-keys-120x36.txt`, `cap-r03-1-keys-150x42.txt` |
| R03.1 | Settings a before the account | `cap-r03-1-settings-a-120x36.txt`, `cap-r03-1-settings-a-150x42.txt` |
| R03.2 | Esc at the password: nothing was run | `cap-r03-2-esc-120x36.txt`, `cap-r03-2-esc-150x42.txt` |
| R03.2 | Settings a m: the names-of-people question | `cap-r03-2-m-120x36.txt`, `cap-r03-2-m-150x42.txt` |
| R03.2 | the hidden password prompt, empty | `cap-r03-2-pw-120x36.txt`, `cap-r03-2-pw-150x42.txt` |
| R03.2 | account magvaultreader made | `cap-r03-2-result-150x42.txt` |
| R03.4 | m again: asks everything again | `cap-r03-4-m-150x42.txt` |
| R03.4 | m again: nothing made twice | `cap-r03-4-result-150x42.txt` |
| R04.1 | the form filled in for cuda | `cap-r04-1-form-filled-120x36.txt`, `cap-r04-1-form-filled-150x42.txt` |
| R04.1 | the reader-key form, new | `cap-r04-1-form-new-120x36.txt`, `cap-r04-1-form-new-150x42.txt` |
| R04.1 | the list with client keys and programs on other machines | `cap-r04-1-list-120x36.txt`, `cap-r04-1-list-150x42.txt` |
| R04.1 | cuda selected | `cap-r04-1-selected-120x36.txt`, `cap-r04-1-selected-150x42.txt` |
| R04.1 | Key module m: the form, first field | `cap-r04-1-tab1-120x36.txt`, `cap-r04-1-tab1-150x42.txt` |
| R04.4 | Esc on the pair: discarded and revoked | `cap-r04-4-esc-150x42.txt` |
| R04.4 | a pair made for a reader key (private key lines replaced by placeholders) | `cap-r04-4-pair-150x42.txt` |
| R05.5 | lib selected; the note about the names of people | `cap-r05-5-keys-lib-120x36.txt`, `cap-r05-5-keys-lib-150x42.txt` |
| R05.5 | Settings a p: names of people yes | `cap-r05-5-p-150x42.txt` |
| R05.5 | p done | `cap-r05-5-p-result-150x42.txt` |
| R07.6 | after Enter: cuda reads catalogue, proxies: sent to serve | `cap-r07-6-after-150x42.txt` |
| R07.6 | e on cuda during a copy: the form (changed) | `cap-r07-6-form-120x36.txt`, `cap-r07-6-form-150x42.txt` |
| R08.1 | x on cuda during a copy: the revoke question | `cap-r08-1-ask-120x36.txt`, `cap-r08-1-ask-150x42.txt` |
| R08.1 | cuda revoked | `cap-r08-1-done-150x42.txt` |
| R08.2 | readers remove magvaultreader: the question (CLI) | `cap-r08-2-ask.txt` |
| R08.2 | Key module after readers remove: reader keys cannot log in | `cap-r08-2-keys-120x36.txt`, `cap-r08-2-keys-150x42.txt` |
| R08.2 | readers remove: the result (password prompt, no echo) | `cap-r08-2-remove.txt` |
| R08.3 | Settings a after readers remove | `cap-r08-3-apps-120x36.txt`, `cap-r08-3-apps-150x42.txt` |
| R08.3 | account given back, with names of people | `cap-r08-3-done-150x42.txt` |
| R08.3 | m: the names-of-people question again | `cap-r08-3-m-120x36.txt`, `cap-r08-3-m-150x42.txt` |
| R08.3 | the hidden password prompt | `cap-r08-3-pw-150x42.txt` |
| R09.1 | F1 of the Key module | `cap-r09-1-keys-f1-120x36.txt`, `cap-r09-1-keys-f1-150x42.txt` |
| R09.1 | Key module, lib selected | `cap-r09-1-keys-lib-120x36.txt`, `cap-r09-1-keys-lib-150x42.txt` |
| R09.1 | F1 of Settings | `cap-r09-1-settings-f1-120x36.txt`, `cap-r09-1-settings-f1-150x42.txt` |
| R09.3 | end state: readers remove magvaultreader (CLI) | `cap-r09-3-remove.txt` |
