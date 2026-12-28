# The one window on a client

As it is built (PLAN.md D67, D71). `src/window.rs` with `src/window/`; the layout and the terminal's settings are in `share/package/client/`.

## A normal screen (1920 x 1080 and up)

```text
┌──────────────────────────────────────────────────────────────┬────────────────────────────┐
│ MAGVAULT  Logging · 27 Dec 2026 · Old Lions · FX6 · Mag 01   │ frame 173 / 500            │
│ ┌ Mags ──────────┐ ┌ Mag ──────────────────────────────────┐ │ 0:00:06.92                 │
│ │ …              │ │ …                                     │ │ Clip_001                   │
│ └────────────────┘ └───────────────────────────────────────┘ │                            │
│ ┌ Clips ─────────┐ ┌ Clip ─────────────────────────────────┐ │        (the video)         │
│ │ ▶ Clip_001     │ │ …                                     │ │                            │
│ │   Clip_002     │ └───────────────────────────────────────┘ │                            │
│ │                │ ┌ Player ───────────────────────────────┐ │                            │
│ │                │ │ Space  j k l play … · F11 large       │ │                            │
│ └────────────────┘ └───────────────────────────────────────┘ │                            │
└──────────────────────────────────────────────────────────────┴────────────────────────────┘
```

- Magvault has 120 columns, or 150 on a screen 2560 pixels wide or more. The player has the rest, on every screen from the first one: empty until a clip is selected in Logging.
- `F11`: the video over the whole window, and back. `f` and `Esc` lead back too. The logging keys work in it. A key that opens something to type or pick brings the screens back by itself.
- Without a player the right side stays empty, and the Player pane says why.

## A small screen (1366 x 768, 1280 x 720)

Magvault has the whole window. Space, `j` and `l` show the clip large; `Esc` leads back, and the clip pauses.

When the window goes to a larger or a smaller screen, the text and the player change with it.

## Leaving

On a desktop `q`, the ×, Alt+F4 and the dock end Magvault, after the step that runs (D67). On a computer that starts straight into Magvault, `q` asks:

```text
┌ Leave Magvault ──────────────────────────────────────┐
│                                                      │
│  Enter  Shut down                                    │
│  r      Restart                                      │
│  Esc    Stay                                         │
│                                                      │
│  1 mag still waits for the server: safe on this      │
│  computer, and sent when it next starts.             │
│                                                      │
└──────────────────────────────────────────────────────┘
```
