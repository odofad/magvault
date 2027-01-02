# TUI actions and their CLI commands

Inventory for rulebook §20 ("every TUI action has a CLI equivalent") and decision Q7
(docs/compliance-rework-plan.md). First read from the key handlers at `4212e84` (wave 0);
kept up to date as each screen is added. The key handlers are now `src/tui/client/keys.rs`
and `src/tui/server/keys.rs`, plus each screen's own folder (`src/tui/server/<screen>/`).

**Status key:**
- **same**: the CLI does the same thing through the same code;
- **partial**: the CLI covers it with less, or only as part of another command;
- **gap**: no CLI command;
- **n/a**: not an action (cursor movement, display toggles, screens of later phases).

Gaps G1–G6 became CLI commands in wave 5; the open ones (G7–G13) are listed at the end.
New commands are additions and change no existing behaviour.

## Client TUI (`magvault ui`, client config)

### Dashboard

| Key | Action | CLI | Status |
|---|---|---|---|
| `i` / Enter | open Ingest | `magvault ingest` | same (see Ingest) |
| `j` | open Job card | `magvault jobcard` | same |
| `a` | client, for an administrator: the server's own screens, over SSH, until they are closed there (PLAN.md D72) | — | n/a (screen only) |
| `y` | sync pending mags | `magvault sync` | same |
| `r` | refresh (cards, sets, server state) | `magvault status`, `magvault cards`, `magvault usb status`, `magvault staging` | same (G1 closed) |
| — | dashboard view: server reachable, committer up or down, this key's role, pending count | `magvault status` | same (G1 closed in wave 5) |
| `d` | technical details on / off | — | n/a (display) |
| `l` | open the Library | — | see Library screen (client) |
| `s` | open This computer | — | see This computer (client) |
| `g` | Logging | — | done (its own table below) |
| F1, `q` | help, quit; on a computer that starts straight into Magvault `q` asks: shut down, `r` restart, or stay (D71) | `--help` | n/a |
| F11, on every screen of the one window | the video large, and back (D71) | — | n/a (display) |
| F2 in any help | the About page: version and commit, licence, third-party software (D44) | `magvault about`, `magvault --version` | same |
| F3 in any help | the manual at this screen's page; Tab its contents (D77) | `magvault manual [<page>]` | same |

### Ingest screen

| Key / pane | Action | CLI | Status |
|---|---|---|---|
| Detected, Enter | pick a detected card (probe) | `magvault ingest [<card>]`, `--scan-root` | same |
| Detected, manual path | ingest a folder that is not detected | `magvault ingest <path>` | same |
| Card | card summary: clips, fps, resolution, GOP, dump state | `magvault cards --details` | same (G2 closed in wave 5) |
| Project, Enter | choose a project | `--project`, `--project-id` | same |
| `n` | new project, made here | `magvault projects new` | same |
| `e` (Project) | edit a project made here | `magvault projects edit` | same |
| `x` (Project) | delete a project made here (asks) | `magvault projects delete [--yes]` | same |
| Details | camera, shoot date, notes, model; format, gamma and gamut when neither the card nor the camera settles them (D63) | `--camera --format --gamma --gamut --shoot-date --notes --model` | same |
| Targets | the screen takes everything that is there and has room (D63); Enter takes another field set | `--via staging\|set\|direct`, `--set`, `--mirror-set` | the command line still names the route |
| `p` | pull (start the ingest) | `magvault ingest … --yes` | same |
| `p` on a dumped card, confirm | ingest again as a new mag | `--force` | same |
| `p` on a mixed card, confirm | accept a card that names several cameras | `--mixed-ok` | same |
| `o` | Prepare a field set (first drive, then second; sudo) | `magvault usb prepare`, `usb prepare-master`, `usb prepare-slave` | same |
| `c` | Clean a synced field set (sudo) | `magvault usb clean [--set] [--yes]` | same |
| Enter on a field set that cannot be read yet | open it for reading by every login (sudo; D86) | `magvault usb open [--set]` | same |
| `x` / Ctrl+C while a step runs | cancel the step | Ctrl+C | same |
| password popup | your password for Prepare / Clean | sudo's own prompt | same |
| `l` | the screen's log of this session | the CLI prints the same lines to the terminal; the daily log file | same |
| `r` | read again | re-run the command | n/a |
| Tab / arrows / Space | move, select | — | n/a |

