# Read access for other apps

How to set it up: `docs/sop/read-access.md` (programs on this server) and `docs/sop/reader-keys.md` (programs on another machine).

How another program on the server (the Library sister project, SpeciesNet's script, a backup tool, anything) reads Magvault's catalogue, archives and proxies. Access is through files only, read-only, and the system enforces it: only Magvault writes. Another app can read and copy the data. It cannot change, rename, delete or lock anything of Magvault's.

## 1. The rule

- **Only Magvault writes** to `mags/`, `proxies/`, `bins/`, the database and the catalogue. A reader gets read and list rights and nothing else. The kernel enforces this through file permissions. It does not rely on the app behaving well.
- **Readers never open Magvault's live database.** They read a **catalogue**: a copy of the parts they need, which serve publishes and replaces as a whole file (section 5). A reader cannot lock, slow down or corrupt the database, and the database's schema can change from one phase to the next without breaking anyone.
- **Everything is a file.** Paths come from a small text file, data from the catalogue, media and proxies from the archive itself. There is no socket, server or API to keep running.
- **Data comes back only through imports**. An app that wants to offer results writes an import file, and a person applies it in Logging. It never writes into the archive.

## 2. Who may read

- An app reads under **its own system account**, for example `mvlibrary` or `speciesnet`. The account is in the group **`magvault-readers`**, and that group gives read access to the mags, the proxies, the exports and the general catalogue. A program that needs the catalogue with the names of people (the Library) is also in **`magvault-library`**: a yes of its own for each program.
- **The admin grants access**: the **Access** screen (`k`), `n`, **A program on this server**. It asks for the account name, whether it may read the names of people, and your password. On a program in the list, `e` opens what it may do: `p` gives or takes the names, `c` lets it ask for cold mags or no more (§10b). `x` takes its access away after asking. When the access on a folder is not as it should be, the screen says so, and `s` sets it right. The CLI is `magvault readers`, `magvault readers add <account> [--people]`, `magvault readers remove <account>`, `magvault readers pulls <account> yes|no` and `magvault readers setup`. Each change is logged at INFO (`readers`). The root helper makes the groups and the changes (`readers-add`, `readers-remove`, `readers-pulls`, `readers-setup`), so every change needs your password, as with all root work.
- **The helper refuses** these accounts:
  - root;
  - the account serve runs as;
  - Magvault's client accounts (`magvaultclient`);
  - any member of `magvault-spool`, `magvault-producer`, `magvault-producers`, `magvault-admins` or `magvault-bins` (that one deletes exports).
  
  A reader account can read and nothing else. It should have no login shell.
- A change of group membership takes effect when the app's process next starts. Restart its service.
- **The events folder** is separate: an app that wants events also joins `magvault-scripts`. That group also lets it write import files, each in its own sandbox.
- The reader list goes into the system-file copy, so moving the pool restores it.

## 3. What a reader can see

| Path | What | Reader's rights | Magvault's guarantee |
|---|---|---|---|
| `<event_folder>/readers/share.txt`, also copied to `/run/magvault/share.txt` while serve runs | Where everything is (section 4) | read | Replaced atomically |
| `<event_folder>/readers/catalogue-1.sqlite` | The catalogue (section 5) | read | Replaced atomically, never changed in place |
| `<mags>/<folder>/` | Mag folders: the card's files, `magcard.txt`, `ascmhl/` | read, list | Media, sidecars and the ASC MHL never change after commit. `magcard.txt` is replaced atomically |
| `<proxies>/db/`, `<proxies>/hq/` | 320p and HQ proxies, and photo previews | read, list | A proxy appears only when it is complete, and a replacement is renamed into place |
| `<bins>/<folder name>/` | Exports: whole mag folders | read, list | Copies verified against the MHL. `exportcard.txt` is replaced atomically. An export appears only once complete. People on the Samba share may delete exports, so an export can disappear |
| `/run/magvault/health` | The health file | read (0644, open to everyone) | Rewritten every 60 s |

Readers cannot see:
- the database (`db/`);
- the config folder, including keys, client files and `users.txt`;
- the catalogue with the names of people, unless the account is in `magvault-library`;
- requests and their answers (`event_folder/inbox/`, `event_folder/answers/`) and uploads in progress (`mags/.incoming/`);
- the logs;
- `.magvault/` inside a mag (card backups, internal);
- folders being cleared or sealed (`mags/.clearing-*`, `mags/.sealing-*`).

**Names in the mag card.** A mag's `magcard.txt` is part of the mag, so every reader can read it. It names who ingested the mag, and the people logged in its clips. Only the catalogue keeps names apart.

**How it is enforced.** The access rules:
- `mags/`, `proxies/` and `bins/` carry a POSIX ACL entry `group:magvault-readers:r-x`, and a matching default entry that new files and folders inherit;
- A mag has a `.magvault/` folder once its card was changed: the card before the last change is kept there, one only. A mag that is pulled back comes with what its zmag copy has. Its card is written again only if something in the database changed since the copy was made.
- A mag that a client uploaded keeps files of the upload account in it (`2770`/`660`). One that was pulled back is serve's own throughout (`750`/`640`), as if it was ingested on the server. Readers read both, by the ACL.
- `mags/.incoming`, its `.clients` and each client's upload folder there have the default entry too (`getfacl` shows it). It is what makes a new mag readable the moment it is committed. It opens no upload: `mags/.incoming` itself is shut to readers, so nothing below it can be reached;
- `mags/.incoming`, `db/`, the logs, the config folder and each mag's `.magvault/` carry an entry that gives the group **nothing**. It keeps readers out even where the folder's mode lets everyone in;
- `event_folder/readers/` is owned by serve's account with group `magvault-readers`, and `event_folder/library/` with group `magvault-library`: folders 2750, files 0640.

The helper sets the entries itself: no `setfacl` is needed. It opens each folder below the one before and never follows a link, so nothing planted in an upload can lead it elsewhere. The folders must be the ones of the account that runs Magvault, given by their full path. The `readers` group's entry never widens what another group holds.

ZFS has to support ACLs for this: `acltype=posixacl` (and `xattr=sa`, for speed) on these datasets. Without it the helper stops and says so. `magvault readers setup` sets the entries on existing folders again. serve sets the entry on each mag it commits or pulls back, and a mag it cannot do that for is a WARN. `magvault readers` and the popup name a folder that readers cannot read, or could still enter.

## 4. Finding things: `share.txt`

Format `magvault-share/1`. One `key: value` per line, in this order:

```text
format: magvault-share/1
catalogue: /tank/magvault/event_folder/readers/catalogue-1.sqlite
mags: /tank/magvault/mags
proxies: /tank/magvault/proxies
bins: /tank/magvault/bins
events: /tank/magvault/event_folder/events
health: /run/magvault/health
```

- Readers ignore keys they don't know. A key's meaning never changes within `/1`.
- serve writes the file at start; a root changed in Settings is used from the next start too. `readers/share.txt` names the general catalogue, `library/share.txt` the fuller one. `/run/magvault/share.txt` is a copy of the general one at a well-known place, open to everyone, there while serve runs. An app that starts while serve is stopped reads the one in its folder.
- A server without an event folder publishes nothing.

## 5. The catalogue

A SQLite file that serve builds from the live database and replaces as a whole. It is the list of what exists. Readers query it as they like.

**How serve publishes it**
- serve looks every 2 seconds whether anything changed: the database, the locations and people lists, the camera profiles, the mag folders present. If so it builds the catalogue in a hidden file from one read transaction of the live database, so the copy is consistent. Then it syncs the file, sets mode 0640 and renames it to `catalogue-1.sqlite`. The file is never changed after the rename.
- A build that would hold the same as the published file is thrown away, so the file and its `generation` change only when there is something new to read.
- At least 5 seconds lie between two builds, and five times as long as the build took. 2,000 mags with 600,000 files take about 2 seconds.
- If a build fails, serve logs a WARN, keeps the old catalogue and tries again. After 10 minutes of failing, the health file has the problem line `catalogue not updating`.

**How a reader opens it**
- Read-only, with the file marked unchanging: `file:/…/catalogue-1.sqlite?mode=ro&immutable=1` as a SQLite URI. Opened this way SQLite takes no locks and needs no journal or `-shm` file. Since the file is never written after the rename, this is safe.
- A reader that holds the file open keeps its version until it closes it. To see a newer catalogue it opens the file again: when the file's inode changes, or on an inotify `IN_MOVED_TO` for the name in its folder.
- `meta.generation` grows by one with each new file (it starts at 1 again only if both copies were lost). A reader can store it to know which catalogue its own index came from.

**Schema `magvault-catalogue/1`**

Paths are relative to the root they belong to. UUIDs are the keys and never change. Times are UTC ISO 8601. A value not known is empty text, or NULL for a number.

| Table | Columns |
|---|---|
| `meta` | `key`, `value`: `format` (`magvault-catalogue/1`), `generation`, `built_at`, `magvault_version`, `content` (serve's own) |
| `projects` | `uuid`, `name`, `kind` (real / temp / unassigned), `status` (open / closed), `season`, `created_at`. A temp project merged into another is left out |
| `mags` | `uuid`, `folder`, `display_name` (in its primary project), `shoot_day`, `location`, `camera` (the profile's id), `kind` (video / photo / mixed), `file_format`, `gamma`, `gamut`, `state` (online / hot_and_cold / cold / pulling), `size_bytes`, `file_count`, `logging_complete` (0/1), `ingested_at`, `primary_project_uuid`, `camera_operator` (a person's id; fuller copy only, empty in the general one), `logging_edited` (0/1: changed after it was marked complete), `mixed_cameras` (0/1), `notes` (made at ingest). A mag still arriving, or failed, is left out |
| `mag_projects` | `mag_uuid`, `project_uuid`, `number` (MagNN), `display_name` (the mag's name in that project), `position` (the order it joined them) |
| `files` | `mag_uuid`, `path` (relative to the mag folder), `size`, `sha256`, `role` (media / sidecar / other), `clip_uuid` (empty if the file is not a clip) |
| `clips` | `uuid`, `mag_uuid`, `path`, `kind` (video / photo), `duration_ms`, `fps` (a number or a fraction; `i` at the end: interlaced), `width`, `height`, `audio_channels`, `description`, `rating` (1–5), `slow_motion` (0/1), `number` (fixed in its mag), `name` (the readable name: `Wildlife_Lion_Wide_014`, or `Clip_014` when it is not logged; the general copy leaves a person out of it), `type`, `size`, `location` (empty: the mag's), `notes` (one per line), `slow_motion_set` (auto / yes / no), `recorded_fps`; for a photo `files` (`RAW + JPEG`), `taken_at` (the camera's own clock, `2026-11-27T06:41:12`), `burst` (the number of its burst's first photo; NULL: none) and `camera_settings`. A photo has no duration, frame rate or audio; its `width` and `height` are as it is shown, upright |
| `clip_movements`, `clip_animals` | `clip_uuid`, `position` (the order picked), and `movement` or `species_id` |
| `clip_people` (fuller copy only) | `clip_uuid`, `position`, `person_id` |
| `notes` (fuller copy only) | `mag_uuid`, `clip_uuid` (empty: on the mag), `position`, `at`, `by`, `text` |
| `claims` (fuller copy only) | `mag_uuid`, `holder`, `name` (who is logging it, for people), `since`, `until` (UTC; void once past). In the general place, read the files in `claims/` |
| `imports` (fuller copy only) | `mag_uuid`, `source`, `created`: the import files that wait (§10c) |
| `import_values` (fuller copy only) | `mag_uuid`, `source`, `clip_uuid`, `species_id`, `confidence` (0–100; NULL when the tool does not say) |
| `species` | `id`, `name`, `scientific`, `other_names` and `other_ids` (between `; `), `retired` (0/1: no longer picked, kept for old clips) |
| `project_species` | `project_uuid`, `species_id`, `clips` (how many have it) |
| `logging_values` | `field` (type / size / movements, and `photo_type`: the types of a photo), `value`, `label`, `key`, `position`: the fixed values |
| `proxies` | `clip_uuid`, `kind` (320p, or `preview`: a photo's JPEG, 1024 px on the long side), `path` (relative to the proxies root), `status` (done / queued / failed / missing) |
| `copies` | `mag_uuid`, `zmag`, `role` (primary / backup), `status` (complete / suspect / copying / failed), `verified_at` |
| `exports` | `name` (the folder in `bins`), `mag_uuid`, `state` (queued / pulling / checking / copying / done / failed) |
| `locations` | `name`, `retired` (0/1). A location has no id: its name never changes |
| `people` (fuller copy only) | `id`, `name` |

**Added within `/1` with the features that fill them:**

| With | What |
|---|---|
| HQ proxies | `proxies.kind` hq |

**Two copies:** the **general** copy (`event_folder/readers/`, for outside tools such as SpeciesNet) leaves out the names of people: no `people`, `clip_people`, `notes`, `claims` or imports, and no person in a clip's `name`. The **fuller** copy (`event_folder/library/`, for the Library and for clients, which need the people list to log) has them. Both have the same schema otherwise.

Not in the catalogue:
- keys, client labels and accounts;
- who did what (`ingested_by`, `taken_in_by`, change history by person), except who wrote a note (fuller copy only);
- request spools and job queues;
- pending events;
- drives SMART calls failing;
- pool GUIDs;
- project logs.

**Versioning.** Within `/1`, tables and columns may be added, and readers ignore those they don't know. Nothing is removed or renamed, and nothing changes its meaning. A breaking change is `/2`, published as `catalogue-2.sqlite` next to `catalogue-1.sqlite` for at least one release, and `share.txt` names both until `/1` goes. The schema is written up in `docs/formats.md` when it is built.

## 6. Reading and copying mags

Copying a mag is reading files under `mags/` and copying them, with any read-only tool (`cp`, `rsync` without its delete or move options, the app's own code). The rules:

1. **Find mags through the catalogue**, never by listing `mags/`. A folder that is not in the catalogue is not committed, and dot folders are Magvault's.
2. **Only mags in state `online` or `hot_and_cold` are on the server.** A `cold` mag is only on zmags. An app with the right may **request a pull-back** itself (section 10a), otherwise it asks the admin.
3. **Verify every copy** against `files.sha256`, or against the C4 hashes in `ascmhl/manifest.mhl`. Throw away a copy that does not match, and report it.
4. **A file can disappear**: a mag in the recycle bin is cleared by the admin. Treat "no such file" as the mag having gone cold, and read the catalogue again. A file already open stays readable until it is closed (the space is freed then), so don't hold mag files open for days.
5. **What can change in a mag folder:** only `magcard.txt` (logging), and only by an atomic replace, so a reader sees the old card or the new one, never half of one. Media, sidecars and the ASC MHL are fixed at commit. A mag folder is never renamed.
6. **Fast copies.** Copying into a dataset on the same pool can be a ZFS block clone (`cp --reflink=auto`, `copy_file_range`), where the pool's OpenZFS has block cloning on. The copy takes seconds and no extra space, and it is still the app's own copy: changing it never touches the archive. Otherwise it is a normal copy. Verify either way. Hard links to archive files are not possible: they would be on another dataset, and Ubuntu's `protected_hardlinks` refuses links to files the app does not own.
7. The app copies into **its own place**, a dataset or folder that the admin gives it. Readers have no write rights anywhere in Magvault's roots, so nothing can go there.

## 7. Proxies

- A clip's proxy is at `<proxies>/<proxies.path>`, and `proxies.status` says whether it is there. Magvault keeps making 320p proxies (and photo previews) for every committed mag, for apps like this.
- Proxies are written as a hidden `.<name>.partial` and renamed when complete. A re-encode replaces a proxy the same way. Ignore dot files.
- Proxies are derived files: no MHL, no SHA-256 in the catalogue. They can be made again from the mag.

## 8. Staying current

- **For an index** (the Library sister project): read the catalogue again when it is replaced (section 5). That is the whole interface. There are no events to miss and nothing to replay.
- **For a script that reacts** (SpeciesNet): watch the events folder. `mag-committed` and `proxies-done` carry the mag's folder. Read the files, and send any results back as an import file.
- **For a monitor**: the health file.

## 9. Safety layers

0. **The archive is not on the network**: `mags`, `proxies`, `db`, config and `share` are never shared over Samba or NFS. serve checks that `sharesmb` and `sharenfs` are `off` on those datasets. If one is on, that's a problem line in the health file and on the dashboard. Only the export drop folder (`bins`) is on Samba.

1. **Permissions** (the rule): readers have `r-x` and nothing more. They never own a file and are never in a group that writes. The kernel refuses every write, rename, delete or permission change.
2. **The helper's refusals** (section 2) keep an account that can write from being made a reader.
3. **No shared live state**: readers never open the live database, so a slow, broken or hostile reader cannot block serve or damage its data.
4. **Snapshots** (decided 18 December 2026, built 23 December 2026; how to: `docs/sop/snapshots.md`): a systemd timer takes a ZFS snapshot of `mags` and `proxies` every night (`magvault-auto-YYYYMMDD-HHMMSS`, UTC), both at one instant when they are on one pool, and keeps the 7 newest. Committed media never change, so a snapshot costs nearly nothing, and a mistake by anyone, root included, can be undone. Space freed by clearing a mag from the recycle bin comes back when the last snapshot holding it goes (up to 7 days), or sooner with **Free snapshot space**:
   - The Dashboard has a row for the space the snapshots hold (`usedbysnapshots`) and the age of the newest. It is amber when a pool has less than 10% left, when the timer is not set up, when the last nightly run failed, and when it was more than 2 days ago. After an admin freed them all it is not amber.
   - **Free snapshot space** (admin, server): Dashboard, `f`, or `magvault snapshots clear`. It first shows what each choice frees ("older than 3 days: 410 GB", "all: 1.2 TB", from a dry run without root), then destroys what the admin chose, through the helper with your password.
   - It touches only `magvault-auto-…` snapshots of `mags` and `proxies`: never the database's (they are the restore points), never one made by hand, never a held one. The helper does not take the caller's word for the datasets: they are in `/etc/magvault/snapshots.conf`, which only root writes (`snapshots-setup`, with the password). It refuses a folder with a database in it.
   - Never automatic: a person decides. The recycle bin's Clear says how much the snapshots hold and where to free it.
   - What the pool gets back is about a tenth less than the number shown, so the screens say "about".
   - A reader has the same rights in a snapshot as in the archive, so it can read a cleared mag until the last snapshot of it goes.
5. **Writes back only through imports**: a separate folder and group, with every value checked by serve and applied by a person.

## 10. Limits and open points

- **Magvault's own upload account.** The camera folders inside a mag a client uploaded belong to the upload account (`magvaultclient`). That account could change them, because a file's owner can always change its modes. It is not an outside app: it sits behind the gate's forced command and never gets a shell. But strictly, "only Magvault writes" today means "only Magvault's accounts". So each mag is **sealed** at commit: serve moves the upload into `mags/.sealing-<folder>` (0700, its own) first and checks it there, so nothing can change between the check and the commit. The folder becomes 0750 as it is renamed into place. The files still show the upload account as their owner, but no path leads that account to them. An upload with a file of more than one link is refused. A mag pulled back from a zmag is sealed as it comes back. Snapshots taken before a server had sealing still hold the open folders; an admin who minds removes them.
- **Names of people** (who ingested or logged a clip): left out of the general catalogue; the fuller copy has them, in its own folder and group (MagStudio `docs/event-folder.md`). Built.

## 10a. Apps on another machine

**The archive is never shared over Samba or NFS**. A program on another machine (SpeciesNet on the CUDA machine, the Library's server side on a remote proxy machine) copies the same files a local reader reads, with **read-only rsync over SSH**.

- **Reader keys:** a new kind of key in the Keys module (Settings → Keys, `magvault keys`). Each has a label, is revocable and is logged like a client key.
- **One shared account,** `magvaultreader`, for all reader keys, as `magvaultclient` is for client keys. It is in `magvault-readers`. Each key has its own forced command: the gate in reader mode for that key. No shell, no forwarding, no terminal.
- **Per key, a list of folders it may read**, from a fixed set: the catalogue and `share.txt`, mags, proxies, exports, events. The gate allows only an rsync **sender** (read) rooted in one of them, with no delete or write options, as `rrsync -ro` does. Everything else is refused and logged.
- **Per key, rights to write**, both off by default:
  - **imports:** send import files into the key's own import sandbox;
  - **pull requests:** ask for a cold mag to be pulled back (below).
- **Load:** one transfer at a time per key, always. An **optional bandwidth cap** per key (none by default), which the gate adds to rsync (`--bwlimit`).
- **The reader verifies** every copy against `files.sha256`, as a local reader does (§6).
- **Network:** the local network or a VPN, keys only.
- **The one sshd change:** a `Match User magvaultreader` block, as for `magvaultclient`.

How it works:

- **The path starts with the folder's word:** `rsync magvaultreader@<server>:mags/<folder>/`. The words are `catalogue` (with `share.txt`), `catalogue-people` (the same with the names of people), `mags`, `proxies`, `exports` and `events`. `share.txt` names the server's own paths; a remote program uses the words instead.
- `ssh magvaultreader@<server> folders` lists what the key may read.
- **The gate** finds the folder, takes its word off, adds the limit and a timeout of 30 minutes without a byte, and hands the rest to `rrsync -ro <folder>`. rrsync checks every option and path again. The environment is empty.
- **All that a key may do is on its own line for sshd,** as the account cannot enter the config folder. So a change holds from the next login.
- **The account** `magvaultreader` is made by the root helper the first time (`magvault readers add magvaultreader`; or `s` on the Access screen, which says that it is needed). It has no password and no home. Its shell is `/bin/sh`, which SSH needs to run a forced command. `readers remove` makes it `nologin`, and from then on `authorized-keys` gives sshd no reader key.
- **The names of people need two yeses:** the account's and the key's.
- **Events:** the account has a read entry on `events/` through its own group. It does not join the events' group, whose members may write imports.
- **The one place it writes** is its mailbox, `event_folder/inbox/.reader-keys/<label>/`: its lines for the server log (module `reader`) and the lock for one copy at a time. serve reads the lines as text and limits them per minute.
- The gate looks first whether what was asked for is there and open, and says so in its own words. Every refusal is in the log with its reason and the command.
- serve removes a revoked key's mailbox folder when its last copy has ended.
- A copy that already runs goes on to its end after the key is revoked. `sudo pkill -u magvaultreader` stops it.
- The right to ask for cold mags is §10b. A key cannot send import files yet; a program on the server can (§10c).

## 10b. Pull requests for cold mags

An app may ask for a cold mag to be pulled back itself. The request goes into the program's own folder in the inbox and is a request like any other (`magvault-request/1`).

- **The request is a file**, one per mag: `action: mag-pull`, `mag:` (the mag's folder) and, if the app wants, `reason:`. Who asked is taken from the folder and the file's owner (a local account) or from the key, never from its content.
  - A local program writes it into `event_folder/inbox/<account>/` and reads the answer in `answers/<account>/`. `docs/sop/read-access.md` has the commands.
  - A program on another machine says `ssh magvaultreader@<server> pull <mag folder> [reason]`. The gate writes the request into the key's folder in the mailbox, waits up to 30 seconds and passes the answer on.
- **The right is per account or key**, off by default: the Access screen, `e` on the program: `c` for a local account, a tick for a key.
  - A local account's right **is its folder in the inbox**. Only the root helper can make it (`readers-pulls`), as `inbox/` is closed to every other account. The account must still have read access when it asks.
  - A key's right is `pulls=yes` in `reader-keys.txt`. The gate looks, and serve looks again.
- **serve checks** each request: the mag is known and not online, a zmag holds a whole copy, the asker has fewer than **20** requests waiting, and the server has room for the mag beside the others already asked for. A refused request is answered and logged with the reason, and its file goes. Asking twice for one mag is one request. serve takes nothing but `mag-pull` from a program.
- **Accepted requests are queued** as an export's cold pulls are. The Zmag manager and the Dashboard show them with who asked and **which zmag to dock**. When that zmag is docked, the pull runs like any cold pull, each file checked against its SHA-256. The admin can cancel a request (Zmag manager, `u`; `magvault zmags cancel`).
- A request waiting more than **7 days** expires (logged).
- **The asker learns** from the catalogue (`state`: `pulling` while it is copied back, then `online`) and from the event `mag-pulled` with the mag folder and everyone who asked. Pulled mags go cold again by the usual rules.
- Answers stay for 7 days: a program cannot remove serve's files.
- When the right is taken away, what the program asked for already stays in the queue.

## 10c. Import files: offering values for Logging

A program on the server may offer the animals it found in a mag's clips. A person decides.

- **Its account is in `magvault-scripts`,** which lets it write in `event_folder/imports/`. It cannot change or remove another program's files there. It needs read access (§2) as well, for the catalogue and the proxies.
- **One file per mag,** `<source>--<mag folder>.txt`, in the format `magvault-import/1` (`docs/formats.md`). Write it as `.<name>`, then rename it. The clip's path and the animals' ids are in the catalogue (`clips.path`, `species.id`).
- **serve checks it within seconds.** A file with a mistake is renamed `….refused`, and the server's log says what is wrong. An animal that is not on the species list is passed over.
- **A person takes it in Logging:** a clip's animals with `y`, or the whole mag's at once with `i` on the server (`magvault logging import <mag>`). Values are only added. What a person logged is never replaced.
- **The file is removed** when the whole mag's is applied, else after 30 days. A newer file with the same name takes its place. To take an offer back, remove the file.
