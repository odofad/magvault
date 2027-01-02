# SOP: a new server, an older one brought up to date, or drives moved to another (server admin)

**Who this is for:** the person who sets the server up. They need an account of their own on it that may administer the computer (Ubuntu's first account may).

Status: tried on a virtual machine, 27 December 2026; not yet on hardware.

## A new server

1. Install Ubuntu 26.04 on its own drive. Plug in the empty drives for the archive.
2. Install the packages `magvault` and `magvault-server`.
3. Type `magvault`. It opens its setup: the drives it found, how much room that makes, and what may fail.
4. Type the words it shows (`erase 6 drives`), press Enter, and give your password.
5. When every line is ticked, Enter opens the dashboard.

**"Magvault cannot be set up here yet"** comes in place of the drives when something would stop the setup later on. Nothing was changed, and no drive was erased. It has a line for each thing:

- **Something is kept at `/srv/magvault` or `/srv/exports`,** where the archive and the exports go: files, a drive that is mounted there, or a line in `/etc/fstab` that mounts one there. Find out what it is first, above all when the line says that it may be footage: Enter and your password then look inside, and nothing is changed by looking. If it is not needed on this computer, unmount it or move it, take its line out of `/etc/fstab`, and press `r`.
- **An account is missing.** Install the package `magvault-server` again.
- **The settings for logging in over the network have a fault.** `sudo sshd -t` names the file and the line.

**"A Magvault was found here"** means that the files at that place are an archive of Magvault, without the settings that belong to it. Keep it: it may be the only copy. For a new Magvault beside it, have it mounted at another place first.

If the screen says `the drives changed since they were shown`, nothing was erased. Look at the list once more, then type the words again.

A drive that holds something is never listed. If the setup stops, type `magvault` again: it goes on where it stopped, and erases nothing again.

## An older server

For a server that was set up by hand, before the packages.

1. Install the packages `magvault` and `magvault-server`. The old Magvault keeps running.
2. Type `/usr/bin/magvault`, this once by its full path: `magvault` alone is still the old one.
3. It says who will be this server's administrator. From your own login that is you. From the account `magvault` it is the person who administers this computer; when there are several, it asks. Use your own login if it finds nobody.
4. Enter, and give the password of **the account you are logged in as**, also when somebody else was named as administrator. The list ticks:
   - The database is copied, and the update is tried on that copy first.
   - A client key labelled `admin` or `producer` gets `-client` behind its name. The 320p profiles get the sound of 48k a channel, unless somebody gave them another number than the old 128k.
   - Proxies are always H.264, 8-bit. A profile that made them in another format becomes a file for people, under its own name; `hevc-hq` becomes `default-hq`. The log has a line for each.
   - The settings move to `/srv/magvault/config`, where a new server keeps them. They were in the home folder of `magvault`, which nobody who is let in may enter, so nobody could log. The old place leads to the new one, and a note there says so. Settings that are on a drive of their own, or in a folder that belongs to somebody else, stay where they are, and the step says so.
   - A server from before 23 December 2026 gets its event folder, `/srv/magvault/event_folder`, which letting a computer in needs. The old folders for requests, answers and events move there; a link stays where the events were. An ACL that somebody set by hand on the old events folder does not come along.
   - The datasets of the mags, the proxies and the event folder get `acltype=posixacl` where it is off, as it is on a server set up by hand: letting a person in needs ACLs there. So does the dataset of the settings when these stay where they are. The datasets of the database, the logs and the exports, and the pool itself, stay as they are. Programs on other computers that read the archive need ACLs on those too: [Read access](read-access.md).
   - The nightly snapshots, and the hourly ones of the database where it is a dataset of its own.
   - The old service, program and sudo rule are moved to `/var/backups/magvault`, and the package's take their place.
   - Proxies from before 24 December 2026 are made again in the background.

No mag is changed or moved, nor are the proxies and the database. Clients wait a minute during the move, and go on by themselves. sshd gets one new file, `/etc/ssh/sshd_config.d/61-magvault-accounts.conf`, as a new server has it: it is for the accounts of the people and computers that are let in, and for no other. Your own login and the clients of before stay as they are. Magvault changes no other file of sshd's; when one of them keeps the new accounts out, the last step says which line to change. The clients' own lines keep working too: they name `/usr/local/bin/magvault`, which points at the new program from then on.

It refuses, and changes nothing, when the mags, the proxies or the database are not on ZFS, when Magvault runs there as another account than `magvault`, when the database is of a newer version, and when the mags, the proxies or the event folder are where no ACL can be kept: on the pool itself with `acltype` off, on a dataset with `xattr=off`, or on a file system without ACLs. It names the folder and the reason.

It says "Magvault is ready" only when another computer can be let in. When it says "not yet", the reason stands under "Other computers can be let in"; the server itself runs. For that step Magvault tries out an ACL in each of these folders.

The last step names any folder that others may not enter and that holds the uploads, the event folder or the proxies.

The last check stops the update only for something new. What was wrong before, such as mags without two zmag copies, stands beside it and on the dashboard.

A server that was updated before the settings moved too says so when Magvault is opened, and takes the same steps once more. One without an administrator asks who runs it. One that was updated without getting an event folder gets it by hand: [The event folder](event-folder.md).

## The drives moved to another server

When the server broke, or a new one takes its place.

1. Shut the old server down if it still runs, and take all the drives of the pool out. It must not use them again while they are in the new one.
2. On the new computer: Ubuntu 26.04 on a drive of its own, and the two packages.
3. Plug the drives in, all of them, and type `magvault`. It says that a Magvault was found. Enter and your password show what it holds: compare the name of the old server and the number of mags.
4. Enter. When every line is ticked, the dashboard opens.

No mag is changed, and everybody who had access has it again, with the same rights. If something else is mounted below the archive's folders, it keeps its own owners, and a line names it. Three things are not on the drives:

- **The server's own SSH key.** A client that finds another computer in the old server's place gives it nothing, and says so. Give the new server the old one's address, then let each computer in again with a new code (`k`, then `c`).
- **The administrators' passwords.** The one who did the move is an administrator; the others type a new password (`k`, then `p`).
- **The access of programs that read the archive.** Access (`k`) gives it again.

A pool that a server set up by hand was on is not taken over this way; Magvault says so and leaves it alone.

## Afterwards

Type `magvault` and give your own password. You are its administrator. The same password is asked for every action on the drives.

The dashboard shows a block "Still to do" with the two things that are left: let the first computer in (`k`), and make the first two zmags (`z`). It goes away when both are done.
