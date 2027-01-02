# SOP: the client gate on the server (server admin)

**Who this is for:** the server's admin. Clients reach the server only through SSH as the account `magvaultclient`, whose every key runs the gate (`magvault gate`) as a forced command. This SOP lists what that account must be able to read, and nothing more.

Status: tested on hardware, 19 December 2026.

## What the gate reads

The gate writes only into the client spool (`<mags>/.incoming/.clients`, through the group `magvault-spool`), the keys' inboxes (`event_folder/inbox/<label>/`) and the claims of the loggers (`event_folder/claims/`), both made by serve with the same group, and reads its answers from `event_folder/answers/`. `docs/sop/event-folder.md` covers those. A key line from before the event folder names `.incoming/.results`; that is a link to the answers since the move, and works.

Logging from a client and the download of 320p proxies need more: the server's folders. Their gate loads the server config named on the key's command line (`--config <dir>`). Without these reads a client gets, for example, `server gate refused 'log-claim …': error: cannot read <config>/path.conf: Permission denied`. The gate never opens the database: what a client may know is in the published catalogue, beside the answers.

| Path | Access for `magvaultclient` | Why |
|---|---|---|
| every folder above the config folder (`/srv/magvault`; `/home/magvault` on a server set up by hand and not yet updated) | `x` | to reach the config |
| the config folder | `x` only | to open the two files below. Not `r`: the folder stays unlisted, and `client-keys.txt`, the profiles and the rest stay closed. |
| `<config>/path.conf` | `r` | the roots |
| `<config>/magvault.conf` | `r` | read when it exists |
| `<proxies>/db`, and the folders made in it later | `rX` | the read-only download of 320p proxies. Often already readable through `other`; check first. |
| `<mags>` | `x` | to reach the client spool below it. The spool setup already gives this. |

The gate reads nothing else from the config: not the settings, profiles, roots or client keys.

## Grant it

Use per-user ACLs. **Never** add `magvaultclient` to the group `magvault-producer`: that group may write the producer spool, so a client key could send producer requests. Do not chmod or chgrp anything for this.

```sh
C=/srv/magvault/config             # the config folder (/etc/magvault/config-dir names it)
sudo setfacl -m u:magvaultclient:x "$(dirname "$C")" "$C"
sudo setfacl -m u:magvaultclient:r "$C/path.conf" "$C/magvault.conf"

# only if something in them is not readable yet:
cd / && sudo -u magvaultclient find /srv/magvault/proxies/db ! -readable -print -quit
sudo setfacl -R -m u:magvaultclient:rX /srv/magvault/proxies/db
sudo setfacl -R -d -m u:magvaultclient:rX /srv/magvault/proxies/db
```

Run the `find` from `/`: run from a home folder it also prints that it cannot return to that folder, which is not about the trees it checks.

## Check it

```sh
sudo -u magvaultclient test -r "$C/path.conf" && echo config ok
```

Then, from a client: open a mag in Logging. A gate that still cannot read something says which path and why.

## A server from before 28 December 2026

There the account could read the whole database. `magvault` takes that back when it brings the server up to date (`docs/sop/set-up-a-server.md`, "An older server"). By hand:

```sh
DB=/srv/magvault/db                # db: in path.conf
sudo setfacl -x u:magvaultclient "$DB/magvault.sqlite"
sudo setfacl -x u:magvaultclient -x d:u:magvaultclient "$DB"
```

## sshd: Magvault is the only source of client keys

(Programs on other machines have their own account and block: `docs/sop/reader-keys.md`.)

sshd asks `magvault authorized-keys` for `magvaultclient`'s keys (`<config>/client-keys.txt`). It must not read `~magvaultclient/.ssh/authorized_keys` as well:
- A key that is only in that file logs in without Magvault knowing it, and **revoking it in Magvault does not stop it**.
- A key in both places gets whichever line sshd finds first. An old hand-written line has no `--config`, so Logging's claims answer `this needs the server config`.

The setup of a new server writes the `Match` block. On a server set up by hand it goes in its own file, such as `/etc/ssh/sshd_config.d/60-magvault-keys.conf`:

```
Match User magvaultclient
    AuthorizedKeysFile none
    AuthorizedKeysCommand /usr/bin/magvault authorized-keys %u
    AuthorizedKeysCommandUser magvault
```

People and shared computers with an account of their own (`mg_…`) need no step here: the setup, and again every code that an administrator makes, sees to `/etc/ssh/sshd_config.d/61-magvault-accounts.conf` and asks sshd what it will do with it. Where sshd names who may log in, its admin adds `mg_*` and `magvault-join` to `AllowUsers`, or `magvault-clients` and `magvault-join` to `AllowGroups`. Magvault says which are missing, under "Still to do" on the dashboard, and makes no code until they are there. It never changes those lines itself.

### Moving from hand-written lines to Magvault

Do it in this order, so no client is locked out and no key is left behind:

1. List the hand-written keys: `sudo cat ~magvaultclient/.ssh/authorized_keys`. For each line, note its label (the gate's `--client` name) and its public key.
2. Add each one to Magvault, under the same label: save the public key (`ssh-ed25519 AAAA… label`) to a file and run `magvault keys add <label> <file>`. A key whose label is not lower-case letters, digits and `-` gets a new label; tell its client.
3. `magvault keys` lists every key from step 1.
4. Back up the sshd file (`sudo cp -a <file> <file>.pre-<date>`), add the `Match` block above with `AuthorizedKeysFile none`, then `sudo sshd -t` (silent when the file is valid) and `sudo systemctl reload ssh`.
5. Check what sshd will do for the account:
   ```sh
   sudo sshd -T -C user=magvaultclient,host=localhost,addr=127.0.0.1 | grep -i '^authorizedkeys'
   ```
   It must show `authorizedkeysfile none` and the `authorizedkeyscommand` line.
6. From each client: `magvault status` reaches the server, and `magvault mags` lists the mags.
7. Let each computer in again with a code when it suits (Access, `n` or `c`; on the computer: `s`, then `c`), so that it is somebody's; then take its old key away with `x`.
8. Move the old file aside, so nothing can turn it back on by mistake: `sudo mv ~magvaultclient/.ssh/authorized_keys ~magvaultclient/.ssh/authorized_keys.pre-keymodule`.

Magvault cannot check this for you: the account's `.ssh` folder is closed to the account serve runs as, and `sshd -T` needs root.
