# Troubleshooting Magvault

**Who this is for:** everyone. Find what you see, then do what it says.

Status: draft, for Magvault 0.1.0 alpha 1, 28 December 2026. The messages are the program's own; the remedies have not all been tried on a server.

## Is my footage safe?

These rules never change.

- **A card is kept** until Magvault says **safe to format**.
- **A mag is good only when it has been checked.** Magvault checks every byte it copies, and says when a copy is damaged.
- **Field drives are emptied only** when every mag on them is on the server. Magvault refuses otherwise.
- **Setting up a server erases only empty drives**, and only after you type the words it shows.

So if something is wrong: keep the card, leave the drives as they are, and ask.

## First

1. **Do not format the card.** While something is wrong, keep it as it is.
2. **Read the whole message.** It usually says what to do. `F1` shows the keys of the screen you are on, and `l` on the dashboard or Ingest opens the log.
3. **Never** rename, move or delete anything in a mag folder to make a problem go away.

## The card

| What you see | What it means | What to do |
|---|---|---|
| `✓ safe to format` | Its mag is on the server, or on both field drives. | You may format it in the camera. |
| `! dumped · keep the card` | It was copied, but not to enough places yet. | Keep it. Connect both field drives or the server, and wait. |
| `○ not dumped` | It has not been copied. | Take it in on Ingest. Do not format it. |
| `No field backup: keep the card until the server confirms.` | There is no field set to copy to. | Connect or prepare both drives, or keep the card until it says safe to format. |
| `Already dumped` | This card, or a copy of it, was taken in before. | Stop unless you mean to have the same files twice. A second time makes a second mag. |
| `… contains no files` | The card is empty, or the wrong volume is chosen. | Check which card is in. Do not format a card you expected to hold footage. |
| `… is a Magvault field backup drive, not a card` | The drive chosen as a card is one of your field drives. | Choose the card. |
| `A file did not copy the same everywhere; nothing was saved. Keep the card.` | A copy differs from the card. | Keep the card. Do not format anything. Try another reader or port, and tell the admin. |
| `… changed while it was being read` | The card was still being written to. Nothing was saved. | Keep the card. Make sure the camera has stopped, then take it in again. |
| `not enough space in …` | This computer is too full for the card. | Connect to the server and leave Magvault open, so that waiting mags leave. |

## Choosing on Ingest

| What you see | What to do |
|---|---|
| The place is not in the list | Type its whole name and pick **(a new place)**. Look at **Did you mean** first. A producer confirms it later. |
| `camera operator … is not on the people list` | Pick "not on the list" and put the name in the mag's Notes. |
| `no valid camera profiles` | Ask the admin to add the camera's profile. |
| The project is closed | Choose an open project, or ask a producer. |

## The field drives

| What you see | What to do |
|---|---|
| `Mount the smaller drive first and prepare it as the first drive.` | Connect the smaller drive first. Its size becomes the size of the set. |
| `second drive not prepared (or not connected)` | Connect the second drive, or prepare it. |
| `the second drive (…) is smaller than the first drive (…)` | The second drive is too small for the set. Use one at least as large, or start a new set with the smaller drive first. |
| `drive is too small` | The drive cannot be a field drive. Use another. |
| `no removable drive found` | Plug the drive in again, then press `r` on Ingest. |
| `… still holds … mags` and all are on the server | Press `c` to empty both drives. |
| `… not yet on the server` | Connect and leave Magvault open. Do not clean or prepare these drives. |
| `… was prepared under another login. It can be read and sent from here, not added to.` | Send its mags as usual. To add cards, use the login that prepared the set. Until then keep the card until it says safe to format. |
| `… was filled under another login and cannot be read from here yet.` | Press `Enter` on the set on Ingest (**Open it for every login**) and give the administrator's password, or connect it once under the login that filled it. |
| `… was sent from here, and its drives do not show that yet.` | Connect it once under the login that filled it, with the server in reach. Then it can be emptied. |
| `… Magvault will not erase it.` | The drive holds something, or belongs to a field set. Read the whole line. Do not erase it another way; use another drive, or ask the admin. |

## The server and the connection

| What you see | What it means | What to do |
|---|---|---|
| `The server is not reached` | This computer cannot get to the server. | Check this computer's network. In the field this is normal: carry on. |
| `The server is not taking mags right now. They wait here, safely. Tell the admin.` | The server answers but cannot take mags in. | Tell the admin. Keep your cards until they say safe to format. |
| `The server does not let this computer in` | This computer's access was taken away or changed. | Ask the admin for a code. Press `s`, then `c`, and type it. |
| `the computer that answers is not the one that let this one in` | Something else answers under the server's name. | If the server was moved or set up again, ask for a new code. If it was not, stop and tell the admin. |
| `this code was not taken` | The code or the server's name is wrong, or the code is older than 15 minutes. | Check both. A code works once. |
| `this code has been used by another computer` | Somebody else used it. | Ask for a new one, and tell the admin. |
| `The clock is … off the server's` | This computer's clock is wrong, so shoot days may be too. | Tell the admin before you take in a card. |
| `The server refused a change` | Something you changed was not saved. The message says why. | `Enter` sends it again, `x` drops it, `Esc` keeps it for later. |

## Logging

| What you see | What to do |
|---|---|
| `being logged by …` | Somebody else has this mag. Wait, or ask them to press `u` to let it go. |
| `The mag is being logged by …` after you made a change | Your change was not saved. Send it again when they are done. |
| `The player started again. Space plays.` | It stopped and came back on the same frame. Press `Space` and go on. |
| `The player stops on this clip. It has been reported.` | Log the clip without the picture if you can, or leave it. The next clip starts the player again. |
| `Logging works without it. Space starts it again.` | The player did not start. Read the line above it, press `Space`, and tell the admin if it stays down. |

## For the administrator

- **A health line on the dashboard:** [Server health](server-health.md) lists each one and what to do.
- **A failing drive, or cold storage:** [Zmags](zmags.md).
- **The screen says `The database is lost` or `The database is damaged`:** [A lost database](lost-database.md). The mags are safe.
- **Somebody cannot get in:** [Who has access](accounts.md).
- **The screen says `Magvault cannot be set up here yet` or `A Magvault was found here`:** nothing was erased. Keep what is there until you know what it is. [Set up the server](set-up-a-server.md) says what to do.
- **Setting up the server stopped half way:** open Magvault again; it goes on from there. See [Set up the server](set-up-a-server.md).

## Still stuck

Write down the message word for word, what you did before it, and the time. Leave cards and drives as they are, and tell the admin.
