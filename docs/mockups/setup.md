# Setting up a server

> How the setup's screens look, as built (PLAN.md D68). The planner's drawings and the review are on Forgejo issue 34. `magvault` opens them by itself on a computer that has the package `magvault-server` and no settings.

The panels are 116 wide and stand in the middle at any size.

## 1. The drives, and the one typed yes

```text
 MAGVAULT   Set up this server                                                                     anna    step 1 of 2
  ╭─ A new Magvault ─────────────────────────────────────────────────────────────────────────────────────────────────╮
  │                                                                                                                  │
  │  Magvault is not set up on this server yet. It found seven empty drives and will use them like this:             │
  │                                                                                                                  │
  │        drive                                    size   serial                                                    │
  │  ▶ [x] ST16000NM000J                         16.0 TB   ZL2A1B7K                                                  │
  │    [x] ST16000NM000J                         16.0 TB   ZL2A1C03                                                  │
  │    [ ] WDC WD40EFAX                           4.0 TB   WX12D80               left out: another size              │
  │    …                                                                                                             │
  │                                                                                                                  │
  │  Not shown: the drive Ubuntu is on, and drives that already hold something.                                      │
  │                                                                                                                  │
  │  Room for your footage   about 62.1 TB                                                                           │
  │  Safety                  any two of the six drives may fail and nothing is lost                                  │
  │  What goes there         all that Magvault keeps: the mags, the proxies, the database and the settings           │
  │                                                                                                                  │
  │  ! The six marked drives will be erased. This cannot be undone.                                                  │
  │                                                                                                                  │
  │  To go on, type  erase 6 drives  and press Enter:  ▏                                                             │
  │                                                                                                                  │
  │  Zmags, the drive sets for cold storage, are made later, in the Zmag manager.                                    │
  │                                                                                                                  │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 ↑↓ move   Space leave a drive out, or take it in   Enter go on   F1 all keys   Esc leave, nothing changed
```

- There is no layout to choose: two drives mirror each other, of three one may fail, of four or more two.
- Space chooses until a word is begun, and is a letter of the words after that. The words follow the number of marked drives.
- Enter asks for the person's own password in a popup, once.
- The drives' own health is not in the list: only root can read it. It is checked after the password and before anything is erased. A failing drive is then marked `[-]`, and the words are typed again.
- Fewer than two empty drives of one size: the panel says so and offers only `r look again`.
- A drive that is another one by the time the password is given (its size or serial differs): nothing is erased, and the list is shown afresh with a line that says so.

Something that would stop the setup later is said here, in place of the drives, and no words are asked for (D85):

```text
  ╭─ Magvault cannot be set up here yet ─────────────────────────────────────────────────────────────────────────────╮
  │                                                                                                                  │
  │  ! Something is already kept at /srv/magvault: a drive is mounted there, and it holds files (1.2 TB, the newest  │
  │    from 3 May 2025).                                                                                             │
  │                                                                                                                  │
  │  Magvault does not write over it, move it or delete it.                                                          │
  │                                                                                                                  │
  │  If it is not needed here, take it away from that place, then press r.                                           │
  │                                                                                                                  │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 r look again   Esc leave, nothing changed
```

- The same panel comes when something got in the way after the first screen: it is looked at again after the password, before a drive is touched.
- What Magvault cannot look into may be footage: the line says so, and the last sentences are "Find out what it is before anything else." and "Enter and your password look inside. Nothing is changed by looking." Then the panel that fits comes. A folder too large to count at once is treated the same.
- Footage that Magvault took in is no obstacle: the panel is then "A Magvault was found here", says to keep it, and never to take it away.

## 2. The list that ticks

```text
  ╭─ Setting up ─────────────────────────────────────────────────────────────────────────────────────────────────────╮
  │                                                                                                                  │
  │  Everything is done.                                                                                             │
  │                                                                                                                  │
  │  ✓  The drives are joined into one pool                   about 62.1 TB · any two drives may fail                │
  │  ✓  The folders Magvault needs are made                   mags, proxies, database, settings, exports, logs       │
  │  ✓  The settings, the profiles and the database are made                                                         │
  │  ✓  Snapshots are taken by themselves                     every night, seven are kept; the database every hour   │
  │  ✓  Other computers can be let in later                                                                          │
  │  ✓  This server has an administrator                      anna                                                   │
  │  ✓  Magvault runs, now and whenever this computer starts                                                         │
  │  ✓  A last check of everything                                                                                   │
  │                                                                                                                  │
  │  Magvault is ready.  Enter opens the dashboard.                                                                  │
  │                                                                                                                  │
  │  Two things are still to do there:                                                                               │
  │    1  Add the people who will dump cards and log                                                                 │
  │    2  Make the first two zmags, so every mag gets its two cold copies                                            │
  │                                                                                                                  │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
```

