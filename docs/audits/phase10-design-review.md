# Magvault: security review of the design of Phase 10 (one account per person)

Date: 2026-12-28. Reviewed: the design in PLAN.md D32, D64 and D68 (the bridge), and Forgejo issue 34, against the code of `dev2` and PLAN.md "Threat model". D26 asks for this review before anything is built.

Written by the builder. The designer and the code reviewer read it the same day and answered on issue 34; both agree with the direction, and their points are worked in below. The built code gets its own review at the phase gate.

Status: **agreed as a design, changed after both answers.** Nothing of the accounts or the door is built; A4 is. What only the owner can decide is in §7.

## 1. Verdict

The design holds, with twelve changes (§2). The two parts that open something new are the one-time code (§3) and the server's screens over SSH (§5). Both can be built so that nobody without a key or a waiting code reaches Magvault at all.

## 2. Findings on the design as it is written

| Id | Severity | Finding | Change |
|---|---|---|---|
| A1 | high | A short code sent as a password, or checked by a fast hash, can be found by a computer that stands in for the server: it hears one try and guesses the rest at leisure. | The code is made into a key by a slow function (scrypt), bound to the server's own SSH key (§3). |
| A2 | high | Three words worked out by a fast hash can be forged: about nine thousand million tries give another computer the same words. | The words come from the same slow function, over both computers' keys (§3). |
| A3 | medium | With an account per person and one shared group (`magvault-spool`), each account could still change every other person's uploads, requests and answers in the file system. The accounts would separate nothing but the names. | Each computer's folders belong to its person's account and serve's group, and to no group of all clients. What every client may read has a group of its own that writes nothing (§4). |
| A4 | medium | Every client account would need the read access to the whole database that `magvaultclient` has today. PLAN.md accepted that "until Phase 8", but `library/gate.rs` and `cliplog/gate.rs` still open the database. | The gate answers from the published catalogue, and the grant goes, before the first account is made. |
| A5 | medium | `users.txt` is in the config folder, which the archive's account can write, and root reads it when a server is moved. A changed line could ask root for any account or group. | The helper takes only names `mg_…`, numbers in the fixed range and the two groups. It never sets a password from the file, so a moved administrator can do nothing as root until a password is given again (§4). |
| A6 | medium | A revoked key stops new logins only. A shared SSH connection, an upload or an open screen goes on, and an administrator's screens run as the archive's account. | Revoking ends every process that began with a login of that person, whatever account it runs as now (§4). |
| A7 | low | The name of a joining computer comes from that computer and is shown to the administrator. | It is cut to the letters of a label before it is stored or shown. |
| A8 | low | The new computer learns the server's SSH key today by accepting whatever answers first. | The key is checked in the exchange and kept in Magvault's own file. Every later connection asks for exactly that key (§3). |
| A9 | high | A stand-in server chooses its own SSH key, so it can work out every code for that key ahead of time and read any later code at once. (Both readers.) | A third word: about 46 bits, more than a million years of one processor (§3). |
| A10 | high | When the drives move to another server, files of a number that server does not know become the archive's (D69). Every `mg_` account would be such a number. (Code reviewer.) | The people are made again with their old numbers before a file is handed over, and the hand-over knows them (§4). |
| A11 | medium | An administrator's account has a password, so it could log in at the server's own keyboard and get an ordinary shell. (Code reviewer.) | The accounts' login shell is Magvault, and runs nothing else (§4). |
| A12 | medium | The first password of a new administrator cannot reach root from that person's own session. (Code reviewer.) | It is typed where an administrator already is (§5). |

## 3. The one-time code

### What it must stand against

- Somebody on the network without the code, who tries codes.
- A computer that answers in the server's place, or sits between the two.
- Somebody who overheard the code and uses it first.
- A person who reads the words carelessly.

### The door

- One account, `magvault-join`: no password, no shell use, member of no group of Magvault's.
- One block for sshd, written once by the setup and never changed for a join: `AuthorizedKeysFile none`, no passwords, no forwarding, no terminal. sshd reads one file in memory for it, `/run/magvault/join/key`, as `magvault-join` itself; it holds the public key of the waiting code and nothing else. While no code waits there is no file, so the account cannot be entered by anybody.
- While a code waits, the file is one line: the public key that belongs to the code, `restrict`, the time after which sshd takes it no more, and `magvault gate --join` as the forced command.

### The exchange

