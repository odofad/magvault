# SOP: reader keys for programs on another machine (server admin)

**Who this is for:** the server's admin, who lets a program on another machine copy from the archive: SpeciesNet on the CUDA machine, the Library's server side, a backup tool (PLAN.md D36, `docs/app-access.md` §10a). A program on the server itself needs no key: `docs/sop/read-access.md`.

Status: 23 December 2026. Not tested on serval yet. **The sshd part (step 2) is done only when the owner says so.**

A reader key copies with rsync over SSH, from the folders you tick. It can do nothing else. It is for the local network or a VPN, never for the open internet.

## Before the first key

1. **Set up the account.** Settings, `a`, then `m`. Say whether reader keys may be given the names of people at all (each key needs its own yes too). Type the sudo password. Or `magvault readers add magvaultreader`, with `--people` for the names. The root helper makes the account `magvaultreader`: no password, no home, read access as a local program has it.
2. **Let sshd ask for the keys** (only on the owner's go). In a file of its own, `/etc/ssh/sshd_config.d/61-magvault-reader-keys.conf`:

   ```
   Match User magvaultreader
       AuthorizedKeysFile none
       AuthorizedKeysCommand /usr/local/bin/magvault --config /home/magvault/config authorized-keys %u
       AuthorizedKeysCommandUser magvault
   ```

   Then `sudo sshd -t` (silent when the file is valid) and `sudo systemctl reload ssh`. The block for `magvaultclient` stays as it is. Check it:

   ```sh
   sudo sshd -T -C user=magvaultreader,host=localhost,addr=127.0.0.1 | grep -i '^authorizedkeys'
   ```

   If sshd has an `AllowUsers` or `AllowGroups` line, `magvaultreader` must be on it.
3. rsync with `rrsync` must be at `/usr/bin/rrsync`. The client uploads use it already.

## Give a program a key

1. In the TUI: Key module, `m`. Type a name for the program. Tick what it may read (`Tab` to the folders, `Space`). Give a speed limit in KiB per second, or leave it empty.
2. Paste the program's public key. Or leave it empty: a pair is made, and you write the private key out with `w` or `u`, as for a client.
3. `Enter`. serve adds the key and logs it. It works at once.

On the command line: `magvault keys add cuda "ssh-ed25519 AAAA…" --folders catalogue,mags,proxies --kbps 50000`.

| Folder | What is in it |
|---|---|
| `catalogue` | the catalogue and `share.txt` |
| `catalogue-people` | the same with the names of people |
| `mags` | the mags on the server |
| `proxies` | 320p and HQ proxies, photo previews |
| `exports` | the exports |
| `events` | the event files |

`mags` includes each mag's `magcard.txt`, which holds names.

## On the program's machine

```sh
ssh magvaultreader@server folders
rsync -a magvaultreader@server:catalogue/ ./catalogue/
rsync -a magvaultreader@server:mags/<folder>/ ./<folder>/
```

- Every path starts with the folder's word. Paths from `share.txt` or the catalogue are the server's own: `<mags>/<folder>` is `mags/<folder>` here.
- **One copy at a time for each key.** A second one is refused with `one transfer at a time`; try again later.
- Copy mag by mag, not all of `mags/`: parts of that folder are closed, and rsync would end with an error.
- Check every copy against `files.sha256` in the catalogue.
- A copy that gets no byte through for 30 minutes is ended.

## Change or take away

- `e` on the key changes its folders and its limit (`magvault keys set cuda --folders mags`). It holds from the next login.
- `x` revokes it (`magvault keys revoke cuda`). A copy that runs goes on to its end; `sudo pkill -u magvaultreader` stops it, and every other reader key's with it.
- `magvault readers remove magvaultreader` shuts all reader keys out at once.

## When something is wrong

- `reader keys cannot log in: magvaultreader has no read access`: step 1 above.
- `Permission denied (publickey)` on the program's machine: sshd does not ask Magvault for this account (step 2), or the key was revoked.
- `command refused by the Magvault gate`: the answer says what the key may read. The server log has the command, under `reader`.
- `This account is currently not available`: the account was shut (`readers remove`). Set it up again.
- `the server is not set up for reader keys`: the mailbox is missing. `magvault readers add magvaultreader` makes it.
- `rrsync error: …`: rsync asked for an option or a path that is not allowed. `--remove-source-files` is one.
