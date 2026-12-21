# Settings and workspaces

Nothing needs configuring: cairn keeps its board and its notes in the
workspace `home`, in its data folder, until told otherwise. The data folder is
`~/Library/Application Support/cairn` on macOS, `~/.local/share/cairn` on
Linux and `%APPDATA%\cairn` on Windows.

## Setting a key

Each board holds its own settings. There is no file to edit.

```sh
cairn config show                          # every key in force, and where it comes from
cairn config set pages.time hidden         # at the widest level the key permits
cairn config unset pages.time              # the value under it answers again
```

A value the key does not take is refused, naming the key. A key cairn does
not know is refused too. The window's settings (<kbd>⌘,</kbd>) write the same way.

## Levels

A setting has three levels. The most precise level wins:

1. **device** — this device only: the theme, the window;
2. **person** — you, in every workspace: your focus session, your pages;
3. **board** — every person on the board: series, archive, the name.

```sh
cairn config set pages.time hidden --level person   # for you only
cairn config set window.theme dark --level device   # for this device only
cairn config unset pages.time --level person        # the board's value applies again
```

Each key permits some levels only; `config show` names them, with the level
each value comes from. Without `--level`, the widest level the key permits is
used. A change applies at once, in the command line and the window.

## Language

cairn speaks English or French: the command line, the agent's tools and the
window. `language` is a person key: `system`, `en` or `fr`. `system`, the
default, follows `LANG`.

```sh
cairn config set language fr --level person
```

A command speaks the language set when it starts; the window changes at once.

## The node

`cairn` asks one node per person, which holds the boards. The first command
starts it; it stays to answer the next ones. When `cairn` is newer than the
node, after an upgrade or a build, the node stops and the command starts the
new one.

```sh
cairn node status   # the node, and the boards it holds open
cairn node stop     # stop it; the next command starts it again
cairn node stop --all   # stop it, and close the windows and the systray
```

Days are counted in the time zone of the computer, summer time included:
`today`, a deadline, the timesheet and the cut of a focus at midnight. The
node reads it when it starts (`TZ` changes it); stop the node after the time
zone changes.

## A board to try

```sh
CAIRN_WORKSPACE=~/try cairn fixtures              # fill ~/try with credible work
CAIRN_WORKSPACE=~/try cairn fixtures --from f.json   # or with a file of yours
```

A board that already holds tasks is left as it is.

## The command line

`cairn <thing> <verb> --help` says each command, with examples.

```sh
cairn task list --filter "column:current"  # a table to read
cairn task new "Try it" --desc - < notes.md
cairn completion zsh > ~/.zfunc/_cairn
cairn task show 3 --json           # the answer as JSON, for a script
```

With `--json`, a refusal is JSON on standard output too:
`{"error": …, "kind": …, "reason": …}`. `reason` is a word that does not
change; `kind` and the exit code tell four outcomes apart:

| exit | kind          | what happened                       |
|------|---------------|-------------------------------------|
| 0    | —             | done                                |
| 1    | `refused`     | the board said no, or it failed     |
| 2    | `usage`       | the command was not understood      |
| 3    | `unreachable` | the board could not be reached      |

A refusal goes to standard error. Text follows `LANG` (English or French) and
has no colour when it is not written to a terminal or when `NO_COLOR` is set.

## Which workspace answers

Every command finds its workspace by going down this list, and the first line
that says something answers:

```
1  a flag                 --workspace <name or folder>
2  the environment        CAIRN_WORKSPACE, a name or a folder
3  the current directory  under a workspace's folder, a project linked to it, or a .cairn.toml naming it
4  the default workspace  cairn workspace use
5  home                   the workspace home, in the data folder
```

`cairn workspace show` says which one answers and why: `flag`,
`environment`, `project`, `project file`, `default` or `home`.

- The environment and the flags are passing choices: they change nothing on
  disk, and the next command without them finds things as they were.
