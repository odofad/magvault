# Captures: zmag-security-78837b2-20261213 (serval)

Text captures from `tmux capture-pane -p`. Sizes: 150x42 and 120x36. PNGs are rendered from text, with refusals in red.

| File | Screen | State | Size |
|---|---|---|---|
| cap-2-zmag-empty-150x42.txt | zmag | no zmag | 150x42 |
| cap-2-zmag-create-list-150x42.txt | zmag-create | raw drive list with serials (two real spares) | 150x42 |
| cap-2-zmag-create-two-marked-150x42.txt | zmag-create | two marked, Enter refused "mark exactly four drives (2 marked)" | 150x42 |
| cap-2-zmag-create-loops-150x42.txt | zmag-create | list with loop devices (switch root 0644) | 150x42 |
| cap-2-zmag-create-four-marked-confirm-150x42.txt | zmag-create | four marked, confirm pane with safe properties | 150x42 |
| cap-2-sudo-popup-empty-150x42.txt | sudo | popup for a long create, empty | 150x42 |
| cap-2-sudo-popup-dots-150x42.txt | sudo | password being typed (dots only) | 150x42 |
| cap-2-zmag-created-150x42.txt | zmag | zmag-01 created (no mags) | 150x42 |
| cap-2-zmag-eject-confirm-150x42.txt | zmag / sudo | eject: sudo popup | 150x42 |
| cap-2-zmag-ejected-150x42.txt | zmag | after eject | 150x42 |
| cap-2-zmag-import-popup-150x42.txt | zmag / sudo | import (`i`) password popup, then the first refusal (loops not in by-id) | 150x42 |
| cap-2-zmag-after-slip-no-popup-150x42.txt | zmag | after slip 2 (no popup; nothing happened) | 150x42 |
| cap-2-zmag-imported-150x42.txt | zmag | zmag-01: imported | 150x42 |
| cap-3-zmag-import-hostile-notice-150x42.txt (+ .png) | zmag | "did not run" notice for the hostile pool [c] | 150x42 |
| cap-3-zmag-import-hostile-notice-120x36.txt (+ .png) | zmag | "did not run" notice for the hostile pool [c] | 120x36 |
| cap-sudo-popup-import-120x36.txt | sudo | import popup | 120x36 |
| cap-4-zmag-create-list-loopswitch666-120x36.txt | zmag-create | list with the switch at 666 | 120x36 |
| cap-zmag-create-four-marked-confirm-120x36.txt | zmag-create | four marked, confirm pane | 120x36 |
| cap-4-zmag-create-loop-refused-120x36.txt (+ .png) | zmag-create | helper refusal: loop switch not root-owned [c] | 120x36 |
| cap-4-zmag-clear-tmp-refused.txt | shell | zmag-clear /tmp refused (sudo prompt) | 150x20 |
| cap-zmag-create-list-120x36.txt | zmag-create | list with no switch (no loops shown) | 120x36 |
| cap-zmag-create-real-marked-refused-120x36.txt | zmag-create | two marked, "mark exactly four" (nothing run) | 120x36 |
| cap-zmag-main-150x42.txt / -120x36.txt | zmag | one zmag selected: copies table and tab strip | both |
| cap-zmag-f1-150x42.txt / -120x36.txt | zmag | F1 help, key lines | both |
| cap-zmag-snaps-150x42.txt / -120x36.txt | zmag-snaps | list (empty), Snapshots pane focused | both |
| cap-zmag-snaps-tab-150x42.txt / -120x36.txt | zmag-snaps | Scope pane focused | both |
| cap-zmag-bin-150x42.txt / -120x36.txt | zmag-bin | empty | both |
| cap-zmag-health-150x42.txt / -120x36.txt | zmag-health | ONLINE pool (loops) | both |
| cap-6-zmag-forget-1/2/3-150x42.txt | zmag | forget popup, name typed, forgotten | 150x42 |

**Not captured:**
- `x` in the recycle bin: the bin is empty because serval has no mags.
- The copies table with mags, a copy running, and nine zmags: serval has no mags and only one zmag.
- The sudo popup for a create at 120x36: it needs four free listed drives, and the loop files were gone by then. The import popup at 120x36 was captured instead.
- The [c] states as real colour (ANSI): only text was captured. The PNGs are renders of the text.
