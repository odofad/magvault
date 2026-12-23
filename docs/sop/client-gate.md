# SOP: the client gate on the server (server admin)

**Who this is for:** the server's admin. Clients reach the server only through SSH as the account `magvaultclient`, whose every key runs the gate (`magvault gate`) as a forced command. This SOP lists what that account must be able to read, and nothing more.

Status: 19 December 2026, from the Phase 5 hardware test on serval (`docs/tests/phase5-serval-caa16e6-20261219.md`, findings 1 and 2).

## What the gate reads

The gate writes only into the client spool (`<mags>/.incoming/.clients`, through the group `magvault-spool`) and the keys' inboxes (`event_folder/inbox/<label>/`, which serve makes with the same group), and reads its answers from `event_folder/answers/`. `docs/sop/event-folder.md` covers those. A key line from before the event folder names `.incoming/.results`; that is a link to the answers since the move, and works.

The Library verbs (`magvault mags` and `mags show` on a client) need more. Their gate loads the server config named on the key's command line (`--config <dir>`) and reads the database. Without these reads a client gets, for example, `server gate refused 'library-projects': error: cannot read <config>/path.conf: Permission denied`.

| Path | Access for `magvaultclient` | Why |
|---|---|---|
| every folder above the config folder (`/home/magvault`) | `x` | to reach the config |
| the config folder | `x` only | to open the two files below. Not `r`: the folder stays unlisted, and `client-keys.txt`, the profiles and the rest stay closed. |
| `<config>/path.conf` | `r` | the roots |
| `<config>/magvault.conf` | `r` | read when it exists |
| the database folder (`db` in path.conf) | `x` | to open the database and to see a journal file. `rx` does no harm. |
| `<db>/magvault.sqlite` | `r` | the gate opens it read-only |
| the database folder, as a default entry | `r` | a journal file left by a crash is made with the database's mode. The gate must read it, or every read fails until serve opens the database again. |
| `<proxies>/db` and `<bins>`, and the folders made in them later | `rX` | the proxy list and the export cards (the read-only proxy download stays for the client proxy cache of Phase 8, D41). Often already readable through `other`; check first. |
| `<mags>` | `x` | to see whether a mag folder is there (hot). The spool setup already gives this. |

The gate reads nothing else from the config: not the settings, profiles, roots or client keys.

## Grant it

Use per-user ACLs. **Never** add `magvaultclient` to the group `magvault-producer`: that group may write the producer spool, so a client key could send producer requests. Do not chmod or chgrp anything for this.

```sh
C=/home/magvault/config            # the config folder (/etc/magvault/config-dir names it)
DB=/srv/magvault/db                # db: in path.conf
sudo setfacl -m u:magvaultclient:x /home/magvault "$C"
sudo setfacl -m u:magvaultclient:r "$C/path.conf" "$C/magvault.conf"
sudo setfacl -m u:magvaultclient:x "$DB"
sudo setfacl -d -m u:magvaultclient:r "$DB"
sudo setfacl -m u:magvaultclient:r "$DB/magvault.sqlite"

# only if something in them is not readable yet:
cd / && sudo -u magvaultclient find /srv/magvault/proxies/db /srv/magvault/bins ! -readable -print -quit
sudo setfacl -R -m u:magvaultclient:rX /srv/magvault/proxies/db /srv/magvault/bins
sudo setfacl -R -d -m u:magvaultclient:rX /srv/magvault/proxies/db /srv/magvault/bins
```

Run the `find` from `/`: run from a home folder it also prints that it cannot return to that folder, which is not about the trees it checks.

## Check it

```sh
sudo -u magvaultclient test -r "$C/path.conf" && echo config ok
sudo -u magvaultclient sqlite3 -readonly "file:$DB/magvault.sqlite?mode=ro" 'select count(*) from projects;'
```

Then, from a client: `magvault mags` lists the projects' mags. A Library verb that still cannot read something says which path and why.

## Why this is acceptable

The account can read the whole database file, not only what the verbs show. That is an accepted risk until Phase 8 (PLAN.md, Threat model):
- `magvaultclient` cannot write any of it; the kernel refuses.
- The database holds no secret: no password, no private key. The client keys are in the config, which stays closed.
- Every client key already sees every project, mag, clip and export through the gate (S12, accepted). The file adds the logging notes and the request history.
- The account runs only the gate: every key is `restrict` with the gate as its forced command.

From Phase 8 the gate answers from the published catalogue copy (D41), as readers do (D36), and this database grant is removed. From Phase 10 the client accounts are a group (D32), and the grants go to that group.

## sshd: the Key module is the only source of client keys

(Programs on other machines have their own account and block: `docs/sop/reader-keys.md`.)

sshd asks `magvault authorized-keys` for `magvaultclient`'s keys (the Key module, `<config>/client-keys.txt`). It must not read `~magvaultclient/.ssh/authorized_keys` as well:
- A key that is only in that file logs in without the Key module knowing it, and **revoking it in the Key module does not stop it**.
- A key in both places gets whichever line sshd finds first. An old hand-written line has no `--config`, so the Library verbs answer `this needs the server config`.

The `Match` block, in its own file such as `/etc/ssh/sshd_config.d/60-magvault-keys.conf`:

```
Match User magvaultclient
    AuthorizedKeysFile none
    AuthorizedKeysCommand /usr/local/bin/magvault --config /home/magvault/config authorized-keys %u
    AuthorizedKeysCommandUser magvault
```

### Moving from hand-written lines (Phase 1) to the Key module

Do it in this order, so no client is locked out and no key is left behind:

1. List the hand-written keys: `sudo cat ~magvaultclient/.ssh/authorized_keys`. For each line, note its label (the gate's `--client` name) and its public key.
2. Add each one to the Key module, under the same label: save the public key (`ssh-ed25519 AAAA… label`) to a file and run `magvault keys add <label> <file>`, or paste it in the Key module (`k`, then `p`). A key whose label is not lower-case letters, digits and `-` gets a new label; tell its client.
3. `magvault keys` lists every key from step 1.
4. Back up the sshd file (`sudo cp -a <file> <file>.pre-<date>`), add the `Match` block above with `AuthorizedKeysFile none`, then `sudo sshd -t` (silent when the file is valid) and `sudo systemctl reload ssh`.
5. Check what sshd will do for the account:
   ```sh
   sudo sshd -T -C user=magvaultclient,host=localhost,addr=127.0.0.1 | grep -i '^authorizedkeys'
   ```
   It must show `authorizedkeysfile none` and the `authorizedkeyscommand` line.
6. From each client: `magvault status` reaches the server, and `magvault mags` lists the mags.
7. Move the old file aside, so nothing can turn it back on by mistake: `sudo mv ~magvaultclient/.ssh/authorized_keys ~magvaultclient/.ssh/authorized_keys.pre-keymodule`.

Magvault cannot check this for you: the account's `.ssh` folder is closed to the account serve runs as, and `sshd -T` needs root.
