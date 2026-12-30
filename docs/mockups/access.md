# Access and Welcome

> **Words that changed since this was drawn (28 December 2026):** the screens say **joined the old way** where the drawings say key of before; `Tab` goes to a person's computers, where `x` takes away one; programs that read are on this screen too.

Drawn from the screens as built (28 December 2026), after the workflow planner's pages, which the designer approved (Forgejo issue 34). Rules and reasons: PLAN.md D72 and `docs/audits/phase10-design-review.md`. Empty rows are left out here; the screens fill 120x36 and 150x42.

Access is the administrator's (`k` on the server's dashboard). It replaced the Key module. Welcome opens on a client that has no server yet, and with `c` in This computer.

## Access: who has access

```text
 MAGVAULT   Access                                                                                    admin   ● running
╭─ Access ───────────────────────────────────────────────────────────╮╭─ Sipho Ncube ──────────────────────────────────╮
│                                                                    ││                                                │
│   People                                                           ││ Sipho Ncube                                    │
│ ▶ Sipho Ncube               producer       1 computer              ││                                                │
│                                                                    ││ May          dump cards and log                │
│   Shared computers                                                 ││              manage projects (producer)        │
│   Field cart                               1 computer              ││                                                │
│                                                                    ││ Computers    sipho-laptop                      │
│   With a key of before                                             ││                                                │
│   dit-cart-a                                                       ││ Since        28 Dec 2026                       │
│                                                                    ││ Account      mg_sipho_ncube                    │
│   Programs that read                                               ││                                                │
│   speciesnet                archive · on this server               ││ c another computer                             │
│   cuda                      catalogue                              ││ e change what they may do                      │
│                                                                    ││ x take their access away                       │
│ 2 with access · 1 key of before                                    ││   Their logging and notes stay.                │
╰────────────────────────────────────────────────────────────────────╯╰────────────────────────────────────────────────╯
 n let in   c computer   e change   x take away (asks)   F1 all keys   Esc dashboard
```

A group without anybody in it is not shown. Somebody who has gone is not on the list; the record keeps them, so that nobody else gets their number.

## Access: somebody new (`n`)

The right pane asks who comes, picked with `↑↓` and `Enter`:

```text
╭─ Let in ───────────────────────────────────────╮
│                                                │
│   Who comes?                                   │
│                                                │
│   ▶ A person                                   │
│     with their first computer                  │
│                                                │
│     A computer that several people use         │
│     a field cart                               │
│                                                │
│     A program on another machine               │
│     it reads what you tick, and changes nothing│
│                                                │
│     A program on this server                   │
│     it reads the archive, and changes nothing  │
╰────────────────────────────────────────────────╯
```

Then it is the form:

```text
╭─ A person ─────────────────────────────────────╮
│                                                │
│ Name                                           │
│╭──────────────────────────────────────────────╮│
││ Sipho Ncube▏                                 ││
│╰──────────────────────────────────────────────╯│
│                                                │
│ May also                                       │
│   [ ] manage projects (producer)               │
│   [ ] run this server (admin)                  │
│                                                │
│ Everyone may dump cards and log.               │
│                                                │
│  Enter Make the code   Esc Cancel              │
╰────────────────────────────────────────────────╯
```

A shared computer has a name only. The administrator's password is asked once, before the code.

## Access: the code, and the computer that comes

The code has the whole screen, as it is read out to somebody.

```text
╭─ Let in · Sipho Ncube ───────────────────────────────────────────────────────────────────────────────────────────────╮
│                                                                                                                      │
│  On the new computer, open Magvault and type these two lines:                                                        │
│                                                                                                                      │
│      Server    archive  (or 10.0.0.5)                                                                                │
│                                                                                                                      │
│      Code      KUDU RIVER 4821 MOPANE                                                                                │
│                                                                                                                      │
│  The code works once, for 15 more minutes.                                                                           │
│                                                                                                                      │
│  ●  Waiting for the computer of Sipho Ncube …                                                                        │
│                                                                                                                      │
│  When it comes, this screen shows its name and three words. The other screen shows the same three.                   │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 Esc back (the code stops working)
```

