# Several devices

```sh
cairn device pair                 # on a device of yours: a link that works once, for 10 minutes
cairn device join "cairn://join/…" # on the new device: it becomes yours too
cairn device list                 # your devices, this one marked
```

In the window, open **Devices** (<kbd>⌘⇧D</kbd>): from the **Options** menu,
the palette, or **Settings › This device**. It lists your devices, with when
each last synced, and **Remove…** for each other device. Under the list, two
tabs:

| Tab | What it does |
|---|---|
| **Add a device** | **Add a device…** shows the link as a QR code and as text, with the time left. **Copy** (⌘C) puts the link on the clipboard. **New code** makes another one. |
| **Join a device** | Paste the link of another device in **Join with a link**, and press ⏎ or **Join**. Text that is not a cairn link is refused under the field. |

The sheet opens on **Add a device**. **Add a device…** in the sync state
shows the link at once.

A link works once, and for ten minutes. A link used or expired is refused
(`ticket-spent`): make a new one with **New code**. Text that is not a cairn
link is refused (`not-a-ticket`).

The link carries where your device listens: its addresses on the local
network, and a relay for when the two devices are not on the same network.
It is about 100 characters long. A link made by an older cairn is still
read. An older cairn cannot read a link of this form: update both devices.
The two devices then speak directly to each other, with no account and no
server of cairn between them. Each device remembers where the others listen.

## A second device

1. On the device that has your boards, open **Devices** (<kbd>⌘⇧D</kbd>),
   or run `cairn device pair`.
2. On the new device, open cairn. With no board yet, the window opens on
   **Welcome to cairn**. Paste the link in **Join with a link** and press ⏎.
   Or run `cairn device join "cairn://join/…"`.
3. The new device gets each of your workspaces, with its name and colour.
   The window opens on the first one. On the first device, **Devices**
   closes and says **… joined this board**.

A workspace added later on one device appears on the others. A workspace
forgotten on one device (`cairn workspace forget`) is forgotten on all of
them; its folder stays on each device.

### A device that has workspaces of its own

A device that already has workspaces can join too. Each device then has the
workspaces of both. When both had a workspace of the same name, `home`
before all, nothing is lost: each device keeps the two, its own under the
name and the other under the name and the end of its id (`home-3dp8f1`).
`cairn workspace list` names them under `clashes`. Choose, on one device:

```sh
cairn workspace settle home --keep both --as office   # keep the two; the other one is now office
cairn workspace settle home --keep merge              # add the tasks of the other to this one
cairn workspace settle home --keep here               # keep the one of this device
cairn workspace settle home --keep there              # keep the one of the other device
```

