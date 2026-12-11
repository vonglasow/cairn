# How cairn works

What happens to a task between the moment you write it and the moment your
other devices show it, in five short parts.

## The node and its surfaces

![The window, the command line and Claude ask the node; the node keeps the board](../assets/site/how-node.svg)

One program, the node, runs for you on each device. It makes every change
and keeps the board: the tasks, the trace of what was done, the notes and the
backups. The window, the command line and Claude over MCP only ask it, so
they always show the same board. The node starts by itself when a surface
needs it. What it writes on the disk is sealed with the key of the
workspace: see [Lock a workspace](devices.md#lock-a-workspace).

## A change and its merge

![Two devices change the same task apart; the board keeps both changes](../assets/site/how-merge.svg)

Each device keeps the whole board, and works with no network. When two
devices meet again, each takes what the other changed, field by field: a
task moved on one and renamed on the other ends moved and renamed on both.
Nothing is lost and nothing waits for a server. When two changes break a
rule together, as two tasks that wait on each other, cairn says so and lets
you choose: see [Conflicts](devices.md#conflicts).

## Devices and keys

![Devices join with a ticket and share a key; a device removed gets no new key](../assets/site/how-keys.svg)

A second device joins with a ticket that the first one shows, as a link or a
QR code; a ticket works once. Your devices then share a key, and seal with
it all they send each other, directly or through a relay. A device lost or
sold is removed from another one: it stops syncing, and the key changes, so
it cannot read what comes after. See [Devices](devices.md).

## Your own server

![A device leaves its changes on your server; another takes them later](../assets/site/how-server.svg)

Two devices that are never on at the same time do not meet. A server of your
own, always on, keeps for each device what it left, sealed: it sees only
bytes it cannot read. A device off for a month takes every change at its
first sync. With no server, cairn works the same, as soon as two devices are
on together. See [Your own server](devices.md#your-own-server).

## Backups and the way back

![The board goes to backups; recovery words bring it back on a new device](../assets/site/how-backups.svg)

The node backs up the board on a schedule, to a folder, S3, SFTP or WebDAV,
and keeps the last ones. A backup restores the board as it was. If every
device is lost, your recovery words and your server bring it all back on a
new device. See [Backups](backups.md) and
[Recovery words](devices.md#recovery-words).
