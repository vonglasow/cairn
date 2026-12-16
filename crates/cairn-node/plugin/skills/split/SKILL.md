---
name: split
description: Split a spec, a PRD or a ticket into cairn tasks. Use when the person asks "split this spec into tasks", "make tasks from this PRD", "break this ticket down". Reads the text, proposes tasks with their steps, blockers, labels and objective, reuses the tasks already on the board, and writes nothing before the person's yes, line by line.
---

# From a spec to tasks

You propose; the person decides. Nothing is written on the board before the
person's yes, line by line.

## Read

1. Read the spec, the PRD or the ticket the person gives: a file, a link they
   paste, or text.
2. Read what the board has already:
   - `objective_list {"filter": "state:active"}` — the objectives a task may serve;
   - `label_list {}` — the labels in use; prefer them to new ones;
   - `task_search` with the main words of the spec — the tasks that already
     cover a part of it.

## Propose

One table, one row per task proposed:

| # | title | steps | blocked by | labels | objective | already there |
|---|-------|-------|------------|--------|-----------|---------------|

- **title** — the work, in the imperative, meaningful alone.
- **steps** — the pieces of the task, in order. A piece is a step, never a
  task of its own.
- **blocked by** — the rows, or the tasks on the board, that must be done
  first.
- **labels** — from the labels in use.
- **objective** — the objective it serves, when one fits.
- **already there** — the task on the board that covers it: propose to add
  to it (a step, a note) rather than a second task.

Then say what the spec leaves open: a question, an alternative, a part out of
scope.

## Write — on the person's yes, line by line

For each row the person accepts, as they accept it:

- a new task: `task_new` with its title, `steps`, `label`, `objective`, then
  `task_edit` with `blocker` once the tasks it waits on exist;
- an addition to a task already there: `step_new` for each step, a dated entry
  in its notes for the rest.

Say at the end what was written: each task as `cairn#<n> — <title>`.
