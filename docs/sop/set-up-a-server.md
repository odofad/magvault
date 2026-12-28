# SOP: a new server, an older one brought up to date, or drives moved to another (server admin)

**Who this is for:** the person who sets the server up. They need an account of their own on it that may administer the computer (Ubuntu's first account may).

Status: tried on a virtual machine, 27 December 2026; not yet on hardware.

## A new server

1. Install Ubuntu 26.04 on its own drive. Plug in the empty drives for the archive.
2. Install the packages `magvault` and `magvault-server`.
3. Type `magvault`. It opens its setup: the drives it found, how much room that makes, and what may fail.
4. Type the words it shows (`erase 6 drives`), press Enter, and give your password.
5. When every line is ticked, Enter opens the dashboard.

A drive that holds something is never listed. If the setup stops, type `magvault` again: it goes on where it stopped, and erases nothing again.

## An older server

For a server that was set up by hand, before the packages.

1. Install the packages `magvault` and `magvault-server`. The old Magvault keeps running.
2. Type `/usr/bin/magvault`, this once by its full path: `magvault` alone is still the old one.
3. Enter, and your password. The list ticks:
   - The database is copied, and the update is tried on that copy first.
   - A client key labelled `admin` or `producer` gets `-client` behind its name. The 320p profiles get the sound of 48k a channel, unless somebody gave them another number than the old 128k.
   - The nightly snapshots, and the hourly ones of the database where it is a dataset of its own.
   - The old service, program and sudo rule are moved to `/var/backups/magvault`, and the package's take their place.
   - Proxies from before 24 December 2026 are made again in the background.

No mag is changed, and every folder stays where it is. sshd's files are not touched: the lines for the clients name `/usr/local/bin/magvault`, which points at the new program from then on.

It refuses, and changes nothing, when the mags, the proxies or the database are not on ZFS, when Magvault runs there as another account than `magvault`, and when the database is of a newer version.

## The drives moved to another server

When the server broke, or a new one takes its place.

1. Shut the old server down if it still runs, and take all the drives of the pool out. It must not use them again while they are in the new one.
2. On the new computer: Ubuntu 26.04 on a drive of its own, and the two packages.
3. Plug the drives in, all of them, and type `magvault`. It says that a Magvault was found. Enter and your password show what it holds: compare the name of the old server and the number of mags.
4. Enter. When every line is ticked, the dashboard opens.

No mag is changed, and everybody who had access has it again, with the same rights. Three things are not on the drives:

- **The server's own SSH key.** A client that finds another computer in the old server's place gives it nothing, and says so. Give the new server the old one's address, then let each computer in again with a new code (`k`, then `c`).
- **The administrators' passwords.** The one who did the move is an administrator; the others type a new password (`k`, then `p`).
- **The access of programs that read the archive.** Access (`k`) gives it again.

A pool that a server set up by hand was on is not taken over this way; Magvault says so and leaves it alone.

## Afterwards

Type `magvault` and give your own password. You are its administrator. The same password is asked for every action on the drives.

The dashboard shows a block "Still to do" with the two things that are left: let the first computer in (`k`), and make the first two zmags (`z`). It goes away when both are done.
