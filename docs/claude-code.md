# With Claude Code

cairn ships a Claude Code plugin. With it, a session starts with the context
of the task it serves, writes what it learns where the next session will find
it, and counts its time against that task — without you repeating any of it.

## Installing it

```sh
cairn plugin show
```

prints the commands that install the plugin of the version of cairn you run,
to paste into Claude Code:

```
/plugin marketplace remove cairn
/plugin marketplace add vonglasow/cairn@vX.Y.Z
/plugin install cairn@cairn
```

A cairn built from source has no tag; `cairn plugin write` writes the plugin
into a folder beside the store — or the one the configuration's `plugin` key
names — and prints the two commands that install it from there. Written that
way, it is kept current: the next MCP server started by an upgraded cairn
writes it again. `cairn upgrade` prints the commands for the version it put in
place.

The plugin needs `cairn` and `jq` on the `PATH`. Its hook is a shell script:
on Windows, Claude Code runs it through Git Bash, and `jq` comes with
`winget install jqlang.jq`. Restart Claude Code once it is installed.

The plugin declares the cairn MCP server itself, at the `full` access level;
if you declared one by hand, remove it or declare it with the same command, or
Claude Code loads both and lists every tool twice:

```sh
claude mcp remove cairn
claude mcp add --scope user cairn -- cairn mcp serve --access full
```

### The plugin

`cairn plugin write` writes the plugin, named `cairn`, into the
`claude-plugin` folder of the data folder, and prints the two commands
that install it from there; `cairn plugin show` prints them without writing.
It takes the place of the plugin of 0.15: both are named `cairn`. It needs `cairn` and `jq` on the `PATH`.

## Words

In a conversation with Claude, "task" alone is Claude's own to-do list. A
cairn task is said **"task cairn"** and written **`cairn#123`** — beside
`AB#123` for Azure Boards, `PROJ-123` for Jira and `owner/repo#123` for GitHub.

## What a session does

**Attaching.** Say which task you work on — "let's work on cairn#123",
"work on cairn#42". Claude puts it in focus, which moves waiting work into
`current`, then reads from the task's notes `summary.md`, the latest dated
entries, its steps, and `ticket.md` when there is one. A task that is not in
`current` after it is put in focus, such as one in `blocked`, is said to
Claude by the plugin's hook: Claude tells you, and works on it only once you
answer.

**Choosing.** Ask what to work on. Claude lists the first five tasks of `todo`
and `current` that nothing blocks, in the board's order, and you pick one.
Claude ranks nothing.

**Working.** What was done or decided goes in the task's notes: a dated entry
per piece of work, and `summary.md` rewritten whole — never in the
description, which says what the task is. A task is split into steps rather
than into more tasks. A task done whose work does not hold is not reopened: a
new task linked to it is opened.

**Closing.** When the work is delivered, Claude writes what was delivered and
what was left out, rewrites the summary, puts the task in `done` and lets go
of the focus.

**A column worked through.** Asked to do the `todo` column, Claude reads it
again before each task and takes the first one: a task you add or move while
it works is taken in its place.

**Detaching.** When the subject changes or you stop, Claude updates the
summary and lets go of the focus. A session closed abruptly lets go of it
through the hook.

**The ticket, on demand.** A task tied to Azure DevOps carries the label `ado`
and the work item's id as a label of digits alone. Only when you ask ("load
the ticket") does Claude read it and rewrite `ticket.md` from it.

