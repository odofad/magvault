# Magvault Design Philosophy

Magvault is built around a few hard principles. Everything else follows from them.

## 1. It is an archive, not an editor
The job is to keep raw camera mags organised, backed up, and findable, then hand people exactly the clips they ask for so they can cut in a real NLE. It never becomes a place where media is changed, renamed, or graded.

## 2. Files are the long-term record
The SQLite database is a fast index. The real source of truth is the files on disk:
- Every mag is a self-describing folder.
- `magcard.txt` holds the manifest and logging.
- ASC MHL sits beside it.
- If the database disappears, the archive can still be understood and rebuilt by hand.

## 3. Hash at ingest, verify every copy
SHA-256 is computed the first time the card is read. Every later copy (field USB, server, zmag) is checked against that hash. A mismatch is an integrity error. Nothing is committed until it matches.

## 4. Terminal-first, keyboard-driven
All core modules are ratatui screens. The system can boot straight into the tool. A mouse-first desktop client may be built later as a sister project beside Magvault, but the terminal version must always be complete and usable on its own.

## 5. Unix users, not application accounts
There are no Magvault logins. The server runs as `magvault` (admin). Today clients share the user `magvaultclient`, and each is known by its own SSH key. Before the first release each person gets a system user of their own, and what they may do follows from its groups. Privileged operations go through one root-owned helper with a password every time. No root login.

## 6. One best way, few choices
Magvault picks the best way and says what it is. A setting or a question is added only when the person's answer really matters, and then it has a default. The app never makes a person type a command that it can run itself; the one exception is bringing back a lost database.

Field backup sets are the example: master + slave must match exactly, sized to the smaller drive, formatted ext4. The operator is not given a dozen options. Prepare and Clean are deliberate, sudo-gated actions. After Clean the set stays valid and ready — no re-prepare. A few rules are hard on purpose because they keep the data consistent: animals come only from the fixed species list, and a closed project takes no new mags.

## 7. Low resource by default
320p proxies are the normal browsing format. Originals stay cold on zmags until explicitly requested. The system is designed to run on modest hardware and off-grid setups.

## 8. Everything is a file
Config is plain text. Logs are daily files. Profiles are `.cam` and `.enc` files. Export cards are plain text. You can `ls`, `rsync`, `cat`, or query with `sqlite3` when the interface is down.

## 9. Safety through process, not through locks
Where a step may be a mistake, Magvault warns and asks, and the person can still go on; the answer is logged. It does not make files immutable. A soft lock comes later in the same way: it will say that a mag was already used on a production, and ask for a reason to use it again. (The hard rules in §6 are about consistent data, not about stopping people.)

## 10. Phase by phase, always usable
Each phase leaves a working terminal system. Nothing is half-built and left broken. Hardware tests on real cards, USB drives and ZFS pools are part of the process, not an afterthought.

## 11. The pool is the server
Everything Magvault keeps on the server lives on ZFS: mags, the database, config, proxies, bins, logs, and a copy of the few system files that must live outside it. Moving the drives to a new machine moves the system: install Ubuntu and Magvault, import the pool, adopt it. ZFS checksums and snapshots carry the integrity; Magvault does not re-implement them. Clients do not need ZFS.

That is the philosophy: a durable, inspectable, keyboard-driven archive that treats the files as the source of truth, verifies every copy, and stays out of the way of the actual edit.
