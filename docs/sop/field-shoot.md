# SOP: a field shoot with Magvault

**Who this is for:** everyone who takes a Magvault client into the field, and the producers and admins who prepare the shoot.

**Why it matters:** every card becomes a mag, and the mag's folder name is fixed for good. It carries the shoot day, the location, the camera and what the card holds: `20250520_Maasai-Mara_FX6_video_<uuid>`. A location can only be picked from the list the client brought from the server, so **the list must be right and synced before the team leaves**.

Status: draft, 21 December 2026, for the owner's review. Matches Phase 7 as built (PLAN D37, D39, D40). Ships with the package from Phase 9 (D21).

## 1. Before heading out (at base, connected to the server)

**Producer or admin, on the server**

1. **Locations:** every place the team will shoot is on the locations list. Check the spelling now, because it goes into folder names forever (letters, digits and `-`, at most 24; a space becomes `-`). Add places with `l` in the Project manager, Ctrl+L in Settings, or `magvault locations add <name>`. A place that is only a guess today still goes on the list. A spare name costs nothing; a missing one stops ingest. A wrong name is never renamed: retire it (`r`, or `magvault locations retire`) and add the right one.
2. **Project:** the shoot's project exists and is open. Check its Job card: FPS and the other requirements.
3. **Cameras:** every camera going out has a camera profile with the right short name (`FX6`, `A7S3`; at most 12 characters). The short name goes into folder names; ingest refuses a profile without one.
4. **People:** the crew (every camera operator) and any planned interviewees and presenters are on the people list (`l` in the Project manager, or `magvault people add <name>`). Ingest asks for the camera operator of each card from that list. A misspelt name can be corrected later (`c`, or `magvault people correct`): everything that names the person follows.

**Each operator, on each client**

5. **Connect and open Magvault.** The dashboard must show the server as **ready**.
6. **Check the client's lists:**
   - locations and people: synced **today**, and every location and crew member of the shoot is on the lists. `magvault locations` and `magvault people` show the names, how many, and when the client last synced them; Ingest's pickers show the same names;
   - the shoot's project is in the project list.
7. **Nothing left over:** no mags pending from the last shoot (`magvault status`: nothing waiting for the server). If there are, sync them now.
8. **Field backup set:** master and slave are both mounted and shown as valid (`magvault usb status`). If the set still holds mags that are all on the server, Clean it.
9. **Space:** check the staging bar on the Ingest screen. There must be room for at least a day of cards.
10. **Clock:** the time on the Ingest screen is right. Shoot days are worked out from the card's dates and confirmed against it.

**If any check fails, fix it before leaving.** In the field there is no server to fix it from.

## 2. In the field (every card)

1. **Card straight from the camera into the client.** Never mount a card on a Mac (or anything else) first.
2. **Ingest:** choose the project, the location, the camera and the camera operator. Check the shoot day. If the operator isn't on the list, pick "not on the list" and say who in the mag's Notes.
3. **Read the full folder name before you confirm** (the TUI's pull bar, the command line's summary). It cannot be changed afterwards.
4. **Targets:** staging and the field set (both drives).
5. **Wait for the ingest to finish, verified.** The card shows yellow (dumped here) or green (on the server). Only then may the card be formatted in the camera.
6. **A location isn't on the list:** stop. Don't pick a "near enough" name. Keep the card untouched and switch to another card. Contact base so a producer or admin adds the location on the server, then connect and sync before ingesting that card. Ingest refuses a location that isn't on the list anyway.
7. **Logging is done at base**, by the loggers. In the field, only note what they won't know: who someone is, what an animal was, where exactly. Put it in the clip's or the mag's **Notes**. Never type a name into another field. A person or species not on the list goes in Notes, and the logger adds it to the list later.

## 3. Back at base

1. **Connect, then sync** (Ingest, or `magvault sync`). Wait until every mag shows green (on the server).
2. **Field set:** Clean it only once every mag on it is on the server. Magvault refuses otherwise.
3. **Staging** clears itself once each mag has two backups (the server plus the field set).

## Never

- Rename, move, add or delete anything inside a mag folder: on the client, on a field drive or on the server.
- Mount a camera card on a Mac before ingest.
- Format a card that isn't yellow or green.
- Use another location name because the right one is missing.
- Prepare a field drive that still holds mags not yet on the server. Magvault refuses this too.
