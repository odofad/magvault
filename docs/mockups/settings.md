# Settings module mockup (ratatui)

> **Mockup.** Design reference for the Settings module. The server and client screens exist (first pass); where they differ is in "Implementation notes" at the end.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, key letters and all sample values (including every path) are placeholders until the shared theme is defined.

Behaviour source of truth is `PLAN.md` ("Settings module"). Settings is admin-only on the server. The client shows only client-relevant settings. No other non-path settings are defined today; they are added when a module needs them.

## Server settings (admin only), 150x42

```text
 MAGVAULT  ·  Settings  ·  server (admin)                                                                       running as magvault · unsaved changes
╔═ 1 path.conf roots ══════════════════════════════════════════════════════════════════════════════════╗┌─ 2 Selected setting ───────────────────────┐
║                                                                                                      ║│                                            │
║ setting           value                                                                              ║│ file      path.conf                        │
║   mags             /srv/magvault/mags                                      ✓ exists                  ║│ key       logs                             │
║   proxies          /srv/magvault/proxies                                   ✓ exists                  ║│ on disk   /srv/magvault/logs               │
║   bins             /srv/bins                                               ✓ exists                  ║│ edited    /var/log/magvault                │
║   db               /srv/magvault/db                                        ✓ exists                  ║│                                            │
║ ▶ logs             /srv/magvault/logs▏                                     ✖ not writable            ║│ Validation                                 │
║   cameras          /srv/magvault/cameras                                   ✓ exists                  ║│ ✖ path exists but is not                   │
║   encoders         /srv/magvault/encoders                                  ✓ exists                  ║│   writable by magvault                     │
║   custom_encode    /srv/magvault/custom_encode                             + will be created         ║│                                            │
║   telemetry_live   /dev/shm/magvault                                       ✓ exists                  ║│ Save is blocked while any root             │
║   telemetry_disk   /srv/magvault/telemetry                                 ✓ exists                  ║│ has an error.                              │
║                                                                                                      ║│                                            │
║ ✓ exists   + can be created   ✖ error                                                                ║│ Other roots                                │
║                                                                                                      ║│   9 ✓ exist or can be created              │
║ magvault.conf (non-path settings)                                                                    ║│                                            │
║   changed in the file                                                                                ║│ Writes                                     │
║   for example debug, producer_keys                                                                   ║│   path.conf                                │
║                                                                                                      ║│   not magvault.conf                        │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║ Ctrl+S writes the files · r reload from disk                                                         ║│                                            │
║ Roots are read from path.conf.                                                                       ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│ Enter edit · Esc dashboard (asks if unsave │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Esc dashboard
```

## Server settings (admin only), 120x36 (minimum)

```text
 MAGVAULT  ·  Settings  ·  server (admin)                                         running as magvault · unsaved changes
╔═ 1 path.conf roots ══════════════════════════════════════════════════════════════╗┌─ 2 Selected setting ─────────────┐
║                                                                                  ║│                                  │
║ setting           value                                                          ║│ file      path.conf              │
║   mags             /srv/magvault/mags                  ✓ exists                  ║│ key       logs                   │
║   proxies          /srv/magvault/proxies               ✓ exists                  ║│ on disk   /srv/magvault/logs     │
║   bins             /srv/bins                           ✓ exists                  ║│ edited    /var/log/magvault      │
║   db               /srv/magvault/db                    ✓ exists                  ║│                                  │
║ ▶ logs             /srv/magvault/logs▏                 ✖ not writable            ║│ Validation                       │
║   cameras          /srv/magvault/cameras               ✓ exists                  ║│ ✖ path exists but is not         │
║   encoders         /srv/magvault/encoders              ✓ exists                  ║│   writable by magvault           │
║   custom_encode    /srv/magvault/custom_encode         + will be created         ║│                                  │
║   telemetry_live   /dev/shm/magvault                   ✓ exists                  ║│ Save is blocked while any root   │
║   telemetry_disk   /srv/magvault/telemetry             ✓ exists                  ║│ has an error.                    │
║                                                                                  ║│                                  │
║ ✓ exists   + can be created   ✖ error                                            ║│ Other roots                      │
║                                                                                  ║│   9 ✓ exist or can be created    │
║ magvault.conf (non-path settings)                                                ║│                                  │
║   changed in the file                                                            ║│ Writes                           │
║   for example debug, producer_keys                                               ║│   path.conf                      │
║                                                                                  ║│   not magvault.conf              │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║ Ctrl+S writes the files · r reload from disk                                     ║│                                  │
║ Roots are read from path.conf.                                                   ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│ Enter edit · Esc dashboard (asks │
╚══════════════════════════════════════════════════════════════════════════════════╝└──────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Esc dashboard
```

## Client settings, 150x42

```text
 MAGVAULT  ·  Settings  ·  CLIENT VIEW                                                                    client · no server paths, no admin settings
╔═ 1 Client settings ══════════════════════════════════════════════════════════════════════════════════╗┌─ 2 Selected setting ───────────────────────┐
║                                                                                                      ║│                                            │
║ setting       value                                                                                  ║│ file      client path.conf                 │
║ ▶ proxy cache  client-proxies▏                                                                       ║│ key       proxy cache                      │
║                ✓ exists                                                                              ║│ value     client-proxies                   │
║   server host  server                                                                                ║│                                            │
║                limited edit                                                                          ║│ Validation                                 │
║   server user  magvaultclient                                                                        ║│ ✓ folder exists                            │
║                limited edit                                                                          ║│                                            │
║                                                                                                      ║│ Holds the local 320p proxy                 │
║ Not shown on the client                                                                              ║│ cache.                                     │
║   server paths, admin settings                                                                       ║│                                            │
║                                                                                                      ║│                                            │
║ Proxy cache path comes from the client path.conf.                                                    ║│ Server host / user                         │
║                                                                                                      ║│   limited edit                             │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║ Ctrl+S saves · r reload from disk                                                                    ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│                                            │
║                                                                                                      ║│ Enter edit · Esc dashboard                 │
╚══════════════════════════════════════════════════════════════════════════════════════════════════════╝└────────────────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Esc dashboard
```