### Job card screen

| Key | Action | CLI | Status |
|---|---|---|---|
| — | every open project's Job card, this key's role | `magvault jobcard` | same |
| `e` | change a project's requirements (producer key) | `magvault jobcard <project> --require-…` | same |
| `e` (normal key, a project made here, sending) | refusals, logged | the same refusals and log lines | same |
| `r` | refresh | re-run | n/a |

### Library screen (client)

Removed with D35 (Phase 8a, 22 December 2026): the client has no Library screen, no proxy pull and no export requests. `magvault mags [--project <p>]` and `mags show <mag>` still read a project's mags and a mag's clips from the client's copy of the catalogue, brought up to date first when the server answers; `magvault exports` is the server's only.

### This computer (client)

Facts about this computer, and one pick (PLAN.md D73). The CLI changes more: what is in the client's own `path.conf` and `magvault.conf`.

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the server, where cards are copied to, the proxies kept here and how much they may take | `magvault settings` | done |
| `←→` | a clip plays by itself: off, after 1 or 3 seconds; saved at once (logged) | `magvault settings set logging_autoplay_seconds <n>` | done |
| `c` | connect to a server, or to another one, with a code | `magvault join <server>` | done |
| — | the other values (how proxies are fetched, a limit, mirrored projects, the folders) | `magvault settings set <key> <value>…` | CLI only, on purpose |
| `r`, `d`, Esc, F1 | look again, details, dashboard, help | — | n/a |

## Server TUI (`magvault ui`, server config)

### Dashboard

