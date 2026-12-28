# SOP: the event folder on the server (server admin)

**Who this is for:** the server's admin, when setting up a server or moving an older one to the event folder (MagStudio's `docs/event-folder.md`).

Status: tested on hardware, 23 December 2026.

## What is where

`event_folder:` in `path.conf` names one folder for every message to and from Magvault. serve makes everything in it.

| Folder | What | Mode | Group |
|---|---|---|---|
| `event_folder/` | | 0755 | serve's own |
| `events/` | event files for outside scripts | 2750 | `magvault-scripts` |
| `inbox/` | only serve may make, rename or remove a folder in it | 0751 | serve's own |
| `inbox/admin/` | the admin's requests | 0700 | serve's own |
| `inbox/producer/` | the producers' requests | 3770 | `magvault-producer` |
| `inbox/<label>/` | one client key's requests, written by the gate | 2770 | as `.clients` (`magvault-spool`) |
| `answers/` | the lists for clients, the heartbeat | 2751 | `magvault-spool` |
| `answers/admin/` | serve's answers to the admin | 0700 | not used |
| `answers/producer/` | serve's answers to the producers | 2750 | `magvault-producer` |
| `answers/<label>/` | serve's answers to one client key | 2750 | as `answers/` |
| `imports/` | what outside scripts offer for Logging | 3770 | as `events/` (`magvault-scripts`) |
| `readers/` | the catalogue for other programs, `share.txt` | 2750 | `magvault-readers` |
| `library/` | the catalogue with the names of people, `share.txt` | 2750 | `magvault-library` |

Card uploads stay in `<mags>/.incoming/.clients/<label>/`. They must be on the mags dataset. An uploaded file is never read as a request.

Every folder above `event_folder` must let these accounts pass (`x`).

## A new server

Nothing to do: the setup writes the line, and serve gives each folder it makes the group of the table, when that group is on the computer and serve's account is in it. The server's package makes both so. On a server set up by hand, make the groups before serve's first start; a folder that is there already keeps the group it has.

`events/` and `imports/` keep serve's own group until outside scripts use them:

```sh
sudo chgrp magvault-scripts <event_folder>/events <event_folder>/imports
```

`readers/` and `library/` get their groups when the first program gets read access (`docs/sop/read-access.md`).

## An older server

An install without the line works as before: requests and answers stay in the hidden folders under `mags/.incoming/`. An upgrade changes nothing by itself. To move it:

1. In the TUI: Settings, `event_folder`, a path such as `/srv/magvault/event_folder`, `Ctrl+S`. (Or `magvault settings set event_folder /srv/magvault/event_folder`.)
2. Close every open Magvault screen on the server. A screen keeps the folders it started with.
   Clients keep working with the old folders until step 3.
3. Restart serve. It answers the requests still waiting, moves the answers and event files, gives each new folder the group of the one it replaces, and removes the old ones. Files keep their times.
4. Look in the log: one `… moved to …` line per folder. A WARN `not moved whole` names what is left and why; serve works with the new folders all the same. A WARN `cannot give … the group` ends with the command for root to run; until then that folder's accounts cannot read it. It comes when the events folder is on another file system and serve's account is not in `magvault-scripts`.

What stays behind:
- **`mags/.incoming/.results` becomes a link** to `event_folder/answers`, so client key lines from before the move keep working. Leave it until every key line comes from the Key module.
- **The old `events:` folder becomes a link** to `event_folder/events`, so a script that watches it keeps working. Change the script to the new path, then remove the link and the `events:` line, which is no longer used.

ACLs set by hand on the old request and answer folders are not copied. Set them again on the new ones. The events folder keeps its own when it is on the same file system.

There is no way back in the app: taking the line out makes serve start with empty old folders, and removes nothing.