1. The administrator starts "add". Their screen makes the code: three words of a list of 2048 and four digits, about 46 bits, for example `KUDU RIVER 4821 MOPANE`. From the code and the server's own SSH key, scrypt makes 64 bytes: the seed of an SSH key, and a secret `K`. The screen keeps the code and `K` in its memory, for 15 minutes at most; only the public key is written, for sshd. One code waits at a time: a lock is held for as long as the screen is open.
2. The new computer fetches the server's SSH key, does the same sum with the typed code, and logs in with the SSH key that comes out, accepting that server key only. A wrong code gives another key, and sshd refuses it.
3. It sends its name and the public key it made for itself. Its private key never leaves it.
4. The gate puts both as a letter in an inbox of its own, and reads the screen's answer in a folder of its own; it never sees `K`. The letter lies there for as long as the computer is connected. The screen takes the key away from sshd before it answers; of two computers that were in time, the second is told that the code has been used. The answer is a proof made with `K` over both keys. Without the right proof the new computer stops and says that this is not the server the code is from.
5. Both work out the three words with scrypt, from `K` and both keys, and show them.
6. The administrator compares the words and presses `Enter`. The root helper makes the account and its folders, serve adds the key, and the new computer is told its account. It keeps the server's key and connects in the ordinary way.

The code is used up by the first computer that logs in with it, whether it is let in or not. Leaving the screen ends it too, and so does the screen's program dying.

The first version of this review had serve make and keep the code, with `K` in a file. Changed on 28 December, while it was built: a secret that is in no file, no request and no second program is one that nobody has to guard, and a code cannot outlive the person who reads it out.

### Why this and not a password-authenticated key exchange

The designer asked for an exchange where a wrong guess costs a try at the server. OpenSSH has no such exchange. A ready-made one would need a way in before the login: a listener of Magvault's own on the network, or an SSH account open to everybody. That is a larger door than the one it guards. Here a stand-in server can guess without asking, but each guess costs a good part of a second and 128 MB. For 46 bits that is more than a million years of one processor, and a table made ahead is no shorter. A new code is made for every join, and an old one opens nothing. Guessing at the real server is slower still.

The derived key was tried on 28 December: OpenSSH 10.2 takes a key made from 32 given bytes.

### Tries

No count of wrong tries is kept. A count would let anybody on the network close the door on purpose, and it adds nothing: at ten tries a second, the chance to hit the code in 15 minutes is less than one in five thousand million. sshd slows a computer down that keeps failing, by itself. The first screen therefore says after a wrong code: wait a moment, and look at the code again.

### What is left

- Somebody who overheard the code can knock first. The words on the two screens then differ, or the person's own screen says: "This code has been used. Ask the administrator for a new one." The administrator has to look; `x` refuses as easily as `Enter` accepts: the question on the screen is "Does Sipho's screen show the same three words?", and `Enter` is not taken in its first second.
- The door is for the local network or the VPN, as every other login.

## 4. Accounts, files and root

- **Names and numbers.** `mg_<label>`, at most 32 characters. Numbers from 40000 to 40999: above what Ubuntu gives to people, below what systemd uses. A number is never given twice; `users.txt` in the settings, which serve writes, keeps the lines of those who left.
- **A person and their computers.** The account is the person. Each computer has its own key, and its label stays what the gate, the folders and the log know. Two computers of one person never write into one folder.
- **A computer that is nobody's.** A shared ingest computer is an account too: `mg_<its name>`, with no flag ever. It may dump and log like any client. The name a person picks on it is a name in the log, not an identity the server trusts. A program that reads the archive is no `mg_` account: it stays with `magvaultreader` and its own keys (D36).
- **The shell** of an `mg_` account is Magvault. Started by sshd it runs that key's forced command, which names the settings; the client's environment is never asked. Started at the keyboard it opens Magvault. It runs nothing else.
- **What every client reads** is given to a group, `magvault-clients`, which writes nothing but the claims of loggers: the two files `path.conf` and `magvault.conf` (they hold paths and settings, no secret), the published lists and the catalogue, and the 320p proxies. Not the database, the keys, the people, or any other file of the settings.
- **Folders of a computer**, made by the root helper when it is let in: its uploads and its requests belong to the person's account and serve's group (2770); its answers belong to serve, and only that account reads them (2750). None of these accounts is in `magvault-spool`, the old shared account's group.
- **Claims** can still be changed by any client's account in the file system, though not through the gate. A claim is a reservation and holds no footage. Accepted.
- **Groups.** `magvault-producers` and `magvault-admins`. Only the root helper changes them, with an administrator's password, and serve reads them from the system at each request, never from the request. The last administrator cannot be taken away.
- **Helper verbs:** make a person, add a computer's folders, set the two flags, set a password, lock, end sessions, make all of them again after a move. Each takes a label, checks it by the rules above, and refuses any account that is not in the range. No verb touches an ordinary account of the server, except to put it in or out of the administrators.
- **Taking away.** The key goes first, then the account is locked, then the helper ends every process whose login was that person's. The kernel keeps that number (`loginuid`) through `sudo`, so an administrator's screens end too, although they run as the archive's account. serve has none and is never touched. When one computer of several is taken away, all the person's connections end; the others come back by themselves with their own keys, and an upload goes on where it was.
- **After a move** (D69) the helper reads `users.txt` before it hands files over, checks every line as above, and makes the accounts with their old numbers. `owners.rs` then leaves files of those numbers as they are. A line that does not pass is said, and its files go to the archive's account as today. Passwords are not on the pool: each administrator gets a new one.

