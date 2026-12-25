# SOP: the export drop folder on Samba (server admin)

**Who this is for:** the server's admin, who sets up and runs Samba. Magvault does not configure Samba. It sets the permissions on its export folder for the group `magvault-bins` (`magvault bins grant`), and checks that the archive is not shared.

Status: draft, 22 December 2026. Try it on a test server before relying on it.

## The rule

**Only exports go on Samba.** Never share `mags`, `proxies`, the database, the config or `share`, by Samba or NFS, under any name. People get footage as exports. If one of those datasets has `sharesmb` or `sharenfs` on, Magvault reports it as a problem.

## One share for the family

The family's programs share **one** Samba share, "Exports", at `/srv/exports`, with a folder per program (MagStudio `docs/server-layout.md` §4, locked):

```text
/srv/exports            the share "Exports" (the family's dataset; nothing writes in it directly)
/srv/exports/magvault   Magvault's whole-mag exports: its `bins` root
/srv/exports/library    the Library's clip exports (the Library sister project)
```

The installer, when it comes, will make these datasets and point Magvault's `bins` there. **Until then**, `bins` stays where `path.conf` says: share that folder the same way, with its own `path`.

## Accounts and the group

Run these once, as root:

```sh
sudo groupadd magvault-bins            # who may take Magvault's exports
sudo usermod -aG magvault-bins <person>
sudo smbpasswd -a <person>             # their own Samba password
```

Then, as the admin (the account serve runs as):

```sh
magvault bins grant
```

It gives the group `magvault-bins` read and delete on the bins folder, with a default entry, so every export folder Magvault makes there inherits it (a POSIX ACL; it needs the `acl` package and a filesystem with ACLs, `acltype=posixacl` on ZFS). The exports already in the bins get it too: their folders read and delete, their files read only (and 0640). A folder without an export card Magvault reads (an old clip-list export) is named and left as it is. Files Magvault copies in later get the group's entry as read only too (not only through the ACL mask), so no later `chmod` or mask change gives the group write. It says what it did. When something is missing (the group, `setfacl`, ACLs on the filesystem) it says what to do and exits with an error. Run it again after that is fixed; running it twice changes nothing more.

- Each person has their own system account, in `magvault-bins`, with a Samba password. Give it no login shell unless the person needs one for something else.
- **Never** give Samba access to Magvault's own accounts: the account serve runs as, `magvaultclient`.
- Someone leaving: `smbpasswd -x <account>`, and remove them from `magvault-bins`.

## The share

In `/etc/samba/smb.conf`:

```ini
[global]
   server min protocol = SMB3
   map to guest = never
   restrict anonymous = 2

[Exports]
   path = /srv/exports
   valid users = @magvault-bins
   read only = no
   browseable = yes
   follow symlinks = no
   wide links = no
   inherit acls = yes
   veto files = /.DS_Store/._*/.exporting-*/
   delete veto files = yes
   vfs objects = fruit streams_xattr
   fruit:metadata = stream
   fruit:veto_appledouble = yes
```

Until then, point `path` at the `bins` folder from `path.conf` instead. When the Library's folder comes, add its group to `valid users` (`@magvault-bins @<library group>`); each program's folder carries only its own group's ACL, so people see only the folders they may use.

Check it with `testparm`, then reload Samba (`systemctl reload smbd`).

What the settings do:
- `valid users` lets only the groups in.
- `read only = no` is needed for deleting. Files stay unchangeable: Magvault makes them 0640 and owns them, and the group's ACL entry is masked to read on files.
- `inherit acls` keeps the permissions on anything created there.
- `veto files` hides exports still being built (`.exporting-*`) and keeps macOS's `.DS_Store` and `._*` files out. `fruit` stores Mac metadata in extended attributes instead.
- `follow symlinks` and `wide links` set to `no` keep the share inside its folder.

## Using it

- An export appears only when Magvault has copied every mag on it and checked every file against its SHA-256. Until then it is hidden (`.exporting-<name>`); Export bins and `magvault bins` show it as being built.
- People copy an export to their machine, then may delete it, or a mag in it, from the share when done. Magvault looks every 10 minutes: a deleted export is listed as `removed`, one with a mag missing or a file altered as `changed`.
- Exporting under the name of a removed export brings it back, with the mags exported then.
- The look compares names, sizes and dates. To have every file's hash checked, press `v` in Export bins or run `magvault exports check <export>`.
- Don't put your own files in the share. It is a drop folder, not storage, and Magvault ignores anything that isn't an export.
- To export more, the admin uses the Library (`e`, `E`) or `magvault exports`. A mag exported again is checked, and copied again if it was deleted or changed. Nobody exports by copying files into the share.

## Checks

- `magvault status` and the dashboard show a problem if an archive dataset is shared.
- After any Samba change: from a Mac and a Windows machine, connect as a test user. Check you can open and copy an export, delete a test export, and **cannot** change a file in it.
