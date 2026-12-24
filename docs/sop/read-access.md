# SOP: read access for another program on the server (server admin)

**Who this is for:** the server's admin, who lets a program such as SpeciesNet or the Library read the archive (PLAN.md D36, `docs/app-access.md`).

Status: 24 December 2026. Tested on serval (2be32cc; asking for cold mags at b1b6f1a, `docs/tests/`).

## Before the first one

- The program needs **an account of its own**, without a login shell. Magvault does not make it: `sudo useradd --system --shell /usr/sbin/nologin speciesnet`.
- The account must not be in a group that writes anything of Magvault's. Such an account is refused, with the group's name.
- On ZFS the datasets of `mags`, `proxies` and `bins`, and of the database, the logs and the config, need `acltype=posixacl`: `zfs get acltype`. Datasets made for Magvault have it.
- Every folder above them must let the account pass (`x`). The program's own output names one that does not.

## Give a program access

1. In the TUI: Settings, `a`, then `a` again. Type the account's name.
2. Say whether it may read the names of people. Say no unless the program needs them (the Library does).
3. Type the sudo password. The first time takes longest: every file of the archive gets its entry.
4. Restart the program. It sees the change at its next start.
5. The program finds everything through `<event_folder>/readers/share.txt` (with the names: `library/share.txt`). The popup names the file of the selected program.

On the command line: `magvault readers add speciesnet`, with `--people` for the names.

Check it as the program sees it:

```sh
sudo -u speciesnet cat /srv/magvault/event_folder/readers/share.txt
```

A program on **another machine** gets a reader key instead: `docs/sop/reader-keys.md`.

## Let it ask for cold mags

A mag that is only on a zmag is `cold` in the catalogue. A program may ask for one, if you allow it: Settings, `a`, the account, `c`, the sudo password. Or `magvault readers pulls speciesnet yes`. It is off until then. `c` again takes it away.

The program then has two folders of its own in the event folder: `inbox/<account>/` for its requests and `answers/<account>/` for the answers. It writes one file for each mag:

```sh
# as the program's account
ef=/srv/magvault/event_folder; me=$(id -un); id=$(cat /proc/sys/kernel/random/uuid)
printf 'format: magvault-request/1\nrequest_id: %s\naction: mag-pull\nmag: %s\nreason: %s\n' \
  "$id" "<mag folder>" "species run" > "$ef/inbox/$me/$id.tmp"
mv "$ef/inbox/$me/$id.tmp" "$ef/inbox/$me/$id.req"
sleep 3; cat "$ef/answers/$me/$id.result"
```

- The file must be readable for its group (`umask 022` or `027`), and it is renamed to `.req` only when it is whole.
- The reason is one line, at most 200 bytes, and may be left out.
- `status: ok` names the zmags that hold the mag (`zmag-02 or zmag-04`): any one of them brings it back. A mag that was evicted but is still on the server (`hot & cold`) is online again at once.
- `status: refused` says why, for example: there is no such mag, it is online already, no zmag holds it whole, there is no room for it, 20 of the program's requests wait, or the program may not ask (any more). A program asks for cold mags and for nothing else. The answer has a `project:` line as every answer of serve; here it is empty.
- A program that is refused more than 20 times in a minute is still answered, but the log has only the first 20, and then how many more there were.
- **The program leaves its folder's mode as it is.** It owns `inbox/<account>/`, so it can close it, and then serve cannot read its requests. The health file says `inbox of <account> closed to serve`, and so does Settings, `a`. The log says it once when it closes, and once when serve can read it again. `s` there (or `magvault readers setup`) mends it. Requests sent meanwhile are refused: send them again.
- The Zmag manager and the Dashboard show the request, who asked, and which zmags to dock one of. Dock one, and serve copies the mag back and checks it.
- The program learns that the mag is back from the catalogue (`state` is `online`) or from the event file `mag-pulled`.
- A request that waited 7 days ends. The program may ask again.
- `x` (all read access) takes this right too. Adding the account again does not give it back.

## A mag may have a closed folder

A mag whose card was changed keeps the old card in `.magvault/`, which is closed to other programs. A program that copies whole mag folders leaves it out (rsync: `--exclude=.magvault`), or passes over the error.

## Take it away

Settings, `a`, the account, `x`. Or `magvault readers remove speciesnet`. A program that is running keeps its access until it stops, so stop it. The groups and the entries stay for the other programs. Its right to ask for cold mags goes too; what it asked for already stays asked (Zmag manager, `u`).

## When something is amber

- `readers cannot read all of …`: a folder lost its entry, or a root was changed in Settings. Press `s` in the popup (`magvault readers setup`).
- `readers may still enter …`: the database, the logs or the config folder has no entry that keeps readers out. `s` sets it.
- A WARN `mag … cannot be read by other programs` in the log names one mag. `s` mends that too.

**Names of mags.** Every account on the server can list the names of the mag folders (day, place, camera), here and in the snapshots: `mags/` lets others in so that the upload account reaches `.incoming`. No file in a mag can be read without read access.

What a reader can never do: change, rename or delete anything; read the database, the uploads, the requests, the logs or the config. It can read each mag's `magcard.txt`, which names who ingested the mag and the people logged in it.