**An agreed approach.** When the configuration names an
[`[approach] label`](config.md#every-key), a task carrying it
is not coded before you agree on how: Claude writes `approach.md` in its notes
and waits.

## The session and the focus

The plugin's hook ties each session to its task through a session entry in the
task's notes, `<date>-session-<id>.md`, which says how to resume the session:

```
cd <the session's working directory>
claude --resume <session-id>
```

- Ten minutes without a message let go of the focus; the next message takes
  it again.
- A task worked on by several sessions keeps its focus until the last one
  stops.
- A focus let go from a board while a session is attached is taken again at the
  session's next message.
- A focus that has run long asks to be renewed; see
  [configuration](config.md#every-key).
- What the hook does is written in the task's trace as
  `claude session <id>`, and what the agent does as `claude-code`.

## The sessions running

`cairn agent list` lists every Claude session running, those of Claude
Desktop with those of a terminal, and the window's Agents tab shows them.
`tied` says whether a session is in the workspace: it holds one of its tasks,
or runs in a folder `cairn workspace link` linked to it. The default
workspace does not take a session that is in no linked folder.

Each session has a state:

| State | When |
|---|---|
| working | It works. |
| waiting | It waits for you: a permission or a question. |
| idle | It waits for your next message. |
| unknown | It works, but says nothing for `agents.silent` (10 minutes). |
| done | It ended. It leaves the list 5 minutes later. |

Claude Code says its state itself. Another agent, or its hook, says it with
`cairn agent report <session> <state> --agent <name> --seq <n> --message
"<text>"`. A report with a `--seq` lower than or equal to the last one is not
kept. The state stays on this machine: it does not sync.

From there:

- `cairn agent go <session>` brings its terminal to the front: iTerm2,
  Terminal and Ghostty on macOS, kitty on Linux. Any other terminal, an
  editor or Claude Desktop says the command that resumes it instead.
- `cairn agent start --folder <dir> --terminal <terminal> [--task <n>]
  [--worktree]` starts claude in a new tab, asked to work on the task when one is named,
  with `CAIRN_SOCKET` when the node runs on a socket of its own;
  `cairn agent terminals` names the terminals it starts in.
- `cairn agent tie <session> --task <n>` ties a session to a task, and
  `--title "<text>"` to a task made for it, put in current; the task goes in
  focus.
- With `agents.permissions = true`, a session asking leave to use a tool asks
  the window while one is open: allow, deny, or allow for good in the
  project's or your settings — `cairn agent answer <session> <answer>`. With
  no window open, the terminal asks as it always does.
- The questions Claude asks you are answered the same way:
  `cairn agent answer <session> --choice Postgres --choice "Tests, Docs"`, one
  `--choice` for each question in its order, the labels joined by commas where
  it takes several.

## A worktree per task

Two sessions in one checkout overwrite their work. Give each task a git
worktree of its own:

1. Turn git support on: `cairn config set git.on true`. It is off by default.
   In the window: Settings, level Board, section Agent, Git.
2. Start the session with `--worktree`:
   `cairn agent start --folder ~/code/cairn --terminal Ghostty --task 42 --worktree`.
   In the window, the **Worktree** box of the start sheet does the same.
   Click it to start in the folder itself.

cairn then:

- names the branch from the task's title: `write-the-sync-protocol`;
- makes the worktree in the repository of the folder:
  `<repository>/.worktrees/<branch>`, or uses the one there;
- writes `worktree.md` in the task's notes: the path and the branch;
- starts the session in the worktree.

A session that opens in that worktree puts the task in focus, and lets it go
when it ends.

While `git.on` is true, `cairn task show` and `cairn task list` give the
`git` of a task with a worktree:

| Field | Says |
|---|---|
| `branch` | The branch of the worktree. |
| `ahead` | The commits on it that the repository's own branch does not have. |
| `changes` | The files changed and not committed. |
| `there` | Whether the worktree is still there. |
| `path` | Where it is. |

In the window, the card shows a line: `⎇ branch ↑3 ±2`, or `clean`. The
form shows the same under **Linked**, with the path. A task done or dropped keeps its worktree: remove it with
`git worktree remove`.

| Refusal | When |
|---|---|
| `git-off` | `git.on` is false. |
| `worktree-of-what` | No `--task`. |
| `not-a-repository` | The folder is not in a git repository. |

## Which board a session uses

A session uses the workspace of the project it runs in — a project holding a
workspace's folder, its `.cairn` say — the way the command line does from
there, or the one its `.cairn.toml` names. At its start, the hook says which
workspace answers, and why. A project can also name one in its
`.claude/settings.json`:

```json
{
  "env": { "CAIRN_WORKSPACE": "work" }
}
```

See [workspaces](config.md#workspaces).

## Skills

The plugin carries these skills. Ask in your own words; Claude picks the
skill.

| Skill | Ask | What it does |
|-------|-----|--------------|
| `cairn` | "let's work on cairn#42" | Ties the session to the task, reads its notes, ticks each step as its work is checked, and writes a handoff in the task's notes at the end of the session. Before it works through a column, it proposes the tasks that can run in parallel, and the labels a task is missing; on your yes, it starts one agent per task. |
| `status` | "where am I?" | The tasks in focus and in `current` with their open steps, what was done since the last day worked, what is left in the version, what waits on you. |
| `today` | "what do I do today?" | The meetings of the day, what is due, each task in hand with its next step, and three priorities proposed. |
| `daily` | "what did I do yesterday?" | The last day worked: what moved, the time per task, what each handoff says comes next. |
| `weekly` | "my week" | The week: the tasks done, the tasks in hand, the objectives that moved, the time per day. |
| `split` | "split this spec into tasks" | Proposes tasks with their steps, blockers, labels and objective, reuses the tasks already on the board, and writes each one on your yes. |

`today`, `daily`, `weekly` and `status` write nothing.

After each commit made while a task is in focus, the hook reminds Claude of
the task's open steps: it ticks the ones finished and says which stay open.