- `CAIRN_NOTES` names another notes folder for one run.
- Every place is absolute or starts with `~`. A relative place is refused.
- A folder that holds a 0.15 store is refused (`v1-workspace`): cairn never
  writes over it. `cairn migration apply` makes a copy of it; see
  [backups](backups.md#from-v1).

## Workspaces

A workspace keeps a board and its notes together in one folder, under a name:
one board for work, another for home.

```sh
cairn workspace add work                # names it, makes its folder in the data folder
cairn workspace add shop ~/cairn/shop   # or in a folder you name
cairn workspace add garden ~/cairn/garden --colour teal   # and the colour it wears
cairn workspace add notes ~/cairn/notes --notes ~/vaults/home   # its notes in a vault
cairn workspace add secret --here       # kept on this device only: it does not sync
cairn workspace use work                # the one used when nothing else says
cairn workspace list                    # each one, the default marked
cairn workspace show                    # which one answers, and why
cairn workspace forget play             # forgets it; its folder is left alone
cairn task list --workspace home        # another, for this command alone
```

The workspaces are in `device.toml`, in the data folder. A name is lowercase
letters, digits and dashes. A workspace this device does not know, or whose
folder is gone, is refused.

A command run from inside a workspace's folder answers from that workspace.
That is how the shell, the MCP server and the Claude Code plugin agree on a
board without a variable.

`cairn workspace link work ~/code/shop` links a project on this device only.
A project can name its workspace for every clone instead, in a `.cairn.toml`
at its root, versioned with it:

```toml
workspace = "work"
```

cairn looks for the file from the current folder up. It holds a name, never a
path: a name this device does not know is refused, never made. When a link and
the file both name one, the nearer to the current folder wins; at the same
folder, the link. `workspace show` says `project file` and the file.

`CAIRN_WORKSPACE=work` names a workspace for a whole session, the way
`--workspace` does for one command.

The window names the workspace in its title and opens another in a window of
its own. A folder opened by path from the window is remembered among the
recent folders, ten at most, which the window's switcher names.

An agent may see which workspace it answers from, never change it: adding,
using and forgetting a workspace are yours.

### A workspace's notes

A workspace can keep its notes elsewhere — in a vault a note tool opens:

```sh
cairn workspace notes work ~/vaults/work   # its notes there
cairn workspace notes work                 # back in its own folder
```

A folder the board is under is refused. See [Obsidian](notes-obsidian.md).

The notes already written stay where they were. `cairn workspace show` says
`notes were in` while they are there, the window's settings offer **Move
them** and **Leave them** under the row, and `cairn notes move` moves them at
once; `cairn notes move --leave` leaves them where they are, and nothing says
so again. Nothing is moved into a folder that already holds something. The
MCP server never moves them.

### Its colour and its name

```sh
cairn config set workspace.colour green   # one of the fourteen colours a label wears
cairn config set workspace.name home      # the name the window shows
```

A workspace wears a colour so two boards are told apart at a glance; not said,
one is read off its name.

### Its columns

A board gives each column the name you choose. The column keeps its meaning:
a task done goes to the column that means `done`, a blocked task to the
column that means `blocked`.

```sh
cairn config set columns.todo.name Next --level board        # the board shows NEXT
cairn config set columns.watching.on false --level board     # the board has no watching column
cairn config set columns.watching.on true --level board      # bring it back
```

| Column | Rename | Delete |
|---|---|---|
| `backlog`, `todo`, `current`, `done` | yes | no: cairn puts tasks there itself |
| `blocked`, `watching`, `paused` | yes | yes, when it holds no task |

- A deleted column refuses a task: `column-deleted`.
- A column that holds a task is not deleted: `column-not-empty`.
- You type the meaning, never the name: `--column todo`.
- In the window: *Settings › This board › Columns*.

## Every key

The site lists every key, what it takes and the levels it permits, under
*Configuration keys*.
