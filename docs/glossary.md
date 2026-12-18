# Words cairn uses

One word for each thing. The same word on every board, at the command line,
for an agent and on these pages.

## Where

| term | what it is |
|---|---|
| **workspace** | a named folder: its board, its settings, its notes |
| **board** | what a workspace holds: tasks, objectives, series, labels, views, settings |
| **store** | the files of a board in its workspace; you never name it |
| **page** | a part of the boards: tasks, objectives, time, series |

## Work

| term | what it is |
|---|---|
| **task** | a piece of work, with a number, in one column |
| **number** | the short name of a task, an objective or a series: `#42`, `◇3`, `↻2` |
| **column** | where a task stands: `backlog`, `todo`, `current`, `done`, and the band; a board may rename it |
| **band** | the three columns of stopped work: `blocked`, `watching`, `paused` |
| **order** | the place of a task in its column, the one you set |
| **priority** | `low`, `normal`, `high` or `critical` |
| **focus** | the tasks you work on now; their time runs |
| **focus session** | how long a task stays in focus before cairn asks to renew it |
| **step** | a piece of a task, done or not, named by its place in the task |
| **blocker** | a task in the way of another |
| **reason** | what is in the way and is not a task: "the client's answer" |
| **unblocked** | a task nothing stops: no open blocker, no reason |
| **link** | two tasks said to go together, both ways |
| **label** | a word on a task or an objective; it may have a colour |
| **deadline** | the day a task or an objective is wanted by |
| **estimate** | how long a task or an objective should take |
| **time spent** | the time a task was in focus |
| **archive** | where done tasks go to leave the board; they are kept |
| **trash** | where a deleted task waits 30 days, then goes for good with its notes; `trash restore` puts it back whole |
| **conflict** | a rule that two changes made at the same time broke; you choose |

## Why

| term | what it is |
|---|---|
| **objective** | what work is for: `active`, `on-hold`, `reached` or `dropped` |
| **dropped** | a task or an objective given up: done without being delivered, out of every count |
| **parent** | the objective another sits under, two levels deep at most |
| **waits on** | an objective another waits on; it warns, it never blocks |
| **progress** | how far the tasks and the steps of an objective are |
| **report** | what was done for an objective over a period, and the time it took |

## Again

| term | what it is |
|---|---|
| **series** | a task that comes back by a rule |
| **rule** | when a series comes back: `--every "monday 9:00"` |
| **occurrence** | one task a series made; one open at a time |

## What happened

| term | what it is |
|---|---|
| **trace** | every action done in cairn, by whom, from which device and surface |
| **entry** | one action in the trace |
| **timesheet** | the time spent, day by day, task by task |
| **notes** | the files beside a task or an objective: a summary, dated entries, any other file |

## Looking and keeping

| term | what it is |
|---|---|
| **filter** | what narrows a listing: a column, a priority, a label, an objective |
| **view** | filters kept under a name |
| **setting** | how a board, a person or a device works |
| **theme** | the colours the boards wear |
| **backup** | a copy of a board and its notes |
| **export** | a board written to one file, to read back with import |
| **migration** | a change to the board's format, or a v1 workspace brought into this cairn |
| **sync state** | whether a board is up to date, sending, offline or in conflict |

## Who

| term | what it is |
|---|---|
| **person** | someone who uses cairn |
| **device** | a computer or a phone a person uses |
| **recovery words** | 24 words, made once and written down, that stand for the key of the person: `cairn recovery new` |
| **lock** | a password on a workspace: while it is locked, nothing shows it; its password or the recovery words open it: `cairn lock open` |
| **server** | a machine of the person, always on, where devices that are not on together leave their sealed work: `cairn anchor` |
| **pairing ticket** | a link that makes another device yours: `cairn device pair`, then `cairn device join` on the other; it works once, for 10 minutes |
| **surface** | how a person reaches cairn: `desktop`, `phone`, `command-line`, `agent` |
| **access** | how far an agent may reach: read, write, full |

## Running

| term | what it is |
|---|---|
| **cairn** | the command line; it asks the node and prints what the node answers |
| **node** | the process of cairn that holds the boards of a device and answers the command line, the window and the agents: `cairn node status` |
| **agent state** | what an agent session does: working, waiting, idle, unknown or done: `cairn agent report` |
| **MCP server** | what lets an agent work on the board: `cairn mcp serve` |
| **plugin** | the Claude Code plugin that ties a session to a task |
| **device file** | `device.toml`, the workspaces this device knows and the default one |
| **debug mode** | `--debug` or `CAIRN_DEBUG=1`: cairn writes one line for each command, which `cairn debug report` packs |
