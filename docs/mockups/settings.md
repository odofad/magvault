# Settings module mockup (ratatui)

> **Mockup.** Design reference for the Settings module. The server and client screens exist (first pass); where they differ is in "Implementation notes" at the end.
> Character-grid drawings at the two sizes from the GUI technical spec (150x42 comfortable, 120x36 minimum). Colours, glyphs, key letters and all sample values (including every path) are placeholders until the shared theme is defined.

Behaviour source of truth is `PLAN.md` ("Settings module"). Settings is admin-only on the server. The client shows only client-relevant settings. No other non-path settings are defined today; they are added when a module needs them.

## Server settings (admin only)

Facts, not fields, since Phase 9 (PLAN.md D70; Forgejo issue 30).

```text
 MAGVAULT   Settings (admin)                                                                          admin   ● running
╭─ Where everything is ──────────────────────────────────────────────────────────╮╭─ Opened from here ─────────────────╮
│                                                                                ││                                    │
│ Mags              /srv/magvault/mags                   ✓ here                  ││ Ctrl+L the lists                   │
│ Proxies           /srv/magvault/proxies                ✓ here                  ││ The locations and the people that  │
│ Exports           /srv/exports/magvault                ✓ here                  ││ ingest and Logging offer.          │
│ Database          /srv/magvault/db                     ✓ here                  ││                                    │
│ Logs              /srv/magvault/logs                   ✓ here                  ││                                    │
│ Camera profiles   /srv/magvault/cameras                ✓ here                  ││                                    │
│ Encoder profiles  /srv/magvault/encoders               ✓ here                  ││                                    │
│ Custom encodes    /srv/magvault/custom_encode          ✓ here                  ││                                    │
│ Event folder      /srv/magvault/event_folder           ✓ here                  ││                                    │
│ Settings          /srv/magvault/config                                         ││                                    │
│                                                                                ││                                    │
│ This is where Magvault keeps everything. It is not changed here: another path  ││                                    │
│ would move no footage, and the server would not find it any more.              ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
│                                                                                ││                                    │
╰────────────────────────────────────────────────────────────────────────────────╯╰────────────────────────────────────╯
 Ctrl+L lists   r look again   F1 all keys   Esc dashboard
```

## This computer (client)

Facts, and one pick, since 28 December 2026 (PLAN.md D73; Forgejo issue 76). `s` on the client's dashboard, at both sizes the same.

```text
 MAGVAULT   This computer
╭─ This computer ──────────────────────────────────────────────────────────────────────────────────────────────────────╮
│                                                                                                                      │
│ Server                archive                                                                                        │
│                       c   connect to another server, with a code from its administrator                              │
│                                                                                                                      │
│ Cards are copied to   /home/thabo/magvault/staging                                                                   │
│ Proxies kept here     12.3 GB of at most 80.0 GB                                                                     │
│                       /home/thabo/magvault/client-proxies                                                            │
│                       Magvault sees to the room: the mag looked at longest ago goes first, one being logged never.   │
│                                                                                                                      │
│ A clip plays by itself  ◀ Off ▶                                                                                      │
│                       In Logging, when the cursor has rested on a clip.                                              │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 ←→ change   c connect to a server   F1 all keys   Esc dashboard
```

`←→` goes through Off, After 1 second and After 3 seconds, saved at once. `d` adds the account this computer logs in as.

## Implementation notes (first pass)

Server (admin only):
- `s` on the server dashboard, listed for the admin only; another account (the producer) gets a notice that Settings are the admin's. serve refuses a `settings-save` from any account but its own, and logs it.
- Each folder by the name a person has for it, its path, and `✓ here`, `✖ missing` or what is wrong. Nothing is edited here: the setup put it all on the server's drives, and another path would move no footage.
- `Ctrl+L` opens the lists, `r` looks again, Esc goes back.

Client: as drawn above. The files also hold how proxies are fetched, projects that are mirrored and a limit for the proxies; `magvault settings set` changes them.
