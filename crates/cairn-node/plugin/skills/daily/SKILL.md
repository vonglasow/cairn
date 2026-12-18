---
name: daily
description: Read back the last day worked on the cairn board. Use when the person asks "what did I do yesterday?", "my daily", "yesterday", or prepares a stand-up. Reads the trace, the timesheet and the handoff each session wrote. Writes nothing.
---

# The last day worked

cairn filters the facts; you read them and say what happened. You rank
nothing and write nothing.

## The day

The last day worked is the last day before today with at least one act in the
trace. Ask for the two weeks before today — `trace_list` with `since` fourteen
days ago and `until` yesterday — and take the day of the last act. Asked on a
Monday, that is Friday. A day the person names is taken as named. A day is
written `YYYY-MM-DD`; `until` takes the whole of its day.

## The facts

1. `trace_list {"filter": "since:<day> until:<day>"}` — every act: columns
   changed, steps ticked, tasks added and deleted. `by` says who;
   `claude session <id>` is a Claude Code session, `opencode session <id>` an
   OpenCode session.
2. `timesheet_show` with the same `since` and `until` — the time per task.
3. The handoffs of the day: in the notes of each task the acts name
   (`task_show` names the directory), the `## Handoff` part of each
   `<day>-session-*.md` entry.

## What to say

Per task: its title, the column it ended the day in, what moved — put in
`done`, steps ticked, blocked — its time, and what its handoff says comes
next. Then what waits on the person, from the handoffs. Short: a table once
there are more than a few tasks. What is not in the facts is not said.
