# The action letters

One letter, one kind of thing, on every screen (PLAN.md D63). A screen may use a letter only
for a word in its row. `every_keys_line_is_in_the_table_of_letters` (server) and
`the_clients_keys_lines_are_in_the_table_of_letters` (client) hold the keys lines to this table:
a new word needs a row here first, and that is the moment to look for a clash.

The rules behind it:

- **`x` takes away, and always asks first.** Nothing else takes away.
- **`d` is details, never an action. `r` reads again.** So are `/`, `?`, `q`, F1, Tab, Esc.
- **`n` is a new one.** Enter opens, picks or goes on with the selected row.
- A dashboard opens a module by its letter; those are in the first table of `tui-cli-parity.md`.
- Logging keeps its own letters (PLAN.md D60): there the hand stays on the keyboard for a whole mag.

**Known to break the rule** (issue 74): `p`, `m`, `b`, `l`, `f`, and `x` where it ejects a zmag or
stops a running step. They stay as they are for the alpha. Give none of them another word.

| Letter | Words |
|---|---|
| `a` | add · approve · all/none · apps |
| `b` | bin · scrub |
| `c` | copy · computer · clean · close · reopen · correct · duplicate · dup |
| `d` | details |
| `e` | edit · change · evict · export |
| `f` | follow · proj · snapshots |
| `g` | generate |
| `h` | hold · release |
| `i` | import |
| `l` | layout · level · lists · log |
| `m` | mag · merge · module · move · program · read SMART |
| `n` | new · let in |
| `p` | health · password · paste · pause · resume · pull |
| `r` | look again · read again · refresh · reload · restart |
| `s` | snaps |
| `t` | self-test |
| `u` | back online · bring back · pulls · write to USB |
| `v` | check · full check |
| `w` | write to file |
| `x` | abort · cancel · clear · del · destroy · eject · remove · retire · revoke · take away |
| `z` | zmag |