## 5. The screens of the server from a client

- The key line of a producer or an administrator allows a terminal; every other line does not. The forced command stays the gate. One more verb, `server`, starts Magvault's own screens. No shell is started, and no argument of the client reaches them.
- **A producer** runs the screens as their own account. Requests are theirs by the file's owner, which the kernel sets.
- **An administrator** is asked for their own password in Magvault's popup when the screens open, and goes over the bridge of D68, which opens Magvault's screens and commands only, over SSH as on the server.

### The bridge: keep it for administrators

D68 says that Phase 10 replaces the bridge. After looking at it, I advise to keep it for administrators and to take that sentence back:

- Without it, each administrator's account must read the settings, the database, the logs and every zmag's state. That is a second group with rights on nearly every folder, all of it new, to be checked again on two kinds of server.
- It would protect nothing. An administrator may make zmags, accounts and settings through the root helper anyway.
- What was asked of it holds: one group, the person's own password, Magvault and no shell, and the log names the person.

The name in the log is the one `sudo` gives, never one from a screen or a request. A producer or a client never comes near the bridge. The designer and the code reviewer agree; PLAN.md D68 and the threat model say so when the phase is built.

### Passwords of administrators

- An account `mg_…` has no password until its person becomes an administrator. SSH refuses passwords for all of them, in sshd's block.
- The first password is typed by the new administrator at the screen of the one who adds them, in that screen's popup, or later on the server. It goes through a pipe to the root helper, never on a command line, in a file or in a log.

## 6. Moving from the shared account

- The keys of today go on working. The Access screen lists each as "joined the old way".
- Each computer is let in again with a code. Its old key goes when the new one has worked once. "Still to do" on the Dashboard counts those that are left; nobody is hurried.
- When the last one has moved, the root helper locks `magvaultclient` and takes its rights away. Until then its uploads are as well protected as today, and no better.
- `magvault-producer`, the shared login for project work, goes the same way.

## 7. For the owner

1. **sshd.** Each server gets one more block in a file of its own (`/etc/ssh/sshd_config.d/`), for `mg_*` and `magvault-join`. It takes the owner's go for the test server, and again for the alpha server. The setup of a new server writes it by itself.
2. **No home folders.** D32 gives each person a home for preferences and for draft exports. Since D35 only the administrator exports, and since D62 there are hardly any preferences. Proposed: no homes until there is something to keep in one. That is one dataset per person less to make, move and back up.

## 8. What the phase gate must test

- A wrong code, a code used twice, a code after 15 minutes, a code after the screen was left: nobody gets in, and sshd is given no key.
- A stand-in server with another SSH key: the new computer stops before it sends anything that helps.
- The words differ when either key is changed.
- As each account, straight in the file system: another person's uploads, requests and answers, the database, the keys and `K` cannot be read, and the settings cannot be changed. The lists, the catalogue and the proxies can be read.
- The account that answers sshd for the door cannot read `K`. Two computers with one code at the same moment: one gets in.
- A client's key asks for the terminal, `server`, a shell, a forwarded port: refused.
- The helper with an ordinary account's name, a number outside the range, a changed `users.txt`: refused.
- Taking a person away during an upload and with the screens open: both end, and nothing of a mag that was committed is lost.
- An administrator taken away with the server's screens open over SSH: they close, and serve runs on.
- An `mg_` account at the server's keyboard, and `su` to one: Magvault, and no shell.
- A server with people on it, moved: files, keys and flags are as before, and a changed line of `users.txt` is refused.
- The oldest and the newest layout of a server, both ways.
