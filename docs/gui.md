# In a window

```sh
cairn gui                     # the board of the default workspace
cairn gui --workspace work    # the board of another workspace
```

The window works on macOS, Linux and Windows. You can make it as small as one task. When the board does not fit, scroll it.
Nothing goes past the side of the window. Cards, groups of agents and long text go on to the next line. When the header has no room, its tools (filter, views, settings) go on to a second line.
Use the mouse first. The bar at the bottom shows the keys that work now.
Under 800 pixels wide, it shows the keys only.

The window reads the board again when the node says it changed, and once a
minute. Changes from the command line, from an agent or from another device
show by themselves, in two seconds at most. The window also reads the board
when it becomes the active window.

When the window cannot read the board, a red band says so. It gives the
hour of the last read, and why the read failed. The window tries again every
2 seconds, and removes the band when a read succeeds.

## The board

- **Columns**: backlog, todo, current, done. Under todo, current and done, a
  band holds three lanes: blocked, watching, paused.
- **Card**: number, title, priority stripe, deadline, time against estimate,
  steps, labels, objective. `≡` means a description. `⊳2` means two tasks
  wait on it. `↻n` opens its series. An occurrence with an hour shows its
  day and hour under the title: `Fri 18 Dec · 10:30`.
- **Tip**: keep the pointer on a card, or push <kbd>i</kbd>, to see all its
  facts.
- **Focus**: tasks in focus come first in current, with a glowing dot.
- **Claude**: a ring shows a session on the task. Amber: it waits for you.
  Blue: it works.
- **Top line**: workspace pill, pages, search, filters, views, settings. On
  macOS, drag it to move the window.
- **Many filters**: the pills that do not fit fold into one chip, **+N**.
  Click it to see them. **×** removes one; a click changes it.
  **Save as a view…** and **Views** always stay in the window.
- **Pages**: Tasks, Objectives, Time, Series, Agents. <kbd>⇥</kbd> goes to
  the next page. <kbd>g</kbd> then <kbd>t</kbd>, <kbd>o</kbd>, <kbd>i</kbd> or
  <kbd>a</kbd> goes to one page.
