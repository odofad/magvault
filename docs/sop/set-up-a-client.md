# SOP: set up a client

**Who this is for:** the server's admin, who prepares a computer that copies cards or logs. Ubuntu 26.04 or newer.

Status: written from the program on 28 December 2026; not yet walked through.

## 1. Which package

| The computer | The package |
|---|---|
| A person's own computer, with Ubuntu Desktop | `magvault-desktop`: adds the Magvault icon |
| One that only copies cards and logs, with Ubuntu Server | `magvault-field`: starts straight into Magvault |

Neither can be installed together with `magvault-server`.

## 2. Install it

1. `sudo apt install magvault-desktop`, or `sudo apt install magvault-field`. The player, the terminal and everything else come with it.
2. With `magvault-field`: restart the computer. Magvault is on its screen, for the person Ubuntu's installer made. To give it to another person, name them in `/etc/systemd/system/magvault-field.service.d/account.conf` and restart. The admin can still log in on another screen: Ctrl+Alt+F2.
3. With `magvault-desktop`: open Magvault from the dock or the list of apps, as the person who will use it.

The first start makes the person's folders in `~/magvault`. It opens on **Welcome**, which asks for the server. Without the server's list of places no card can be copied.

## 3. Let it in

No key is made, copied or carried by hand. The computer is let in with a code, so have both screens at hand, or the person on the telephone.

**On the server**

1. Open Magvault, then `k` (Access).
2. Press `n`, then `p` for a person or `c` for a computer that several people use. For somebody who has access already, select them and press `c` instead.
3. Type the name. For a person, tick `manage projects (producer)` or `run this server (admin)` only if they need it. Everybody may dump cards and log.
4. `Enter`, then your password. The screen shows the server and a code of three words and a number.

**On the new computer**

5. On **Welcome**, type the server and the code, and press `Enter`. The screen shows three words.

**On the server again**

6. The screen shows the computer's name and three words. **Compare them with the words on the new computer.** The same: `Enter`. Different: `x`, because somebody else had the code. Then make a new one.
7. The new computer says `This computer is let in`. `Enter` opens its dashboard.

The code works once, for 15 minutes, and only while it is on the server's screen. Leaving that screen ends it.

If no code is made, or an administrator's password is not set, sshd is not yet as Magvault needs it: the screen says why, and the server's dashboard says what to add, under "Still to do" (`client-gate.md`).

## 4. Check it

1. "Ready for the field" on the dashboard has a tick on every line that concerns the computer.
2. In Logging, Space plays a clip. `F11` shows it large.
3. Put a card in: the dashboard names it within a few seconds.

## Another server, or in again

On the computer: `s` (This computer), then `c`, and a new code from the server's Access screen. A computer that the server no longer lets in says so on its dashboard.

## A computer that joined the old way

A computer set up before people had their own accounts goes on working. Access lists it under **Joined the old way**: it belongs to nobody. Let it in with a code when it suits (steps 1 to 7); it then loses its old key, which is found by the computer's name. The screen says so before you let it in. The shared account of before ends by itself when its last key is gone.

Who has access, and taking it away: `accounts.md`.
