# Raycast

The Raycast extension reaches your board from the launcher, without a
terminal or the window. It calls the `cairn` command with `--json`.

## Install it

The extension is not in the Raycast Store yet. Install it from the source:

1. Open a terminal in `integrations/raycast` of the cairn repository.
2. Run `npm install`.
3. Run `npm run dev`. Raycast opens the extension.
4. In the preferences of the extension, set **cairn command** to the full
   path of `cairn`. `which cairn` gives it.
5. Optional: set **Workspace**. Empty uses the default workspace.

## Commands

| Command | What it does |
|---|---|
| **Tasks** | Lists the tasks in `current` and `todo`. Type to search a title, a number or a label. |
| **New Task** | Adds a task: a title, and the column `backlog`, `todo` or `current`. |

## Actions on a task

In **Tasks**, select a task, then open the actions with **⌘K**.

| Action | What it does |
|---|---|
| Focus | Puts the task in focus. A task in `todo` goes to `current`. |
| Done | Puts the task in `done`. A task with an open step is refused. |
| Done with Its Steps | Puts the task in `done` and ticks its steps. |
| Add a Step | Adds a step to the task. |
| Add Time | Adds time spent today: `45m`, `1h30m`. |
| Copy the Number | Copies `#12`. |

A refusal shows its reason in a toast. `cairn` with the same command gives
its full text.
