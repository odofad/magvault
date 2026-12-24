# SOP: reader keys for programs on another machine (server admin)

**Who this is for:** the server's admin, who lets a program on another machine copy from the archive: SpeciesNet on the CUDA machine, the Library's server side, a backup tool (PLAN.md D36, `docs/app-access.md` §10a). A program on the server itself needs no key: `docs/sop/read-access.md`.

Status: 24 December 2026. Tested on serval, on 24 December through serval's own sshd (the report of `61c51dd` in `docs/tests/`). **The sshd part (step 2) is done only when the owner says so:** serval has it; elever not yet.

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

   With `UsePAM yes` (Ubuntu's default) each login also starts a session for the account, as for any other: `loginctl` shows it, and `/run/user/<uid>` is there until about a minute after the last login ended. It gives the key nothing. sshd has no switch for it per account.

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
rsync -a --exclude=.magvault magvaultreader@server:mags/<folder>/ ./<folder>/
```

- Every path starts with the folder's word. Paths from `share.txt` or the catalogue are the server's own: `<mags>/<folder>` is `mags/<folder>` here.
- **One copy at a time for each key.** A second one is refused with `one transfer at a time`; try again later.
- **`--exclude=.magvault` belongs in every copy of a mag.** A mag whose card was changed keeps the old card in `.magvault/`, which is closed to other programs. Without the option every file arrives, but rsync ends with status 23.
- Copy mag by mag. For all of `mags/` at once, add `--exclude='/.*'`: uploads and other folders of Magvault's own are closed too.
- Check every copy against `files.sha256` in the catalogue.
- A copy that was broken off frees the key within a few seconds. rsync keeps no half file: that file starts over. With `--partial` it goes on where it was.
- A copy that gets no byte through for 30 minutes is ended. The log says `no byte went through for the time allowed`.
- rsync's `-s` (`--secluded-args`, `--protect-args`) is not taken: it hides the path from the gate. Leave it out; some builds of rsync have it on by default, and `--no-s` turns it off.

## Ask for a cold mag

A key that may (Key module, `e`: tick *may ask for cold mags*, below the folders; `magvault keys set cuda --pulls yes`) asks with:

```sh
ssh magvaultreader@server pull <mag folder> species run
```

The words after the folder are the reason, one line, and may be left out. The answer is `ok …` with the zmags that hold the mag, any one of which must be docked, and exit status 0; or the reason why not, with status 3. Status 1 and `no answer from serve in time` mean that serve is not running: the request waits for it. When the mag is back, the catalogue says `online`, and there is an event file `mag-pulled` (a key with `events`). At most 20 requests of a key wait at a time, each for 7 days.

## Change or take away

- `e` on the key changes its folders, its limit, and whether it may ask for cold mags (`magvault keys set cuda --folders mags`). It holds from the next login.
- `x` revokes it (`magvault keys revoke cuda`). A copy that runs goes on to its end; `sudo pkill -u magvaultreader` stops it, and every other reader key's with it.
- `magvault readers remove magvaultreader` shuts all reader keys out at once.

## When something is wrong

- `reader keys cannot log in: magvaultreader has no read access`: step 1 above.
- `Permission denied (publickey)` on the program's machine (or `(publickey,password)`, where sshd takes passwords from other accounts; `magvaultreader` has none, so no password lets anybody in): sshd does not ask Magvault for this account (step 2), the key was revoked, or the account was shut (`readers remove`): `magvault keys` says which.
- `Connection closed by …`, or every login from the program's machine fails, yours too: sshd has shut that machine out for a while, because a program there tried a wrong or revoked key again and again (`PerSourcePenalties`, on by default from OpenSSH 9.8). It is over by itself, after 15 seconds to 10 minutes. sshd's log says `activating … penalty … failed authentication`. Let the program wait longer between its tries (a minute), and stop one whose key was revoked: it also shuts out the client uploads from that machine.
- `magvaultreader may not read the names of people yet`: the key has `catalogue-people`, the account has no yes for it. Settings, `a`, then `p` on it. Until then `folders` lists it as `closed:`.
- `… is not on the server`, `… is closed to other programs`: the path is wrong, or it is one of Magvault's own folders.
- rsync ends with status 23: some files could not be read. Is `--exclude=.magvault` there?
- `command refused by the Magvault gate`: the answer says what the key may read. The server log has the command, under `reader`.
- `the server is not set up for reader keys`: the mailbox is missing. `magvault readers add magvaultreader` makes it.
- `rrsync error: …`: rsync asked for an option or a path that is not allowed. `--remove-source-files` is one. The log line ends with the whole command.
