# SOP: zmags, the drive sets for cold storage (server admin)

**Who this is for:** the server's admin.

Status: written from the program. Tried on a server on 27 December 2026: taking a zmag out and importing it, the automatic copies, checking copies, and the screen's copy progress. **Not yet tried there:** making a zmag, freeing space, bringing a cold mag back, replacing a drive and forgetting a zmag.

A zmag is a set of 2 to 12 drives that holds copies of mags. One drive can fail and nothing on it is lost. A zmag is **primary** or **backup**, chosen when it is made.

Everything here is on one screen: open Magvault on the server, then `z` (Zmag manager). `F1` explains the screen. Every action on drives asks for your password.

## What you need

- At least **one primary and one backup zmag**. Then every mag gets two cold copies, on two different zmags.
- Label each zmag and its drives with its name (`zmag-01`) and each drive with its serial number.

## Make a zmag

**The drives you mark are erased.**

1. Plug in the new drives and press `n`. Only empty drives are listed.
2. Mark them with `Space`. Compare the serial numbers with the labels.
3. Magvault proposes a layout for that number of drives. Keep it (`l` changes it).
4. Magvault proposes **primary** or **backup**: the one you have none of, or the one with less room. `←→` changes it. It cannot be changed later.
5. `Enter`, then your password.

A drive that is not listed is named under the list, with the reason.

## Copy mags to a zmag

Magvault does this by itself. Every mounted zmag receives the mags that have no copy on a zmag of its role yet, and checks every file of each copy.

1. Dock the zmag. It shows by itself within a minute of its last drive. (If a drive of it is missing it does not; `i` opens it all the same.)
2. Leave it docked until the copy and the queue at the bottom of the screen are finished.

The left list shows how many zmags hold each mag. Amber means none or one. To copy one mag to a certain zmag yourself, select both and press `c`. A copy that failed is tried again after a day, or at once with `c`.

## Take a zmag out

1. Select it (`←→`) and press `x`. Magvault refuses while a copy or a check is using it.
2. Wait for the message that it is done, then unplug the drives.
3. Keep all the drives of a zmag together. Keep the primary and the backup in different places.

## Free space on the server

A mag may leave the server only when **two different zmags** hold a complete copy.

1. Select the mag and press `e`. It becomes cold. Its folder is still on the server, in the recycle bin.
2. Press `b` for the recycle bin. Mark mags with `Space`.
3. `u` puts them back online. `x` deletes the server's copy: type `yes`, then your password. The zmag copies stay.

## Bring a cold mag back

- **Still in the recycle bin:** `b`, mark it, `u`. Nothing is copied.
- **Deleted from the server:** select it in the Library and press `u`. It says whether there is room and which zmag to dock. Press `Enter`, then dock one: the mag is copied back and checked by itself. `x` on it cancels.

The dashboard also says which zmag to dock.

## Check a zmag

- `v` checks every file of the selected mag's copy. `V` checks every copy on the zmag (press it again to stop).
- A copy that is wrong or missing is marked **suspect** and no longer counts. Copy the mag there again with `c`.
- `p` shows the health of the drives. There, `b` starts a scrub (ZFS reads and repairs the whole pool).

Check a zmag when it comes back after a long time on the shelf.

## Replace a failing drive

This is the same for a drive of a zmag and for one of the server's own, which stand first in the list.

1. `p`. Read which drive is named, and compare its serial number with the label.
2. Plug in a new, empty drive.
3. Select the failing drive and press `n`. Choose the new drive by its serial number. `Enter`, then your password. **The new drive is erased.**
4. The drives rebuild by themselves (resilver). Leave a zmag docked until the screen says it is done. Every copy on it is then checked by itself.

## A zmag that is gone for good

A zmag that was destroyed, lost or wiped still counts as holding its copies until you tell Magvault.

1. Select it (it shows as not plugged in) and press `x`.
2. Type its name.

Its copies stop counting. Dock another zmag of the same role, and the mags are copied again. A cold mag needs its other zmag for that: bring it back online first.

## Never

- Use a `zpool` or `zfs` command on a zmag by hand.
- Format or reuse a drive of a zmag that has not been forgotten.
- Keep only one zmag with a copy of anything you cannot shoot again.
