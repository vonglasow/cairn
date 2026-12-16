---
name: weekly
description: Read back a week on the cairn board. Use when the person asks "my week", "what did I do this week?", "weekly", or prepares a weekly review. Reads the trace, the timesheet, the objectives that moved and the handoff each session wrote. Writes nothing.
---

# A week

cairn filters the facts; you read them and say what happened. You rank
nothing and write nothing.

## The week

A week runs Monday to Sunday: the current one, or the previous one when asked
on a Monday. A week the person names is taken as named. A day is written
`YYYY-MM-DD`; `until` takes the whole of its day.

## The facts

From its Monday `since` to its Sunday `until`:

1. `trace_list` — every act of the week.
2. `timesheet_show` — the time per task and per day.
3. `objective_list {"filter": "state:active"}`, then `objective_report` of each with
   `since` and `until` — the objectives that moved. One that did not move is
   left out.
4. The handoffs of the week: in the notes of each task the acts name
   (`task_show` names the directory), the `## Handoff` part of each
   `*-session-*.md` entry dated in the week.

## What to say

1. The tasks put in `done`, with their time.
2. The tasks still in hand, with what their last handoff says comes next.
3. The objectives that moved, and how far.
4. The time of the week, per day.
5. What waits on the person, from the handoffs and the `blocked` column.

Short: tables once there are more than a few rows. What is not in the facts
is not said.
