# SOP: the export drop folder on Samba (server admin)

**Who this is for:** the server's admin, who sets up and runs Samba. Magvault does not configure Samba. It creates the group `magvault-bins`, sets the permissions on `bins`, and checks that the archive is not shared (PLAN D38).

Status: draft, 18 December 2026. Applies from Phase 8. Test it on serval before relying on it.

## The rule

**Only `bins` goes on Samba.** Never share `mags`, `proxies`, the database, the config or `share`, by Samba or NFS, under any name. People get footage as exports. If one of those datasets has `sharesmb` or `sharenfs` on, Magvault reports it as a problem.

## Accounts

- Each person has their own system account, in the group `magvault-bins`, with a Samba password (`smbpasswd -a <account>`). Give it no login shell unless the person needs one for something else.
- **Never** give Samba access to Magvault's own accounts: the account serve runs as, `magvaultclient`, or the `mg_*` users (from Phase 10).
- Someone leaving: `smbpasswd -x <account>`, and remove them from `magvault-bins`.

## The share

In `/etc/samba/smb.conf`, with the path from `bins:` in Magvault's `path.conf`:

```ini
[global]
   server min protocol = SMB3
   map to guest = never
   restrict anonymous = 2

[magvault-exports]
   path = /tank/magvault/bins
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

Check it with `testparm`, then reload Samba (`systemctl reload smbd`).

What the settings do:
- `valid users` lets only the group in.
- `read only = no` is needed for deleting. Files stay unchangeable, because Magvault makes them 0640 and owns them.
- `inherit acls` keeps Magvault's permissions on anything created there.
- `veto files` hides exports still being built (`.exporting-*`) and keeps macOS's `.DS_Store` and `._*` files out. `fruit` stores Mac metadata in extended attributes instead.
- `follow symlinks` and `wide links` set to `no` keep the share inside `bins`.

## Using it

- People copy an export to their machine, then may delete it from the share when done. Magvault notices: the export shows as removed in Export bins, and is logged.
- An export appears only when Magvault has finished it and checked every file. Until then it is hidden.
- Don't put your own files in the share. It is a drop folder, not storage, and Magvault ignores anything that isn't an export.
- To export more, ask the admin in Magvault. Nobody exports by copying files into the share.

## Checks

- `magvault status` (from Phase 8) and the dashboard show a problem if an archive dataset is shared.
- After any Samba change: from a Mac and a Windows machine, connect as a test user. Check you can open and copy an export, delete a test export, and **cannot** change a file in it.