- A step that did not work is red with its reason under it. Enter tries again from there.
- Esc, or closing the window, lets the running step end. The next start of `magvault` says that a setup was begun, erases nothing, and goes on.

## 3. An older server

Opened by itself where Magvault was set up by hand (`docs/sop/set-up-a-server.md`).

```text
 MAGVAULT   Update this server                                                                                anna
  ╭─ An older Magvault ──────────────────────────────────────────────────────────────────────────────────────────────╮
  │                                                                                                                  │
  │  This server's Magvault was made by an older version. Magvault will copy the database, bring it up to date, and  │
  │  change the few settings that the new version needs.                                                             │
  │                                                                                                                  │
  │  The settings move to the place a new server keeps them. No mag moves. Clients wait a minute meanwhile, and go   │
  │  on by themselves.                                                                                               │
  │                                                                                                                  │
  │  You will be this server's administrator: anna.                                                                  │
  │                                                                                                                  │
  │  Enter goes on.                                                                                                  │
  │                                                                                                                  │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
```

Then the password, and the list:

```text
  │  ✓  This server can be brought up to date                 no mag moves                                           │
  │  ✓  This server has an administrator                      anna                                                   │
  │  ✓  The database is copied, and its update tried          it works                                               │
  │  ✓  The settings are brought up to date                   3 changed                                              │
  │  ✓  The settings move to where a new server keeps them    a note stays at the old place                       │
  │  ✓  Snapshots are taken by themselves                     every night, seven are kept; the database every hour   │
  │  ✓  The new Magvault runs in the old one's place                                                                 │
  │  ✓  A last check of everything                                                                                   │
  │  ✓  The proxies are brought up to date                    made again in the background                           │
```

## 4. Opening Magvault afterwards

An administrator types `magvault` and gives the password they log in with (the bridge of D68, until Phase 10). Anybody else is told, in one line, that the person who set the server up opens it.

## 5. Drives from another server

Opened by itself when the drives of a Magvault server are plugged into a computer that has none yet. First the pool's name; Enter and the password look inside, read only. Then:

```text
  ╭─ A Magvault was found on the drives ─────────────────────────────────────────────────────────────────────────────╮
  │                                                                                                                  │
  │  These drives hold a Magvault that ran on another server. Nothing on them was changed by looking.                │
  │                                                                                                                  │
  │  Pool            6 drives · healthy                                                                              │
  │  Last ran on     vault2 · until 24 Dec 2026 18:02                                                                │
  │  Holds           1204 mags · 14 projects · 9 clients · 41.0 TB free of 58.0 TB                                   │
  │  Made by         Magvault 0.9.2 · this is 0.9.4, which brings the database up to date                            │
  │                                                                                                                  │
  │  Enter makes this server its new home:                                                                           │
  │                                                                                                                  │
  │    ·  the pool is opened here                                                                                    │
  │    ·  its files are given to the accounts of this computer, so the clients' keys work as before                  │
  │    ·  the system files Magvault needs are made here again                                                        │
  │    ·  the database is copied, then brought up to date                                                            │
  │    ·  Magvault starts                                                                                            │
  │                                                                                                                  │
  │  No mag is changed, moved or copied.                                                                             │
  │                                                                                                                  │
  │  ! vault2 must not use these drives again while they are here.                                                   │
  │                                                                                                                  │
  │  Not what you want?  n sets up a new, empty Magvault on other drives. These drives are then left alone.          │
  │                                                                                                                  │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 Enter use this Magvault here   n a new one instead   F1 all keys   Esc leave, nothing changed
```

The password is not asked again. The list then ticks as in §2, with "The pool is opened here", "Its files are given to the accounts of this computer" and "The database is copied, and brought up to date" in the place of the first three lines, and "Everybody has their access again" after the administrator's line: who may log in, with what, is as it was (PLAN.md D72).

When the SSH settings of the computer let in only the accounts they name, the step for the other computers says so and the setup goes on; the dashboard keeps it under "Still to do" until a code can be made:

```text
  │  !  Other computers can be let in later                   not yet                                                │
  │     the SSH settings of this server let in only the accounts they name. Add mg_* and magvault-join to            │
  │     AllowUsers in /etc/ssh                                                                                       │
```
