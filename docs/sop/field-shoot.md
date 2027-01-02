# SOP: a field shoot with Magvault

**Who this is for:** everyone who takes a Magvault client into the field, and the producers and admins who prepare the shoot.

**Why it matters:** every card becomes a mag, and the mag's folder name is fixed for good. It carries the shoot day, the place, the camera and what the card holds: `20250520_Maasai-Mara_FX6_video_<uuid>`. A place is picked from the list the client brought from the server, so **have the list right before the team leaves**. A place nobody expected can still be typed at Ingest.

Status: draft, 21 December 2026.

## 1. Before heading out (at base, connected to the server)

**Producer or admin, on the server**

1. **Places:** every place the team will shoot is on the places list. Check the spelling now, because it goes into folder names forever (letters, digits and `-`, at most 24; a space becomes `-`). Add places with `l` in Projects, Ctrl+L in Settings. A place that is only a guess today still goes on the list. A spare name costs nothing. A wrong name is never renamed: retire it (`r`) and add the right one.
2. **Project:** the shoot's project exists and is open. Check its Job card: FPS and the other requirements.
3. **Cameras:** every camera going out has a camera profile with the right short name (`FX6`, `A7S3`; at most 12 characters). The short name goes into folder names; ingest refuses a profile without one.
4. **People:** the crew (every camera operator) and any planned interviewees and presenters are on the people list (`l` in Projects). Ingest asks for the camera operator of each card from that list. A misspelt name can be corrected later (`c`): everything that names the person follows.

**Each operator, on each client**

5. **Connect to the server, connect the field drives and open Magvault.** The dashboard shows **Ready for the field**, and every line must have its tick:
   - the server answers;
   - projects, places and people were fetched today;
   - nothing waits from the last shoot;
   - there is room for at least a day of cards on this computer;
   - the clock is right (shoot days are worked out from the card's dates and confirmed against it);
   - the field drives are both there and empty.

   A line without its tick says what to do. Where the field drives still hold mags that are all on the server, `c` empties them.
6. **Look for the shoot's own names:** its project, its places and its crew are in Ingest's lists. Magvault knows that the lists are fresh, not which places the team is going to.

**If any check fails, fix it before leaving.** In the field there is no server to fix it from.

## 2. In the field (every card)

1. **Card straight from the camera into the client.** Never mount a card on a Mac (or anything else) first.
2. **Ingest:** choose the project, the place, the camera and the camera operator. Check the shoot day. If the operator isn't on the list, pick "not on the list" and say who in the mag's Notes.
3. **Read the full folder name before you confirm** (the TUI's pull bar, the command line's summary). It cannot be changed afterwards.
4. **Targets:** the arrows (`→`) must be at staging and at the field set (both drives). Magvault picks them itself; if the field set has no arrow, its line says why.
5. **Wait for the ingest to finish, verified.** Then look at the card on the Ingest screen:
   - **green, "safe to format":** the card may be formatted in the camera. Magvault dumped it, and its mag is on **both field drives** or on the **server**;
   - **yellow, "keep the card":** do not format it. A copy on the computer alone is not enough;
   - **red:** it has not been dumped.
6. **A place isn't on the list:** type its whole name in Place and pick **(a new place)**. Look at **Did you mean** first, so that one place does not get two spellings. A producer confirms or merges it at base.
7. **Logging is done at base**, by the loggers. In the field, only note what they won't know: who someone is, what an animal was, where exactly. Put it in the clip's or the mag's **Notes**. Never type a name into another field. A person or species not on the list goes in Notes, and the logger adds it to the list later.

## 3. Back at base

1. **Connect and leave Magvault open.** It sends the waiting mags by itself. Wait until every mag shows green (on the server).
2. **Field set:** Clean it only once every mag on it is on the server. Magvault refuses otherwise.
3. **Staging** clears itself once each mag has two backups (the server plus the field set).

## A field set and more than one login

A field set belongs to the login that prepared it: the account you were in at the computer when the drives were prepared.

| | The login that prepared the set | Any other login, also on another computer |
|---|---|---|
| Add cards to the set | Yes | No |
| See its mags and send them to the server | Yes | Yes |
| Empty it (`c`), once every mag is on the server | Yes, with the administrator's password | Only once the drives themselves show every mag as sent |

**Under another login** Magvault says `Field set <label> was prepared under another login. It can be read and sent from here, not added to.` The card can still be copied to this computer and sent to the server. The set is not one of its places, so keep the card until it says safe to format.

**A set that is still closed.** Drives filled with an older version may say `Field set <label> was filled under another login and cannot be read from here yet.` Either:

- press `Enter` on the set in Targets on Ingest (**Open it for every login**) and give the administrator's password; or
- connect both drives once under the login that filled them, and open Magvault there. It opens the set by itself.

**Before emptying a set that was sent from another login:** connect it once under the login that filled it, with the server in reach. Magvault asks the server about each mag and marks the drives. No footage is sent twice. Until then Magvault refuses to empty it from the other login.

## Never

- Rename, move, add or delete anything inside a mag folder: on the client, on a field drive or on the server.
- Mount a camera card on a Mac before ingest.
- Format a card that does not say "safe to format".
- Use another place's name because the right one is missing: type the right one as a new place.
- Prepare a field drive that still holds mags not yet on the server. Magvault refuses this too.