| Key | Action | CLI | Status |
|---|---|---|---|
| `m` | open Projects | `magvault projects` | same (see below) |
| `t` | open the Encoder (admin) | `magvault encoder` | same (see below) |
| `g` | open Logging | — | see Logging screen |
| `l` | open the Library | — | see Library screen |
| `e` | open the Export bins browser | — | see Export bins screen |
| `s` | open Settings (admin; another account is told it is the admin's) | — | see Settings screen |
| `v` | open the Logs viewer | — | see Logs screen |
| `k` | open Access (admin; another account is told it is the admin's) | — | see Access screen |
| `z` | open the Zmag manager (admin; another account is told it is the admin's) | — | see Zmag manager screen |
| `p` | open the Profile editor (admin; another account is told it is the admin's) | — | see Profile editor screen |
| `t` (producer) | refused, logged by serve (`encoder-open`) | `magvault encoder pause` as the producer: refused, logged | same |
| — | dashboard view: server running or not (the screens say "server running"; the gate and `magvault status` keep "serve alive"), counts (open, from the field, their mags, closed, queued jobs), encoder line | `magvault status` | same (G3 closed in wave 5) |
| — | the Snapshots row (admin, on ZFS): what the daily snapshots hold, the newest's age, amber with what is wrong (D36) | `magvault snapshots` | same |
| Enter, on the panel that stands in place of the dashboard when the database is lost | brings it back, starts the server, compares every mag with its card (D76; your password) | `magvault database restore`, then start serve and `magvault reconcile --all` | the screen takes the newest whole copy; `--from <file>` is CLI only. `magvault database` lists the copies |
| `f` | Snapshots of mags and proxies (admin): each, and what each choice would free | `magvault snapshots` | same |
| `f`, Enter | free the selected choice's space (asks, your password) | `magvault snapshots clear --older-than <days>` or `--all` `[--yes]` | the CLI takes any number of days |
| `f`, `s` | set up the nightly timer (your password) | `magvault snapshots setup` | same |
| `h` | open the damaged mag (D66): the dashboard has a line for each | `magvault damaged` | see Damaged mag screen |
| `r`, `d`, F1, `q` | refresh, details, help, quit | — | n/a |
| F2 in any help | the About page: version and commit, licence, third-party software (D44) | `magvault about`, `magvault --version` | same |
| F3 in any help | the manual at this screen's page; Tab its contents (D77) | `magvault manual [<page>]` | same |

### Damaged mag screen (D66)

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the damaged files, and each copy with how many of them are good there | `magvault damaged show <mag>` | same |
| `↑↓`, Enter | put the good files back from the copy under the cursor, after a question (admin; `mag-mend`). The cursor starts on the best copy | `magvault damaged mend <mag> [--from <copy>]` | the CLI asks nothing |
| `v` | compare the mag and its copies again (admin; `mag-look`) | `magvault damaged look <mag>` | same |
| Tab | the next damaged mag | `magvault damaged` lists them | same |

### Projects screen

| Key | Action | CLI | Status |
|---|---|---|---|
| — | open (and closed) projects, with where one is from | `magvault projects [--all]` | same |
| — | details pane: requirements, notes, mags, project log | `magvault projects show <project>` (full log: `project-log`) | same (G4 closed in wave 5) |
| `n` | create a project | `magvault projects create` | same |
| `e` | rename and/or change requirements | `projects rename`, `projects requirements` | same (the form sends one or both requests) |
| `a` | approve a project from the field (optionally renamed) | `projects approve [--name]` | same |
| `m` | merge a project from the field into an open one | `projects merge --into` | same |
| `c` | close / reopen (confirm) | `projects close`, `projects reopen` | same |
| `l` | the places and people lists (also Ctrl+L in Settings): `a` add, `x` retire a place (confirm), Enter confirm and `m` merge a place from the field, `c` correct a person's name | `magvault locations [add\|retire\|confirm\|merge]`, `magvault people [add\|correct]` | same |

### Logging screen

One screen on the server and on clients (PLAN.md "Logging module", D41, D60). Every change is a
request to serve, as in Projects; a client keeps it in its outbox until serve has it.

| Key | Action | CLI | Status |
|---|---|---|---|
| — | mags with logged counts and the complete mark; a mag's clips with their names, logging and notes | `magvault logging`, `logging show <mag>` | done |
| `i` `p` `w` `b` `e` `o` `t`, `1`–`5`, `s` `a` `h` `g` `d`, `r`, `z` (slow motion) | a clip's fields (`log-items`) | `magvault logging set <mag> <clip> <field>=<value>…` | done |
| `m`, `Shift+↓` | the same value on several clips | one `logging set` per clip | n/a (a script's loop) |
| `Enter`, `n` | take what the clip before suggests; the next unlogged clip, in the next mag when this one has none | — | n/a (screen only) |
| typing in the animals | search the species catalogue | `magvault logging species <words>` | done |
| `x` | a note on the clip, or from the Mags pane on the mag (`note-add`) | `magvault logging note <mag> [<clip>] <text>` | done |
| Mag pane, `Enter` | the mag's camera operator (`log-mag`) | `magvault logging operator <mag> <name>` | done |
| leaving a clip, mag or the screen | the mag card gets the logging (`log-card`) | sent by `logging set` after the fields | done |
| `c` | mark the mag complete, once every clip is logged; again when it was edited after (`log-complete`) | `magvault logging complete <mag>` | done |
| `v` | open a complete mag again, asking (`log-reopen`) | `magvault logging open <mag> [--yes]` | done |
| `u` | let the mag go, so another logger can go on with it (`log-release`) | `magvault logging release <mag>` | done |
| `y` | the animals an outside tool offers, on the clip or the marked ones (`log-items`) | `magvault logging set <mag> <clip> animals=…` | done |
| Mags pane, `i` | server: what a tool offers for the whole mag, looked through and applied (`log-import`) | `magvault logging imports [<mag>]`, `logging import <mag>` | done |
| `f` | client: the changes serve refused, each with its reason, to send again (`Enter`) or drop (`x`) | `magvault logging outbox`, `outbox again <n>`, `outbox drop <n>` | the CLI also lists what still waits |
| — | client: the catalogue is fetched when the screen opens, then every 2 minutes; what waits is sent by itself | `magvault logging fetch`, `logging send` | same |
| `Space` `j` `k` `l` `←` `→` `[` `]` `.` | client: play the selected clip in the player's window, and the sound that is heard | — | n/a (screen only) |
| — | client: proxies come as clips are played; the pane shows how full the cache is | `magvault logging proxies` (the cache's mags), `logging proxies <mag>` (all of one mag's, now) | done |
| — | client: a proxy that does not play, also after it was fetched again, is reported (`proxy-fault`) | — | n/a (found by playing) |
| `Ctrl+Z` | the last change in the mag goes back, on every clip it was made on | — | n/a (screen only) |

### Library screen

The server TUI (PLAN.md "Library module"); the client's is above. `magvault mags` and
`magvault exports` were added in Phase 5 (G8); Phase 8 extends them with the screen (D7:
`mags move|copy|remove`, `mags search`).

| Key | Action | CLI | Status |
|---|---|---|---|
| — | projects (Unsorted, open, closed), a project's mags with warm / cold, frame rates and logged count, a mag's clips (read-only) | `magvault mags [--project <p>]`, `mags show <mag>` | done |
| — | the selected mag's details: camera, shoot day, place, kind, frame rates, clips, size, the exports it is on, its folder | `magvault mags show <mag>` (its exports: `magvault exports show <export>`) | done |
| `e` | export the selected mag, whole, into a folder in the bins the admin names (a name prompt offering the mag's name; a name of one of the project's exports adds to it): `export-create` when new, `export-add`; a cold mag gets its cold-pull request | `magvault exports new <name> --project <p>`, `exports add <export> <mag>` | done |
| `/` | the basic search (D35): words ANDed over the logging and the mags' names, folder, camera, place and projects; the mags found with their project and count of matching clips; Enter opens one | `magvault mags search <word>…` (server) | done |
| `Space`, `Shift+↑↓` | mark mags: `e`, `m`, `c` and `x` act on the marked ones; each as one request, all or none (D7) | several mags in one command (`mags move`, `copy`, `remove`, `exports add`) | done |
| `m` | move the selected mag to another project (a popup of open projects and Unsorted, filtered as typed; asks first): `mag-move` | `magvault mags move <mag>… --project <from> --into <project>` | done |
| `c` | copy it to another project (it stays where it is): `mag-copy` | `magvault mags copy <mag>… --into <project>` | done |
| `u` | bring a cold mag back, or the cold ones of the marked mags (D66): a question that says whether there is room and which zmag to dock, then `mag-pull` for each; one still in the recycle bin comes back at once. Not only the admin | `magvault zmags back <mag>…` | done |
| `x` on a mag a person asked back | leave it on its zmags: cancel the request (`pull-cancel`; asks) | `magvault zmags cancel <mag>` | done |
| `x` | remove it from the project browsed, asking first (how many of the project's exports it is on); its last project gone, it is in Unsorted: `mag-remove` | `magvault mags remove <mag>… --project <project>` | done |
| — | send a project to a zmag (backup is always on, so no key since D63) | `magvault zmags project <project> <zmag>` | command only |
| `e` in the projects pane | export every mag of the project (the prompt offers the project's name) | `magvault exports new <name> --project <p>`, `exports add <export> --all` | done |
| — | an export: its mags with their copy state, and its cold pulls | `magvault exports`, `exports show <export>` | done |

### Export bins screen

No key changes an export (PLAN.md "Export bins browser"). `magvault bins` was added in Phase 5 (G9).

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the exports under `bins/`: name, project, created date, status (waiting / cold / copying / done / failed / changed / removed) | `magvault bins` | done |
| `v` | a full check: serve reads every copied file and checks its hash, asking first (admin; D38) | `magvault exports check <export>` | done |
| — | the selected export's card with each mag's status, and its folder on disk | `magvault bins show <export>` | done |
| Enter | open the export's project in the Library | — | n/a (navigation) |
| — | an export being built (hidden from the share until every mag is in): dim, its card titled `(hidden: being built)` | `magvault bins` (`hidden until every mag is in`) | done |
| — | the group `magvault-bins` may read and delete exports (the bins folder's ACL, D38) | `magvault bins grant` (the bins folder and the exports already there; exit 1 with what to do when the group, `setfacl` or ACLs are missing) | n/a (setup, run once; docs/sop/samba-exports.md) |
| Tab, `r`, `d`, F1, Esc | panes, read again, details, help, dashboard | — | n/a |

### Logs screen

Read-only (PLAN.md "Logs module"). `magvault logs` was added in Phase 5 (G11); it also reads a client's own log.

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the day files `logs/YYYY-MM-DD.log`, newest first, a divider per file; the selected entry with its context lines | `magvault logs [--lines <n>] [--context]` | done |
| `m`, `l` (Filter pane: ↑↓ ←→) | filter by module, by level | `magvault logs --module <m> --level <LEVEL>` | done |
| `f` | follow: the newest entry stays selected as lines arrive | `magvault logs --follow` | done |
| Tab, Enter, `r`, `d`, F1, Esc | panes, next pane, read again, details, help, dashboard | — | n/a |

### Access screen (admin)

Who has access to this server, and the programs that read (PLAN.md D32, D72). `magvault authorized-keys <user>` is what sshd runs (AuthorizedKeysCommand), not a TUI equivalent; it prints the keys as sshd needs them.

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the people, the shared computers, the keys of before and the programs, with what each may do | `magvault access`; `magvault keys` | done |
| `n`, a person or a shared computer | let somebody in: their name and what they may do, then the code and the three words | `magvault access add <name> [--producer] [--admin] [--shared]` | done |
| `c` | another computer for the selected person | `magvault access computer <account>` | done |
| `e` | what a person may do | `magvault access may <account> [--producer] [--admin]` | done |
| `p` | an administrator's own password, typed twice by them | `magvault access password <account>` (at the keyboard only) | done |
| Tab, `x` on one of their computers | take only that computer away, as when it is lost (asks) | `magvault access remove <account> --computer <name> [--yes]` | done |
| `x` | take their access away, after a confirm | `magvault access remove <account> [--yes]` | done |
| `n`, a program on another machine | a program that copies over SSH (D36): label, the folders it may read, whether it may ask for cold mags, a speed limit; a pasted public key, or a pair made here (`reader-key-add`), written with `w` to a file or `u` to a USB drive | `magvault keys add\|generate <label> … --folders <a,b> [--kbps <n>] [--pulls yes] [--out <file>]` | same |
| `e` on a program | what it may read, its limit, its right to ask (`reader-key-set`) | `magvault keys set <label> [--folders <a,b>] [--kbps <n>] [--pulls yes\|no]` | same |
| `n`, a program on this server | give an account read access (D36): its name, the names of people yes / no, your password | `magvault readers add <account> [--people]` | same |
| `e` on one, then `p` | give or take the names of people | `magvault readers add <account>` with or without `--people` | same |
| `e` on one, then `c` | may it ask for cold mags, yes or no | `magvault readers pulls <account> yes\|no` | same |
| `x` on one | take the read access away (asks) | `magvault readers remove <account> [--yes]` | same |
| `s`, when the screen says something is wrong | set right the access on the folders, and the account that programs on other machines log in with | `magvault readers setup` | same |
| `x` on a key | revoke it, after a confirm (`key-revoke`) | `magvault keys revoke <label> [--yes]` | done |
| `r`, F1, Esc | read again, help, back a step / dashboard | — | n/a |

### Welcome screen (client)

| Key | Action | CLI | Status |
|---|---|---|---|
| Tab, Enter | the server and the code; opens by itself without a server, and with `c` in This computer | `magvault join <server>` | done |
| Esc | work without a server for now; with one: back, nothing changes | — | n/a |

### Zmag manager screen (admin)

PLAN.md "Zmag manager" (first pass). `magvault zmags` was added in Phase 5 (G13): the
views, the requests to serve, and the root actions, which call `magvault-helper zmag-…`
through sudo (the password asked every time) and are logged as the screen logs them.

| Key | Action | CLI | Status |
|---|---|---|---|
| — | online mags with their copies, a tab per zmag with its mags, the copy running and queued, open cold pulls | `magvault zmags`, `zmags mags [--project <p>]`, `zmags show <zmag>` | done |
| `c` | copy the selected mag to the selected zmag (`zmag-copy` to serve: rsync, then the SHA-256 check) | `magvault zmags copy <mag> <zmag>` | done |
| `v`, `V` | check the selected copy on the selected zmag again, or every copy on it (`zmag-check`); `V` while checks wait stops them (`zmag-check-stop`) | `magvault zmags check <zmag> [<mag>…]`, `zmags check <zmag> --stop` | done |
| `e` | evict the selected mag to cold (`mag-evict`; needs copies on two zmags) | `magvault zmags evict <mag>` | done |
| `b`: `u`, `x` | recycle bin: warm & cold mags; back online (`mag-unevict`); clear after a typed yes (`mag-purge`) | `magvault zmags bin`, `zmags unevict <mag>…`, `zmags purge <mag>… --yes` | done |
| `i`, `x` | import the zmags on attached drives; eject the selected zmag | `magvault zmags import`, `zmags eject <zmag>` | done |
| `x` on a zmag not plugged in | forget it (`zmag-forget`): its copies stop counting | `magvault zmags forget <zmag> --yes` | done |
| `b`: `x`, when cleared mags still wait | delete their files, waiting in the mags folder | `magvault zmags clear` | done |
| `u` | the mags asked back from a zmag: by which person (D66), export or program (D36), and the zmag to dock; serve does the pull when it is docked | `magvault zmags pulls` | same |
| `u`: `x` | cancel a request (`pull-cancel`; asks) | `magvault zmags cancel <mag>` (every request for the mag) | same |
| `s`: `h`, `x` | snapshots of a zmag or a mag; hold / release; destroy after a confirm | `magvault zmags snapshots <zmag>`, `zmags hold\|release\|destroy <snapshot>` | done |
| `p`: `b`, `n`, `t`, `m` | pool state, drives, SMART; scrub, replace a drive, self-test, read SMART | `magvault zmags status <zmag>`, `zmags scrub\|replace\|selftest\|smart …` | done |
| `n` | a new zmag from 2 to 12 raw drives, a role and a layout (D33) | `magvault zmags drives`, `zmags new <disk>… --role <r> [--layout <l>]` | done |
| Tab, ←→, ↑↓, `f`, `r`, F1, Esc | panes, zmag, move, project filter, read again, help, back / dashboard | — | n/a |

### Profile editor screen (admin)

Camera and encoder profiles (PLAN.md "Profile Editor module"; Phase 5). `magvault profiles`
does every action through the same `profile_edit` checks and the same `profile-save` /
`profile-delete` requests, which serve applies and logs (D51).

| Key | Action | CLI | Status |
|---|---|---|---|
| — | the types, a type's files (and whether each loads), a profile's fields, the file as saved and its checks | `magvault profiles [--type <t>]`, `profiles show <id>` | same |
| Enter, Ctrl+S | edit a field; save (blocked while a check fails; only the changed lines change; logged) | `magvault profiles set <id> <field>=<value>…` | same |
| `n`, `c` | a new profile from the starter layout; a duplicate under a new id | `magvault profiles new <id> --type <t>`, `profiles copy <from> <id>` | same |
| `x` | delete the profile, after a question (warns when an encoder profile is in use) | `magvault profiles delete <id> [--yes]` | same |
| `r`, Tab, ↑↓, F1, Esc | read the files again, panes, move, help, dashboard (asks when unsaved) | — | n/a |

### Settings screen (admin)

The ten `path.conf` roots (PLAN.md "Settings module", server). `magvault settings` was added in Phase 5 (G10).

| Key | Action | CLI | Status |
|---|---|---|---|
| — | where every folder is, and whether it is there | `magvault settings` | done |
| — | changing one is no key any more (PLAN.md D70) | `magvault settings set <key> <value>…` (`settings-save` to serve), for a server that was set up by hand | CLI only, on purpose |
| `r`, Esc, F1 | look again, dashboard, help | — | n/a |

### Encoder screen (admin)

| Key | Action | CLI | Status |
|---|---|---|---|
| — | queue: active with progress, waiting, failed with reason, latest done; backend; default profiles | `magvault encoder status` | same |
| — | selected job details: output folder, runs, UUID, not-a-proxy note | `magvault encoder show <job>` | same (G5 closed in wave 5) |
| `p` | pause / resume | `encoder pause`, `encoder resume` | same |
| Enter | try a failed job again (asks first) | `encoder retry <job>` | same |
| — | (command line only, PLAN.md D63) cancel, encode again, every 320p proxy again, a priority, a job of your own | `encoder cancel\|requeue <job>`, `encoder requeue --all-320p`, `encoder priority <job> <n>`, `encoder clips <mag>` and `encoder new <mag> --profile <id> [--file <rel>]…` | n/a |

## Gaps (closed in wave 5)

| Gap | TUI | Command |
|---|---|---|
| G1 | client dashboard's server state | `magvault status` on a client: the server (ready, committer down, offline), this key's role, pending mags |
| G2 | Ingest card summary without ingesting | `magvault cards --details`: shoot date, clips, total size, fps, resolution, GOP, mixed cameras, ffprobe missing |
| G3 | server dashboard | `magvault status` on the server: serve, project counts and the mags that wait, the encoder queue |
| G4 | Projects details pane | `magvault projects show <project>`: kind and state, requirements, notes, dates, mags, latest log |
| G5 | Encoder job details | `magvault encoder show <job>` |
| G6 | the ad-hoc job's clip list | `magvault encoder clips <mag>` |

## Gaps (closed in Phase 5)

| Gap | TUI | Command |
|---|---|---|
| G7 | the Logging screen (server) | `magvault logging`: list, show, species, set, note, operator, complete, open |
| G8 | the Library screens (first pass, server and client) | `magvault mags` (list, show, pull on a client) and `magvault exports` (list, show, new, add, start), through serve or the gate |
| G9 | the Export bins browser (server) | `magvault bins [list]`, `bins show <export>` |
| G10 | the Settings screens (server admin, client) | `magvault settings [show]`, `settings set <key> <value>…`: the server sends `settings-save` to serve; a client saves its own file, logged |
| G12 | the keys (server admin; the Access screen since D72) | `magvault keys`: list, add, generate (`--out`), revoke, through the same requests |
| G13 | the Zmag manager (server admin) | `magvault zmags`: list, mags, show, bin; copy, evict, unevict, purge, forget (requests to serve); import, eject, clear, drives, new, status, scrub, replace, smart, selftest, snapshots, hold, release, destroy (the helper through sudo) |
| G11 | the Logs viewer (server) | `magvault logs` (newest first, `--module`, `--level`, `--lines`, `--context`, `--follow`); a client reads its own log |

## Gaps (open)

None. G7–G13 were closed in Phase 5 (16 December 2026), before Phase 7 adds more screens.
Every TUI action has a CLI path: `magvault keys generate --out` writes to a mounted stick as to
any path.
