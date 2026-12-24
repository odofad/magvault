# Captures: sudo-serval-1d2da64-20261222

| Screen | State | Size | File |
|---|---|---|---|
| CLI hidden prompt | self-test started (S03.2) | 150x42 | cap-s03-2-selftest-started-150x42.txt |
| CLI hidden prompt | self-test result: Completed without error (S03.2) | 150x42 | cap-s03-2-selftest-result-150x42.txt |
| CLI hidden prompt | wrong password refused (S03.4) | 150x42 | cap-s03-4-wrong-password-150x42.txt |
| CLI hidden prompt | empty answer refused (S03.5) | 150x42 | cap-s03-5-empty-answer-150x42.txt |
| Zmag pool health · sudo popup | scrub popup, empty (S04.1) | 150x42 | cap-s04-1-scrub-popup-empty-150x42.txt |
| Zmag pool health | scrub cancelled with Esc (S04.1) | 150x42 | cap-s04-1-scrub-cancelled-150x42.txt |
| Zmag pool health · sudo popup | SMART popup, empty (S04.2) | 150x42 | cap-s04-2-smart-popup-empty-150x42.txt |
| sudo popup | password typed, dots only (S04.4) | 150x42 | cap-s04-typed-dots-150x42.txt |
| Zmag pool health | SMART panel filled (S04.2) | 150x42 | cap-s04-2-smart-panel-150x42.txt |
| Zmag pool health | self-test started (S04.3) | 150x42 | cap-s04-3-selftest-started-150x42.txt |
| Zmag pool health · sudo popup | scrub popup, empty | 120x36 | cap-s04-scrub-popup-empty-120x36.txt |
| Zmag pool health · sudo popup | SMART popup, empty | 120x36 | cap-s04-smart-popup-empty-120x36.txt |
| Zmag manager · notice | eject refused, wrong password (S07.1) | 150x42 | cap-s07-1-eject-wrong-password-refused-150x42.txt |
| Zmag manager | zmag-02 ejected (S07.1) | 150x42 | cap-s07-1-ejected-150x42.txt |
| Zmag manager | zmag-02 imported (S07.2) | 150x42 | cap-s07-2-imported-150x42.txt |

Not captured: S03.1 SMART result (empty capture file; in ev/s03-s06-hidden-prompt-session.txt); popup "running" state (too brief).

Evidence: `ev/s03-s06-hidden-prompt-session.txt` (tmux history of the hidden-prompt session), `ev/magvault-log-2026-12-22.txt`, `ev/s08-sudo-failures-and-sudoers.txt`.