```text
╭─ Let in · Sipho Ncube ───────────────────────────────────────────────────────────────────────────────────────────────╮
│                                                                                                                      │
│  ✓  sipho-laptop has come.                                                                                           │
│                                                                                                                      │
│      river · anvil · sunbird                                                                                         │
│                                                                                                                      │
│  Does the screen of Sipho Ncube show the same three words?                                                           │
│                                                                                                                      │
│  Enter yes, let it in   Esc refuse it                                                                                │
│                                                                                                                      │
│  ! Not the same: somebody else had the code. x refuses it.                                                           │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
```

Then `✓ sipho-laptop is let in, for Sipho Ncube.`, or why nobody was. `Enter` counts only a second after the words are shown. Leaving the screen, or closing it, ends the code.

## Access: a program

One on this server is an account that is there already: `n` asks for its name and whether it may read the names of people, `e` opens what it may do (`p` the names, `c` asking for cold mags), `x` takes its access away. When the access of the programs is not as it should be, a line above the list says what is wrong, and `s` sets it right with the password.

One on another machine has a key. Its form works on the key in the right pane: its name, the folders it may read, whether it may ask for cold mags, a speed limit, and a public key pasted or a pair made here. The private half of a pair is shown once, with the list narrowed so that its lines stay whole; `w` writes it to a file and `u` to a USB drive. `Esc` before that discards it and revokes the public key.

## Access: an administrator's password (`p`)

Only on an administrator: nobody else needs one. After `e` made somebody an administrator, the note names this key.

```text
╭─ Their own password ───────────────────────────╮
│                                                │
│ Sipho Ncube types a password here, for running │
│ this server. Nobody else needs to know it.     │
│                                                │
│ New password    ••••••••                       │
│ The same again  ••••••▏                        │
│                                                │
│  Enter Go on   Esc Cancel                      │
╰────────────────────────────────────────────────╯
```

Eight letters or more. Then the administrator who is logged in types their own, in the usual popup.

## Access: one lost computer (Tab, then `x`)

`Tab` moves the cursor to the person's computers in the right pane. `x` there takes away only the one it is on:

```text
│ Take sipho-laptop of Sipho Ncube away?         │
│                                                │
│ They keep sipho-desk.                          │
│ What still runs on the server is ended; the    │
│ ones they keep connect again by themselves.    │
│ All logging and notes stay.                    │
│                                                │
│  Enter take it away   Esc cancel               │
```

When it is their only computer the question says that this takes their access away. An administrator can take a computer of their own away, but not their access.

## Access: take it away (`x`)

```text
│ Take their access away?                        │
│                                                │
│ None of their computers can log in any more:   │
│ sipho-laptop.                                  │
│ What still runs on the server is ended.        │
│ All logging and notes stay.                    │
│                                                │
│  Enter take it away   Esc cancel               │
```

Nobody takes away their own access or their own admin right, and the last administrator stays.

## Welcome, on the new computer

```text
╭─ Welcome ────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│                                                                                                                      │
│                     This computer is not connected to a Magvault server yet.                                         │
│                                                                                                                      │
│                     Ask the person who runs the server for a code, then type both lines here.                        │
│                                                                                                                      │
│                      Server                                                                                          │
│                     ╭──────────────────────────────────────────────────────────────────────────╮                     │
│                     │ archive                                                                  │                     │
│                     ╰──────────────────────────────────────────────────────────────────────────╯                     │
│                      Code                                                                                            │
│                     ╭──────────────────────────────────────────────────────────────────────────╮                     │
│                     │ kudu river 4821 mopane                                                   │                     │
│                     ╰──────────────────────────────────────────────────────────────────────────╯                     │
│                                                                                                                      │
│                     ✓  The server is found.                                                                          │
│                                                                                                                      │
│                     ●  Waiting for its administrator to let this computer in.                                        │
│                        Tell them these three words:                                                                  │
│                                                                                                                      │
│                           river · anvil · sunbird                                                                    │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 Esc stop
```

Then `✓ This computer is let in.` and `Enter  Go on`, to the dashboard. `Esc` before a code is typed works without a server for now. A code that was not taken says so under the two lines, which stay as they were typed.

With `c` in Settings the screen says which server the computer has, with that name filled in; `Esc` goes back and changes nothing. A computer whose key is not taken any more says so on its dashboard and names this way.

## Not built yet

- The planner's columns "last here" and "invited".
