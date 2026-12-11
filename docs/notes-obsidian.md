# Notes in Obsidian

How to open the notes of a workspace in Obsidian. cairn knows no note tool:
everything below is set up in cairn's workspaces and in Obsidian. What a task's
notes are is in [A task's notes](context.md).

## The notes inside the vault

A vault is a folder. By default a workspace keeps its notes in its own
folder, under `notes`. Name its notes inside the vault instead, one of two
ways.

**When the workspace is made.** In the window, the **New workspace** dialog
asks for its **Notes** under its folder: type the vault's folder, or
**Choose…** it. On the command line:

```sh
cairn workspace add garden ~/cairn/garden --notes ~/vaults/home/garden
```

Left empty, the notes stay in the workspace's folder.

**Later.** In the window's settings, **This board**, the **Notes folder** row
under **Files** takes another folder; empty, the notes go back to the
workspace's folder. On the command line:

```sh
cairn workspace notes garden ~/vaults/home/garden
cairn workspace notes garden     # back in the workspace's folder
```

Both write the `notes` of the workspace in `device.toml`. A folder the board
is under is refused: the board stays out of the vault.

The notes already written stay where they were until moved. The window says
so under the row, with **Move them** and **Leave them**; `cairn workspace
show` says `notes were in`, and `cairn notes move` moves them. Nothing is
moved into a folder that already holds something, and the MCP server never
moves them. An old folder left empty is followed without a word.
One workspace's notes are one folder of the vault: several workspaces may
share a vault, each in a folder of its own, so two boards never write into
the same task's folder. The board stays in the workspace's `folder`, outside
the vault: a board synced as a file by a vault's sync is a board two
machines may write at once.

**No symlink.** A vault copied or synced elsewhere may carry the link and not
the files. Name the notes where they are read.

## What Obsidian shows

`<notes>/tasks/42/` is task 42: its `summary.md`, its dated entries, the session
entries the hook writes, and whatever else was put there, PDFs included.
Obsidian's own `.obsidian/` folder sits at the vault's root, outside every
task's folder, and cairn never looks at it.

A note kept elsewhere in the vault — the meetings of the week, filed by
date — serves a task by carrying `cairn: 42` in its front matter, which
Obsidian shows as a property. An agent asked to gather task 42's resources
looks for it; cairn does not.

## What to leave alone

The task's folder is named by its number and nothing else: renamed, it no
longer serves the task. Files inside it may be renamed and moved between
subfolders freely; moved out, they no longer serve it.
