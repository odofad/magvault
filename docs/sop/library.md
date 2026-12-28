# The Library, exports, cold and damaged mags (server admin)

**Who this is for:** the server's admin. All of this is on the server's screens: on the server, or from your own computer with `a` (Archive server).

## Export mags for an editor

**When:** somebody needs footage. Nobody gets it from the mags themselves.

**Steps**

1. Press `l` (Library). `Tab` moves between projects, mags and clips.
2. `Space` marks mags. `e` exports the marked mags, or the whole project from the projects pane.
3. Give the export a name (letters, digits, `-`, `_` and `.`). The name is its folder. A name the project used before adds to that export.

**It worked when:** the folder shows on the share. It appears once every mag is copied and checked. **Export bins** (`e` on the dashboard) shows its status.

**If it did not**

| Status in Export bins | What to do |
|---|---|
| `copying` | Wait. |
| `cold` | A mag is on a zmag only. Dock it: see below. |
| `failed` | Export it again from the Library. |
| `changed` | A file is missing or differs. `v` checks every file. |
| `removed` | The folder was deleted. Export under the same name to bring it back. |

Sharing the folder with editors: [Exports over Samba](samba-exports.md).

## Move or copy mags between projects

In the Library: `m` moves, `c` copies (it stays where it was too), `x` removes it from this project. Removed from its last project, a mag goes to **Unassigned**.

## Bring a cold mag back

**When:** a mag is only on a zmag (`cold`).

**Steps**

1. In the Library, press `u` on the mag. It says whether there is room, and which zmag to connect.
2. Connect that zmag. Magvault copies the mag back and checks it.

**It worked when:** the mag is no longer marked cold.

**To cancel:** press `x` on it. More in [Zmags](zmags.md).

## A damaged mag

**When:** the dashboard shows that a mag has damaged files. Act the same day.

**Steps**

1. On the dashboard, press `h`.
2. Each copy is compared with both lists made when the card was first read. A good copy matches both.
3. Choose a good copy and press `Enter`. It asks first. Only damaged files are changed.
4. If no good copy is here, connect a zmag that has one. The files are then put back by themselves.

**It worked when:** the dashboard no longer lists the mag. `v` compares again.

**If it did not:** do not delete or empty anything that may hold this mag: a card, a field drive or a zmag. See [troubleshooting](troubleshooting.md).

Status: Magvault 0.1.0 alpha 1, 28 December 2026. Written from the program. Not walked through on a real server.
