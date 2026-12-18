# SOP: a field shoot with Magvault

**Who this is for:** everyone who takes a Magvault client into the field, and the producers and admins who prepare the shoot.

**Why it matters:** every card becomes a mag, and the mag's folder name is fixed for good. From Phase 7 that name carries the shoot day, the location and the camera (`20250520_Maasai-Mara_FX6_…`). A location can only be picked from the list the client brought from the server, so **the list must be right and synced before the team leaves**.

Steps marked *(Phase 7)* apply once Phase 7 is built. Until then, skip them.

Status: draft, 18 December 2026, for the owner's review.

## 1. Before heading out (at base, connected to the server)

**Producer or admin, on the server**

1. **Locations** *(Phase 7)*: every place the team will shoot is on the locations list. Check the spelling now, because it goes into folder names forever. Add places in the Project manager (producer) or in Settings → Logging setup (admin). A place that is only a guess today still goes on the list. A spare name costs nothing; a missing one stops ingest.
2. **Project:** the shoot's project exists and is open. Check its Job card: FPS and the other requirements.
3. **Cameras:** every camera going out has a camera profile on the server with the right short name (`FX6`, `A7S3`). *(Phase 7: the short name goes into folder names.)*

**Each operator, on each client**

4. **Connect and open Magvault.** The dashboard must show the server as **ready**.
5. **Check the client's lists:**
   - *(Phase 7)* locations: synced **today**, and every location of the shoot is on the list. Open Ingest's location picker and look;
   - the shoot's project is in the project list.
6. **Nothing left over:** no mags pending from the last shoot (`magvault status`: nothing waiting for the server). If there are, sync them now.
7. **Field backup set:** master and slave are both mounted and shown as valid (`magvault usb status`). If the set still holds mags that are all on the server, Clean it.
8. **Space:** check the staging bar on the Ingest screen. There must be room for at least a day of cards.
9. **Clock:** the time on the Ingest screen is right. Shoot days are worked out from the card's dates and confirmed against it.

**If any check fails, fix it before leaving.** In the field there is no server to fix it from.

## 2. In the field (every card)

1. **Card straight from the camera into the client.** Never mount a card on a Mac (or anything else) first.
2. **Ingest:** choose the project, the location *(Phase 7)* and the camera. Check the shoot day.
3. **Read the full folder name before you confirm.** It cannot be changed afterwards.
4. **Targets:** staging and the field set (both drives).
5. **Wait for the ingest to finish, verified.** The card shows yellow (dumped here) or green (on the server). Only then may the card be formatted in the camera.
6. **A location isn't on the list** *(Phase 7)*: stop. Don't pick a "near enough" name. Keep the card untouched and switch to another card. Contact base so a producer or admin adds the location on the server, then connect and sync before ingesting that card. Ingest refuses a location that isn't on the list anyway.
7. **Logging in the field:** a clip's location is picked from the same list *(Phase 7)*.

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
