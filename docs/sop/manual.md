# Magvault operating manual

**Who this is for:** everyone who uses Magvault. Find your own part below.

**Something went wrong?** Go to [troubleshooting](troubleshooting.md).

Status: Magvault 0.1.0 alpha 1, 28 December 2026. Written from the program; not every procedure has been tried on a server.

## Words you need

A **card** is what comes out of the camera. A **mag** is Magvault's copy of one card, and it is never changed. The **server** keeps the mags. A **client** is a computer that takes cards in or logs them. A **field set** is two drives that hold the same mags while the server is out of reach. The [glossary](../glossary.md) has every other word.

## Keys that work nearly everywhere

The screen shows the keys that work where you are. `F1` shows them all. `Esc` goes back.

**This manual is inside Magvault:** press `F1`, then `F3` for the page about the screen you are on. `Tab` shows the contents.

## Find your book

Each book starts with **Your day**: the commonest job from start to end.

| You | Your book |
|---|---|
| Copy cards | [Cards](cards.md) |
| Describe clips and photos | [Logging](logging.md) |
| Run projects | [Projects](producer.md) |
| Run the server | [Administrator](#the-administrators-book), below |

Everyone: [Set up a client](set-up-a-client.md) · [A field shoot](field-shoot.md) · [Is my footage safe?](troubleshooting.md#is-my-footage-safe) · [Troubleshooting](troubleshooting.md)

## The administrator's book

**Your day**

1. Open Magvault on the server and read the dashboard. Every health line says what is wrong: [Server health](server-health.md).
2. Dock a zmag if it asks for one, under **Coming back** or for copies still missing: [Zmags](zmags.md).
3. Answer what people need: access, exports, names on the lists.

| To | Read |
|---|---|
| Set up or move the server | [Set up the server](set-up-a-server.md) |
| Let people in and take access away | [Who has access](accounts.md) |
| Act on a health line | [Server health](server-health.md) |
| Export mags, move them, bring back cold mags, repair damaged ones | [Library, exports, cold and damaged mags](library.md) |
| Cold storage and failing drives | [Zmags](zmags.md) |
| Update Magvault | [Updating](updating.md) |
| Nightly snapshots and their space | [Snapshots](snapshots.md) |
| Get back a lost database | [A lost database](lost-database.md) |
| Share exports with editors | [Exports over Samba](samba-exports.md) |
| The event folder | [The event folder](event-folder.md) |
| Know what a client's key can reach | [What a client's key can reach](client-gate.md) |
| Connect another program | [On the server](read-access.md), [from another machine](reader-keys.md) |
