# Backups and exports

cairn puts each change on the disk before it answers. A power cut while it
writes leaves the board, its notes and its backups as they were before the
change or after it, never half written.

```sh
cairn backup new                 # a new backup of the board as it stands
cairn backup list                # every backup, with its number and date
cairn backup show 2              # when it was made, and what it holds
                                 # `holds 4 task(s) and 2 objective(s)`
cairn backup delete 2 --yes
cairn backup restore 2 --yes     # restore one; without a number, the most recent

cairn task export ~/tasks.json   # every task and objective, never over a file
cairn task import ~/tasks.json   # add the tasks of such a file, as new tasks
```

cairn makes a backup by itself every day, and always before `cairn migration
apply` and `cairn task import`. It keeps the last 14 automatic backups and
every one under 30 days; a backup made by hand is never removed.

```sh
cairn config set backup.every 6h    # how often; 1d by default, off stops them
cairn config set backup.kept 30     # how many automatic backups to keep at least
cairn config set backup.age 90d     # and every one younger than this
```

The window shows the same three values at the top of **Backups** (⇧B) and in
**Settings › This board › Backups**; `cairn backup list` says why a backup was
made: `automatic`, `import` or `migration`.

## Where backups go

By default the backups stay in the board's folder, on the same disk as the
board. Choose another place once, and every backup goes there too, sealed
with the key of your devices:

```sh
cairn backup place /Volumes/Backup/cairn --move          # a folder: a disk, a NAS mounted, iCloud Drive
cairn backup place s3://s3.eu-central-003.backblazeb2.com/backups/cairn --key 0035e1 --move
cairn backup place sftp://ana@nas.local/backups/cairn    # through the sftp of the system and its keys
cairn backup place https://cloud.example.org/remote.php/dav/files/ana/cairn --key ana
cairn backup place                                       # back to this computer only
```

cairn tries the place first: it writes a file there, reads it back and
removes it. It asks for the secret of S3 or the password of WebDAV and keeps
it in the keychain, never in the configuration. `--move` sends the backups
made so far too; `--try` only tries.

When the place cannot be reached, the backup is made on this computer and
waits; it goes there with the next backup that reaches it. `cairn backup
list` says when the place was last reached, or since when it is not, and how
many backups wait. In the window, **Backups** shows the same line and
**Change…** opens the place.

On a new device, recover your devices with your 24 words, then choose the
same place: `cairn backup list` shows the backups there, and `cairn backup
restore <n> --yes` brings one back.

## A board that cannot be read

When a file of the board does not read, cairn puts a copy of it aside in the
board's folder, `board.damaged-<day>T<time>.loro`, and never writes over it.
The window opens **This board cannot be read**, and the command line refuses
with `board-damaged`. There are two ways back:

- another device that holds the board gives it back at the next sync, and
  nothing done since that sync is lost;
- the last backup that reads puts back the board as it was then.

```sh
cairn workspace check            # what reads, the copy aside, the last backup that reads
cairn backup restore 4 --yes     # the backup it names
```

**Backups** marks a backup that cannot be read; restore another one.

`backup restore` sets a backup of now aside before replacing anything, so
picking the wrong one costs a command rather than the work it overwrote.

A backup is read in the shape it was written, never today's: one taken before
objectives existed says it holds none, rather than refusing to be read at all.

A backup is a folder in the
board's folder, `backups/<n>/`: the board, its trace and the notes as they
stood. `cairn backup restore` puts the notes back too, after a backup of what
stands; a backup that cannot be read is refused (`damaged-backup`) before
anything is replaced.

An export is a file of version 8. Beside each task and the objectives it
serves, it carries the time spent day by day (`"spent": {"2026-10-01": "2h"}`),
whether the task is in focus (`"focused": true`), every label with its
colour and, when it is not for both, its scope (`"scope": "objectives"`),
labels nothing carries included, and each objective's `parent` and
`waits_on`, the objectives they name written with it, and every series, its
rule, template, state and trace (see [series](series.md#carried-in-a-file)), and every
view, its name and its filters (see [views](listing.md#views)). All of it is optional, so a file
written by hand — fixtures, a board to show — says only what it needs, and may
count its days from the day it is read: `"deadline": "+3d"`, `"-1d"`, `"+2w"`,
the same in the keys of `spent`. An
export always writes the days as they are. A day that cannot be read refuses
the whole file before anything is added.

`cairn` writes version 8. A task says `column` and `reason` in place of
`state` and `because`. On a shared board, `spent` is the time of every person,
and `focused` is your focus only. A series says its `state`, `active` or
`stopped`. `cairn` reads versions 1 to 8, so a file written by cairn 0.15 comes
in whole.

The time comes in as time added by hand on its day, so the Time page shows it
where it was spent. A file of version 3 carries the total alone, and it is
added on the day the file is read. A task in
focus comes back in focus, which puts it under way as focusing does. A label
already on the board keeps its colour and its scope, and a view already named
here keeps its filters: nothing here is replaced.

## From v1

```sh
cairn migration show --from v1:main          # what ~/.cairn would become; nothing changes
cairn migration apply --from v1:work --yes   # make the v1 workspace work into this board
```

Without `--from` there is nothing to migrate, and cairn says so
(`nothing-to-migrate`): `cairn migration list` gives the format of the board and
the one this cairn writes.

`v1:` names a v1 workspace, `main` for `~/.cairn`, or a path. `v1` alone names
the v1 workspace of the same name as this one, and `main` for the default. When
the window opens on a board that holds no task and that v1 store holds tasks, it
asks: **Import** does the migration, **Not now** leaves it for later. The v1 store is
only read. Numbers, days, steps, links, labels, objectives, views, series, the
trace and the time stay as they were, and the notes are copied. The board must
hold no task yet. Before it changes anything, cairn keeps a copy of the v1
store in the board's folder, under `v1`.

```sh
cairn migration rollback --yes   # put the migrated board aside; use v1 again
```

The board is put aside in its folder, `rolled-back-<time>`, never deleted.