- **Devices**: at the right of the bottom bar, the
  [sync state](devices.md#sync-state), and one mark for each device reached
  in the last two minutes. Click a mark to open Devices.
- **Read only**: a bar shows when a newer cairn wrote the board. Update cairn
  to change it.
- **Conflict**: ⚠ on a card shows a rule that two devices broke. Open the
  task to choose a way out. The sync state counts the conflicts; click it to
  list them.

## The mouse

| Do | Result |
|---|---|
| Click | Choose a card |
| Double-click | Open a card. On an empty part of a column: add a task there |
| Drag | Move a card to a column or a place. To done with an open step: cairn asks first |
| <kbd>⌘</kbd>-click, <kbd>⇧</kbd>-click | Gather cards (<kbd>Ctrl</kbd> on Linux). An action then applies to all |
| Right-click a card | Its menu: open, linked task, move, priority, labels, archive, focus, skip, delete |
| Right-click below a column | The board menu: new task in this column, search, archived, help, backups, labels, trash, export, import |
| Drag a gutter | Resize columns or the band. Double-click: take the size back |
| Drag a panel | Move it. Drag its corner to resize it |
| Click outside a panel | Close it. A new task with a title asks: keep editing, keep as a draft, or throw away |

## Keys

<kbd>?</kbd> shows every key, by group: four columns in a wide window, three in a small one. In a small window, scroll to see the rest. A sheet or a list that is taller than the window scrolls too.
The window shows the keys of your system: <kbd>⌘</kbd> on macOS, <kbd>⌃</kbd> (Ctrl) on Linux and Windows. This guide writes <kbd>⌘</kbd>. The main keys:

| Key | Action |
|---|---|
| <kbd>⌘N</kbd> | New task, in the column of the chosen card |
| <kbd>⏎</kbd> | Open the chosen task |
| <kbd>⌘K</kbd> | Palette: an action, a task number or title, an objective |
| <kbd>⌘F</kbd> or <kbd>/</kbd> | Search |
| <kbd>⇧F</kbd> | Filters |
| Arrows | Choose a card |
| <kbd>⇧</kbd> + arrows | Carry the chosen cards. Release <kbd>⇧</kbd> to drop, <kbd>esc</kbd> to cancel |
| <kbd>m</kbd>, <kbd>p</kbd> | Move to a column, set the priority |
| <kbd>l</kbd>, <kbd>t</kbd> | Open the task on its labels, on its deadline |
| <kbd>f</kbd> | Focus or unfocus |
| <kbd>o</kbd> | New task linked to the chosen one |
| <kbd>i</kbd> | Show all facts of the chosen task |
| <kbd>x</kbd> | Archive or unarchive |
| <kbd>⇧A</kbd> | Show the archived tasks |
| <kbd>⇧X</kbd> | Archive the whole column (cairn asks first) |
| <kbd>⌫</kbd> | Delete into the trash |
| <kbd>⇧T</kbd> | Trash |
| <kbd>⌘Z</kbd>, <kbd>⇧⌘Z</kbd> | Undo, redo |
| <kbd>⇧C</kbd> | Start a Claude session on the chosen task |
| <kbd>⇧L</kbd> | Labels |
| <kbd>⌘B</kbd>, <kbd>⇧B</kbd> | Make a backup, list the backups |
| <kbd>⌘E</kbd>, <kbd>⌘O</kbd> | Export all tasks, import tasks |
| <kbd>⌘1</kbd>…<kbd>⌘9</kbd>, <kbd>⌘0</kbd> | Open a view, show the whole board |
| <kbd>⌘⇧O</kbd> | Workspaces |
| <kbd>⌘,</kbd> | Settings |
| <kbd>⌘⇧D</kbd> | [Devices](devices.md) |
| <kbd>esc</kbd> | Release the card, close the panel |
| <kbd>⌘W</kbd> | Hide the window in the systray. The node stays |
| <kbd>⌘Q</kbd> | Quit cairn: every window, the systray and the node stop |

In a text field, the keys of a terminal work on macOS:

| Key | Action |
|---|---|
| <kbd>⌃A</kbd>, <kbd>⌃E</kbd> | Go to the start, to the end of the line |
| <kbd>⌃K</kbd> | Delete to the end of the line |
| <kbd>⌃U</kbd> | Delete to the start of the line |
| <kbd>⌘A</kbd> | Select all |

On Linux and Windows, <kbd>⌃A</kbd> selects all, and <kbd>Home</kbd> and <kbd>End</kbd> go to the start and the end of the line.

On Linux, the button at the top right holds the menu.

## A task, open

- **Tabs**: Details (<kbd>⌘D</kbd>), Trace (<kbd>⌘T</kbd>), Notes
  (<kbd>⌘J</kbd>).
- **Save**: cairn saves when you stop typing and when the form closes.
  <kbd>⌘S</kbd> saves now. <kbd>⌘⏎</kbd> saves from any field. A new task is
  made only by **Save**.
- **Cancel** puts back what the form changed. It does not undo changes made
  elsewhere.
- **Labels, objectives, blockers, links**: a list to tick. Type to narrow it.
  Type a new label to make it.
- **Steps**: click the box to tick. Drag to reorder. Double-click to rename.
  <kbd>⌫</kbd> removes the chosen steps after a question.
- **Deadline**: a calendar. Arrows move a day or a week, <kbd>t</kbd> goes to
  today, <kbd>⏎</kbd> takes the day. You can also type `2026-12-01` or `+3d`.
- **Reminders**: under the deadline, type `1d 1h`. `0` means at the deadline.
- **Conflict**: a bar names the broken rule, with one button for each way out.
  cairn chooses nothing for you.
- **Series**: an occurrence shows its rule, with **Edit the series…** and
  **Skip this one**. A change asks: this one only, or the whole series.
- **Rule** (a new task): type a rule, or click it to pick each part. cairn
  shows the next three days.
- **Notes**: the folder of the task's [notes](context.md). **Open the folder**
  opens it.

## Search, filters, views

- **Search** finds words in the number, title, description, steps and labels.
  <kbd>⏎</kbd> keeps it as a pill.
- **Filters**: column, priority, label, objective, due by, unblocked, series,
  focus. Each value shows how many tasks it keeps. Each filter is a pill; its
  × removes it. **Clear** removes all.
- In the filter menu: <kbd>space</kbd> adds a value. On a label, <kbd>a</kbd>
  makes a new pill that a task must also meet; <kbd>n</kbd> keeps the tasks
  without the label.
- **Views**: **Save as a view…** keeps the filters under a name.
  <kbd>⌘1</kbd>…<kbd>⌘9</kbd> open views. See [views](listing.md#views).

## Objectives

The page shows the tree of objectives at the left. The chosen objective shows
at the right: progress, time, sub-objectives, notes and tasks. See
[objectives](objectives.md).

- Arrows walk the tree. <kbd>→</kbd> opens a parent, <kbd>←</kbd> closes it.
- <kbd>⇧↑</kbd> <kbd>⇧↓</kbd> or a drag move an objective.
- <kbd>⏎</kbd> edits, <kbd>⌘⌫</kbd> deletes (cairn asks what becomes of its
  tasks), <kbd>t</kbd> shows its tasks on the board.
- A late objective, or one that waits on another, shows in the late colour.

## Time and series

- **Time**: a day, a week or a month (<kbd>1</kbd>, <kbd>2</kbd>,
  <kbd>3</kbd>), with the time of each task. Type `#42 45m` at the foot to add
  time. See [the timesheet](trace.md#how-long-the-work-took).
  Today and the days to come show what falls on them: each deadline (⚑) and
  each occurrence of a series still to make (↻), with its hour. Double-click
  a deadline to open its task.
- **Series**: each series with its rule, next days and occurrences.
  <kbd>e</kbd> edits, <kbd>s</kbd> skips the next, <kbd>x</kbd> stops,
  <kbd>r</kbd> resumes, <kbd>⌫</kbd> deletes. See [series](series.md).

## Agents

One card for each Claude session in the workspace: its state, what it does,
its task, its context and its tokens. See
[Claude Code](claude-code.md#the-sessions-running).

- **Go to session** shows its terminal (iTerm2, Terminal, Ghostty, kitty).
  Other terminals: **Copy the command**.
- **Open task**, **New task**, **Tie…** link a session to a task.
- A session out of the workspace — in no folder linked to it, holding none of
  its tasks — shows under the groups, in **Not in this workspace**, with a
  thin border. **Link this folder…** links its folder to the workspace, as
  `cairn workspace link` does.
- The groups: Waiting for you, Working, Idle, Unknown (silent for a long
  time), Done (it leaves 5 minutes after the end).
- Amber means silent for a long time, or a context above 70 %.
- The tab says the sessions idle out of all: `2/6`. It is red, and a
  notification comes, when a session waits for you.
- With `agents.permissions = true`, a session asks on its card: **Allow** or
  **Deny**, and **Answer…** for its questions. Claude Code, Codex and
  OpenCode ask there.

## Notifications

cairn tells you two things with a notification of the system:

| Notification | Click on it | Buttons (macOS) |
|---|---|---|
| A session waits for you | goes to the session's terminal | **Allow**, **Deny**, **Go to session** when it asks to use a tool; one button per option when it asks one question |
| A reminder of a deadline | opens the task in the window | **Done** sets the task done; **Later** shows it again in an hour |

- On macOS, the notifications come from cairn. The first one asks you to
  allow them.
- A notification of a session goes away when the session no longer waits.
- On Linux, a notification has no button.

`cairn gui --task 12` opens the window on task 12.

## Labels, backups, settings

- **Labels** (<kbd>⇧L</kbd>): <kbd>n</kbd> new, <kbd>r</kbd> rename,
  <kbd>c</kbd> colour, <kbd>⌘⌫</kbd> delete.
- **Backups** (<kbd>⇧B</kbd>): <kbd>⏎</kbd> restores one, after a backup of
  the board now. See [backups](backups.md).
- **Settings** (<kbd>⌘,</kbd>): three levels, **This device**, **Me**, **This
  board**. Each row says where its value comes from. **Set here** writes it at
  this level. **Use the shared value** removes it from this level.
- **Theme…**: nine schemes, or your own base16 `.yaml`. See
  [configuration](config.md#every-key).

## Git

With `git.on` true, a task with a worktree shows its git state: on the card,
`⎇ branch`, the commits not merged (`↑3`) and the files changed (`±2`, or
`clean`); in the form, the same under **Linked**, and the path. See
[a worktree per task](claude-code.md#a-worktree-per-task).

## The menu bar

The cairn item in the menu bar (macOS) or the tray (Windows, Linux) shows the
task in focus and its time, for example `#480 · 1h12m`. With no task in
focus, it shows **No focus**. Click it:

- **In focus since 09:41**: when the focus started.
- A task in focus has a tick. Choose it to take it out of focus.
- **Current**: the tasks in `current`. Choose one to put it in focus.
- **Leave the focus**: no task stays in focus.
- **Open the window**.
- **Quit cairn**: every window, the systray and the node stop.

The item shows while the node runs, also with the window closed. It reads
the board again every 20 seconds. Run it by hand with `cairn tray`.

## About

The menu **Options > About cairn** shows the version of cairn and the link to
its GitHub repository.

- Click the link to open it in the browser.
- Click the two-squares button to copy the link.

## Workspaces

The pill at the top names the workspace. Click it, or push <kbd>⌘⇧O</kbd>:

- Choose a workspace. It opens in its own window.
- **⋯** on a row, or a right click:
  - **Rename…**: a new name on every device.
  - **On every device** or **This device only**: the workspace syncs, or
    no device syncs it. See [devices](devices.md#what-syncs).
  - **Never on this device…**: this device forgets the workspace, its
    files kept or deleted. **Bring it here**, under **Not on this
    device**, takes it back.
- **Open a folder…**: open a board by its path.
- **New workspace…**: a name, a folder, a notes folder, a colour. See
  [Notes in Obsidian](notes-obsidian.md).
- Two workspaces with the same name, after a device joins: choose **Keep
  both**, **Merge**, or keep one. cairn makes a backup first. See
  [devices](devices.md#a-device-that-has-workspaces-of-its-own).

## Trash

A deleted task goes to the trash. <kbd>⌘Z</kbd> brings it back at once.
**Trash** (<kbd>⇧T</kbd>) lists the deleted tasks. **Put back**
(<kbd>⏎</kbd>) returns a task with its steps, labels, links and notes.
**Delete for good…** and **Empty the trash…** ask first. After 30 days, a
task goes by itself.