## Client settings, 120x36 (minimum)

```text
 MAGVAULT  ·  Settings  ·  CLIENT VIEW                                      client · no server paths, no admin settings
╔═ 1 Client settings ══════════════════════════════════════════════════════════════╗┌─ 2 Selected setting ─────────────┐
║                                                                                  ║│                                  │
║ setting       value                                                              ║│ file      client path.conf       │
║ ▶ proxy cache  client-proxies▏                                                   ║│ key       proxy cache            │
║                ✓ exists                                                          ║│ value     client-proxies         │
║   server host  server                                                            ║│                                  │
║                limited edit                                                      ║│ Validation                       │
║   server user  magvaultclient                                                    ║│ ✓ folder exists                  │
║                limited edit                                                      ║│                                  │
║                                                                                  ║│ Holds the local 320p proxy       │
║ Not shown on the client                                                          ║│ cache.                           │
║   server paths, admin settings                                                   ║│                                  │
║                                                                                  ║│                                  │
║ Proxy cache path comes from the client path.conf.                                ║│ Server host / user               │
║                                                                                  ║│   limited edit                   │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║ Ctrl+S saves · r reload from disk                                                ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│                                  │
║                                                                                  ║│ Enter edit · Esc dashboard       │
╚══════════════════════════════════════════════════════════════════════════════════╝└──────────────────────────────────┘
 Tab pane · ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Esc dashboard
```

## Layout

A single list of `setting = value` rows with inline edit on the left, and the selected setting with its validation on the right. The server list is the `path.conf` roots, followed by a `magvault.conf` section. The client header says **CLIENT VIEW** so it cannot be mistaken for the server screen.

## Server (admin only, running as `magvault`)

- Visible only when running as the `magvault` user. Normal operators and clients never see it.
- `path.conf` roots listed with their current values as editable text fields: mags, proxies, bins, db, logs, cameras, encoders, custom_encode, telemetry_live, telemetry_disk. (`PLAN.md` says "etc."; the list follows the roots named there.)
- Each row shows a validation result: path exists, can be created, or error. The selected setting shows the same check in more detail.
- **Save writes the files** (`path.conf`, and `magvault.conf` once it has content). Save is blocked while any root has an error.
- `magvault.conf` section: changed in the file itself, not here.
- The sample screens show one root being edited with an error (`logs`, not writable) and one root that will be created (`custom_encode`).

## Client

- Local proxy cache path (editable; lives in the client `path.conf`, for example `client-proxies/`).
- Server SSH host and user (limited edit).
- No server paths. No admin settings. The screen says so.

## Keys (proposals)

| Key | Action |
|-----|--------|
| `Tab` / `Shift+Tab` | Next / previous pane |
| `Up` / `Down` | Move between settings |
| `Enter` | Edit the selected value |
| `Ctrl+S` | Save (writes the files) |
| `r` | Reload from disk |
| `Esc` | Return to the dashboard. If there are unsaved changes, prompt "Discard changes?" (same as the Profile Editor) |

All sample values are placeholders.

## Implementation notes (first pass)

Server (admin only):
- `s` on the server dashboard, listed for the admin only; another account (the producer) gets a notice that Settings are the admin's. serve refuses a `settings-save` from any account but its own, and logs it.
- The ten roots are `path.conf`'s required roots. Checks: `✓ exists` (and writable by this account), `+ will be created` (the nearest existing folder is writable), `✖` what is wrong (no value, not a folder, a folder where a telemetry file goes, not writable, cannot be created). Telemetry roots are files: the save creates their folder.
- A changed value is marked `*`; the header says `unsaved changes`.
- Ctrl+S sends the changed roots to serve in one `settings-save` request; serve checks them again, writes only those lines of `path.conf` (comments and other keys kept), creates missing folders, logs it and answers. A save moves no data; serve is restarted to use the new roots (the answer says so).
- Ctrl+S with an error says why in the status line, with nothing changed it says `nothing to save`. `r` and Esc ask "Discard changes?" (Enter yes, Esc not now) when something is unsaved.
- No Tab: the right pane only shows. The title is `Settings (admin)`; the account and serve state are in the usual header. `magvault.conf` says that it is changed in the file itself.

Client:
- Rows: proxy cache, server host, server user. Host and user are "limited edit": a host name or address only (never starting with `-`, as it goes on ssh's command line; empty = no server, offline only) and a Unix user name. The SSH key and the transport are not changed here. With the local test transport the host and user are not shown.
- The proxy cache shows as `path.conf` has it; when it names none, the default (`client-proxies/` beside staging).
- Since step 3 of D60 also, from the client's `magvault.conf`: how proxies are fetched, how many GB the cache may hold, the mirrored projects, and the seconds before a clip plays by itself.
- A save writes the client's own files directly (nothing goes to the server), only the changed lines, creates the proxy cache folder, and is logged in the client's log. It is used from the next start of magvault; the answer says so in the right pane.
