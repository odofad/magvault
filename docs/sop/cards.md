# Cards: the book for whoever copies them

**Who this is for:** camera crew and data wranglers.

## Your day

1. **Open Magvault** and look at the dashboard. Before a shoot it must say **Ready for the field** ([A field shoot](field-shoot.md), part 1).
2. **Put the card in**, straight from the camera.
3. Press `i` (Ingest). Choose the project, the place and the camera operator. **Check the camera and the shoot day** that Magvault filled in.
4. **Check the mag's name**, then press `p` (Pull).
5. **Wait for green: safe to format.** Only then may the card be formatted in the camera.

In the field, follow [A field shoot](field-shoot.md). Below is the same work at base.

## Take in a card at base

**When:** a card comes in and the server can be reached.

**What you see:** the dashboard names the card within a few seconds, and says **Insert a camera card, then press i to ingest** until it does.

**Steps**

1. Press `i`. One new card is picked and read by itself. Of several, pick one with `Enter`.
2. **Project:** `Enter` picks it. `n` makes a new project, if yours is not there yet: it needs only a name, and the list shows it as **made here**. The frame rate comes from the card, and is asked only if the card holds clips of more than one rate. Photos have none: the first card with video sets it. On the server it is **from the field**, and a producer approves it or merges it into another.
3. **Details:** check the camera and the shoot day. Magvault reads them from the card where it can; pick or correct them if not. Then choose the place and the operator. For the place, start typing and pick it. If it is on no list, type its whole name and pick **(a new place)**. Look at **Did you mean** first. A producer confirms it later. Add notes if you have something to say. A person who is not on the list: leave the operator not set and write the name in the notes.
4. **Targets:** the arrows (`→`) show where the mag goes. Magvault picks them.
5. Check the mag's name in the bar at the bottom, after the word `folder`. Look for the **shoot day**, the **place** and the **camera**. It cannot be changed afterwards.
6. Press `p`. The bar lights each stage in turn: **copy from the card**, **check**, **send to the server**, **the server checks**. During the first two, `x` stops it and nothing is kept.
7. Once it says **You can take in the next card**, put the next card in the reader. The first mag is sent as far as it gets meanwhile. While the next card is copied it waits, and goes on by itself after it. Do not format its card yet. When the mag goes straight to the server, with no copy on this computer, the card stays in to the end, and the screen says so.
8. Leave Magvault open. It sends waiting mags to the server by itself. `y` sends them now. If the server stops answering, the mag waits and goes on by itself.

**It worked when:** the card shows `✓ safe to format`.

**If it did not:** `! dumped · keep the card` or `○ not dumped` mean the card stays as it is. See [troubleshooting](troubleshooting.md).

## Empty the field drives

**When:** every mag on them is on the server. A set sent from another login is first connected once under the login that filled it ([A field shoot](field-shoot.md#a-field-set-and-more-than-one-login)).

**Steps:** on the dashboard or in Ingest, press `c`. It asks first.

**It worked when:** "Ready for the field" says the field drives are in and good.

**If it did not:** Magvault refuses while a mag is not yet on the server. Leave it open and connected.

Status: Magvault 0.1.0 alpha 1, 28 December 2026. Written from the program. Not walked through on a real server.