In the window, a sheet asks the same once after the join; the switcher
(<kbd>⌘⇧O</kbd>) marks both with an amber dot, and **Rename…** renames
([window](gui.md#workspaces)). A backup of both is made before the choice.

Every device follows. A workspace left out keeps its folder on each device:
`cairn workspace add` names it again.

`cairn workspace rename office work-2` gives a workspace another name, on
every device. A name another workspace has is refused.

**Start a new board on this device** closes the welcome: the board of this
device starts empty.

## What syncs

Once two devices are yours, each node syncs with your other devices: when it
starts, after each change made on it, and every minute. A change made on one
device shows on your other devices that are on in less than a second; one
that missed it takes it at the next minute. It syncs your
settings at the level **Me**, the list of your devices, your workspaces,
and the board and trace of each of them. A device that does not answer is tried again at the next round; the
others go on. Two devices on at the same time sync; a device that was off
catches up when it is on again.

The files of each notes folder sync too, whatever they are. A file added,
edited or deleted on one device is added, edited or deleted on the others.
The node looks at the notes folder every two seconds: a few seconds after
the last write on disk (Obsidian, an agent), a round starts.
Files whose name starts with a dot stay on their device. A text note (`.md`,
`.markdown`, `.txt`) edited on two devices before they meet keeps both edits,
merged in one file, as the edits of a task's description are. Any other file
edited on two devices keeps the edit of the device it was made on; the other
version is put beside it, its name marked with the start of its hash:
`report (3fa2c1d0).pdf`. Each device keeps its own notes folder: one chosen
with **Notes folder** stays where it is.

A workspace that comes from another device does not take the files it
finds in its folder on this device. They move to `notes.orphan-<time>` in
the same folder, untouched, and do not sync. `cairn workspace check` names
them under **aside**.

What a device sends is sealed with a key that only your devices hold: a
device gets it when it joins. A relay on the way, or a server, sees only
sealed bytes, notes included.

Each device signs what it sends with its own key, and the other device
checks the signature against the key of that device in your list of
devices. Changes with a wrong signature are refused, with
`bad-signature`, and nothing of them is taken.

A workspace made with `--here`, or with **Keep it on this device only** in
**New workspace**, never syncs. The workspace switcher says **this device
only** beside it.

To stop or start the sync of a workspace later:

| Command | Result |
|---|---|
| `cairn workspace sync work --here` | No device syncs `work`. Each other device keeps its copy as it is now. |
| `cairn workspace sync work --everywhere` | `work` syncs with every device again. Each copy gets the changes of the others. |

In the workspace switcher, click **⋯** on the row of the workspace, then
**This device only** or **On every device**. **This device only** asks
first. `cairn workspace list` says `yes` under `here` for a workspace that
does not sync.

To keep a workspace off one device only, while your other devices keep it
and sync it:

| Command | Result |
|---|---|
| `cairn workspace leave work --yes` | This device forgets `work` and does not take it again. Its folder and notes stay on the disk. |
| `cairn workspace leave work --delete --yes` | The same, and its folder and all it holds are deleted from this device. |
| `cairn workspace take work` | This device takes `work` back, in the folder it had, at the next sync. |

- The default workspace cannot be left out. Make another one the default
  first.
- In the workspace switcher: **⋯** › **Never on this device…**. The sheet
  asks first, and lets you delete the files. The section **Not on this
  device** lists the workspaces left out, with **Bring it here**.
- `cairn workspace list` names them under `left`.

Each device has its own key, made on its first pairing and kept in the
keychain of the system. cairn keeps all its keys in one keychain entry,
`cairn` › `secrets`, and reads it once each time it starts: the system asks
for it at most once. A device is named by its host name.

## Remove a device

A device lost, sold or given away is removed from another of your devices:
**Remove…** beside it in **Settings › Devices**, or

```
cairn device remove "Ana's phone" --yes
```

It stops syncing at once: no device of yours meets it again. The key your
devices seal what they send with changes, and each of your devices takes the
new one at its next meeting, so the device removed cannot read what comes
after, on a server either. What it held before stays on it.

## Sync state

```sh
cairn sync show                   # the state, the changes waiting, and when each device was last met
```

- **up-to-date**: a device answered the last round, and it holds each change
  made here.
- **sending**: changes made here wait for the next round.
- **offline**: no device answered the last round. The changes made here wait
  until one answers.
- **alone**: you have no other device.

In the window, the key bar shows the state at its right end, with the number
of changes waiting: **● Up to date**, **● Offline · 3**. Hover over it: a
panel lists your other devices and the time each one was last met. With no
other device, the key bar shows no state.

## Recovery words

Your recovery words are 24 words that stand for your key. Make them on one
of your devices, and write them down on paper, away from your devices:

```
cairn recovery new
```

In the window: **Settings › Me › Recovery › Make new words…**. The words
are shown once. **Copy** (⌘C) puts them on the clipboard; **I wrote them
down** closes them. Making new words stops the old ones: only the words made
last work. `cairn recovery show` says when they were made.

To check the words you wrote down, type them when `cairn recovery check`
asks for them. A word that is wrong, or words out of order, are refused.
The words are never given on the command line, so they stay out of the
history of your shell.

## Lock a workspace

Each workspace is sealed on the disk: its board and its trace open only with
its key, which the keychain of the device keeps. Its notes stay as they are,
so other tools can read them.

A password keeps the key out of the keychain. Make your recovery words
first, then set the password; it is asked at the terminal:

```
cairn lock set
```

Each workspace has its own password. In the window: **Settings › This board ›
Lock › Set**, on the row named after the workspace. From then on, the
workspace is locked when the node starts and after `cairn lock close`
(**Lock now** in the window). While it is locked, nothing shows it, and an
agent is refused with `workspace-locked`. Your other devices keep their own
copy and go on.

Open it with `cairn lock open`, or with its password in the window. Lost
the password? Your recovery words open it: `cairn lock recover`, or
**Lost it? Your 24 words open it.** in the window. Then set a new password.
`cairn lock remove` takes the password off, and the key goes back to the
keychain.

New recovery words seal again the key of each workspace open on this
device. A workspace locked at that moment keeps the words made before,
until its password is set again.

## Your own server

Two devices that are never on at the same time do not meet. A server of
your own lets them: each device leaves there what changed, sealed, and
takes what the others left. The server sees only sealed bytes, and the
names of what it keeps. Nothing there grows old: a device off for a month
takes every change at its first sync, even with no other device on. With no
server, cairn works as above.

Run it with Docker, on a machine that is always on:

```sh
docker compose -f server/compose.yaml up -d
docker compose -f server/compose.yaml logs cairn   # the link to give your devices
```

Before you start it, put in `compose.yaml` the public address of the
machine and the port, `4919`, as `CAIRN_ANCHOR_ADDR` (`203.0.113.7:4919`).
For devices that cannot reach that port, give the server its own relay:
`RELAY_URL` (`https://relay.example.org`), behind a proxy that holds its
certificate. Its folder `/data` keeps the key of the server: keep the
volume, or the link changes.

Without Docker, `cairn anchor` runs it and prints the link. It reads:

- `CAIRN_ANCHOR_PORT`: the UDP port, `4919`;
- `CAIRN_ANCHOR_ADDR`: the public address put in the link;
- `CAIRN_RELAY_URL`: the relay of the server, if any;
- `CAIRN_ANCHOR_BYTES`: the room it keeps, one gigabyte;
- `CAIRN_ANCHOR_RATE`: the requests a device may make in a minute, 120.

Then, on each device:

```sh
cairn config set sync.server "cairn://join/…" --level device
```

In the window: **Settings › This device › Sync › Server**. The devices
then use the relay of the server, and no longer the public relays.

The server keeps two devices. A third one is refused with `anchor-full`;
free the room of a device you no longer have with
`cairn anchor forget <key>`, the key `cairn device list` gives. A device
that asks too much in a minute is refused with `anchor-busy`, and tries
again at the next round.

### All your devices lost

With your server and your recovery words, a new device gets your work back:

```sh
cairn config set sync.server "cairn://join/…" --level device
cairn device recover              # asks for the 24 words
```

In the window, **Welcome to cairn** has the same: the **Server** link, your
words, and **Recover**. Words that do not open what the server keeps are
refused with `other-words`; a device with no server, with `no-server`.

## Conflicts

Two devices apart can each make a change that is right alone and wrong
together: #3 waits on #9 here, #9 waits on #3 there. cairn keeps both, and
says so: `cairn conflict list` names each conflict, its tasks and the ways
out, and `task show` names the conflicts of its task. In the window, the
sync state counts the conflicts: click it to list them, each with its task,
the rule broken and **Open**. A card in a conflict carries ⚠, and its form
says the rule broken with one button per way out. Nothing is chosen for you; a way out is an ordinary change,
made from any device.

| Rule | What happened |
|---|---|
| `blocking-cycle` | tasks wait on each other |
| `counted-twice` | a task serves an objective and one under it |
| `waits-on-deleted` | a task waits on a task in the trash |
| `serves-deleted` | a task serves an objective deleted |
