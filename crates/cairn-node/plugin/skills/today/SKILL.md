---
name: today
description: Say what the person does today on the cairn board. Use when the person asks "what do I do today?", "my day", "start the day", "plan my day". The tasks in focus and in current, what is due today, the meetings of the day, the handoff of each current task, and three priorities proposed. Writes nothing.
---

# The day ahead

Facts read from cairn, then three priorities proposed. You write nothing and
move nothing: a move is proposed, one at a time, and done only on the
person's yes.

## The facts

1. **In hand** — the tasks in focus and in `current`:
   - `task_list {"filter": "focus", "fields": ["number", "title", "column"]}`
   - `task_list {"filter": "column:current", "fields": ["number", "title", "blocked_by", "steps", "due_in"]}`
2. **Due today** — `task_list {"filter": "due:<today>", "fields": ["number", "title", "column", "overdue", "series"]}`,
   keeping the ones not in `done`. `overdue` says how many days late.
3. **The meetings of the day** — among them, the tasks with a `series` not 0:
   an occurrence of a series, with its day and hour.
4. **The handoff of each current task** — in its notes (`task_show` names the
   directory), the `## Handoff` part of the newest `*-session-*.md` entry, and
   `summary.md` when there is none.
5. **What waits on the person** — `task_list {"filter": "column:blocked", "fields": ["number", "title", "reason"]}`.

## What to say

1. The meetings of the day, by hour.
2. What is late or due today.
3. Each task in hand, in one line: its title, its open steps, the next step its
   handoff names.
4. **Three priorities proposed**, each as `cairn#<n> — <title>` and one line of
   why, naming the facts it rests on: a deadline today, a task it frees
   (`blocks`), a handoff that says what comes next. Between two close ones,
   the one higher in its column comes first.

Leave out a part with nothing in it.
