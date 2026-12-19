# The first five minutes

A task, its column, its focus; the board in a window.
`cairn <thing> <verb> --help` says the rest of any command, with examples, and
the reference lists every command and every flag.

```sh
cairn task new "Write the spec"                # a task, numbered 1, in the backlog
cairn task edit 1 --column todo --priority high # what it carries changes by name
cairn task focus 1                             # what you are working on now
cairn task list                                # the board, column by column
cairn gui                                      # the board, in a window
```

Three ideas carry the rest. **A task stands in a column** — `backlog`, `todo`,
`current`, `done`, and three for work that is stopped — and inside a column
the order is the one you set. **An objective is what work is for**: a task
serves it, and it counts how far along its tasks are. **Nothing done is
forgotten**: every change is written down, so `cairn trace show 1` says what
happened to a task and `cairn timesheet show` how long the day's work took.

## Everything a task carries

```sh
cairn task new "Write the spec" --desc "the one that unblocks the rest" --column todo --priority high --label spec --label team --deadline 2026-09-01 --estimate 90m
cairn task edit 1 --title "Write the other spec" --desc "" --column current --priority critical --deadline 2026-09-15 --estimate 2h
cairn task edit 1 --label +urgent --label -spec
cairn task edit 5 --column blocked --blocker 3 --reason "the client's answer"
cairn task edit 5 --blocker -3   # the last thing out of its way puts it in todo
cairn task new "It does not hold" --link 4 --label bug   # task 4 says it too
cairn task edit 6 --link +2 --link -4
cairn task new "Read the spec" --label spec,team
cairn task new "Review PR #review !high ^friday"   # label review, priority high, due friday
cairn task new "Ship it" --steps - < steps.txt   # one line a step: [ ] to do, [x] done
cairn task new "Write the docs" --objective 1
cairn task new "Write the spec" --objective 1 --objective 2   # it serves both
cairn task edit 1 --objective +3   # one more, without naming the others
cairn task list      # each row says its column, priority, deadline and labels
                     # a task's steps are not listed: task show names them
cairn task list --filter "column:todo priority:high"  # only what carries all of it
cairn task list --filter "label:team label:urgent"  # both labels, not either
cairn task list --filter "objective:1"  # only what serves it
cairn task list --view Home                    # what a view keeps
cairn task search spec    # looks in the title, description, steps, deadline,
                          # estimate, time spent — not in the keys of --filter
cairn task show 1
cairn task delete 1               # into the trash, for 30 days
cairn task delete 1 --also 4      # several in one act: all of them, or none
cairn trash list                  # what is in the trash, and until when
cairn trash restore 1              # back from the trash, whole
cairn trash purge 1 --yes          # out of the trash for good, its notes too
cairn trash empty --yes           # every task in the trash, for good
cairn task edit 1 --also 4 --priority high   # edit, move, focus, unfocus, archive the same way
cairn task move 3 --first        # to the head of the ones it sits with
cairn task move 3 --after 1      # directly behind another
cairn task move 3 --last
cairn task focus 3               # this is what I am working on
cairn task focus                 # which ones are those again?
cairn task unfocus 3             # done with that one
cairn task unfocus               # done with all of them
cairn task archive 1             # archived, kept whole
cairn task archive --yes --filter "column:done"  # the whole column in one go
cairn task label sprint-12 --filter "column:done"  # mark a sprint before sweeping it
cairn task list --filter "archived"  # only what was taken off
cairn task unarchive 1           # back on the board
```

A new task's title can carry its fields: `#label`, `!priority` and
`^deadline`, a day as `--deadline` takes it or a weekday, today counted. A word
cairn does not understand stays in the title, and so does `#` before a number,
as `Fix #12`. `\#`, `\!` and `\^` keep the sign as text. A flag wins over a
sign. Only a new task reads them: an edit keeps the title as written.

| option | what it takes |
|---|---|
| `--title` | on `edit` only; `new` takes the title as its argument |
| `--desc` | any text |
| `--column` | `backlog` `todo` `current` `blocked` `watching` `paused` `done` — a new task starts in `backlog` |
| `--blocker` | the number of a task in its way; `+3` adds one, `-3` takes one away |
| `--reason` | what is in its way and is not a task cairn holds |
| `--link` | the number of a task it is linked to, shown on both; `+3` adds one, `-3` takes one away. A link has no kind and no direction, and any two tasks can be linked but a task and itself |
| `--priority` | `low` `normal` `high` `critical` — a new task carries `normal` |
| `--label` | one per flag or several at once: `--label spec --label team` and `--label spec,team` are the same thing. On `edit`, a label given plainly or as `+urgent` joins the others, `-spec` takes one away, and `=spec,team` says what the set becomes. See [labels](labels.md) for how a label is written |
| `--deadline` | a day: `2026-09-01`, and an hour if wanted: `"2026-09-01 14:00"` |
| `--remind` | a reminder, counted back from the deadline: `1d`, `1h`, `30m`, `2w`, `0` for at it; one per flag. With no hour, the deadline counts from 09:00. `-1h` takes one away, `=1d` says what they become. The node shows each as a notification of the system when it falls, with no window open; a task done or archived reminds no more. See [notifications](gui.md#notifications) |
| `--until` | hide the task from the board until a day: `+3d`, `2027-06-21`, or a time before the deadline: `15d`, `2w`. `task list` leaves it out and counts it per column; `task list --waiting` lists the tasks hidden; `task show` and `task list --number` still find it. Given empty, the task shows again. A time before the deadline needs a deadline. In the window: the field *Hidden until*, and the count at the head of a column, which shows them on a click |
| `--estimate` | a duration: `90m`, `1h30m`, `2h` — read back as `1h30m`. Kept to the second, so anything finer is refused rather than rounded away |
| `--spent` | the time spent, which is the time the task was in focus and the time added by hand. `+30m` adds time by hand today, `-15m` takes some back, and given plainly it sets the whole, the difference added today. It never falls below nothing, and a minute begun counts whole |
| `--steps` | the steps the task is split into, one a line: `[ ] its title` for one to do, `[x] its title` for one done, in their order; `-` reads them from standard input. On `edit` they replace the steps it had, and given empty it keeps none |
| `--objective` | the number of an objective this task serves; `+4` adds one, `-1` takes one away. Given empty, it sets the task loose |

A title is one line: a line break or a tab in it is refused, since neither survives a listing or a card. A description is several lines if it likes, but nothing a terminal would read as an instruction — an escape, a bell — gets in, and a label is one line like a title. A description too long to type is read from standard input, named as `-`: `cairn task new "Write the spec" --desc - < notes.md`. Given empty, an option clears what was there. `task show` says since when a task has stood in its column — `in todo since 2026-09-26 · 9 days`, `in_column_since` to a machine — read off what was done to it. Deleting a task
deletes its steps with it. Add `--json` to any command to be answered as a
machine — including when it refuses.

## A task given up

```sh
cairn task drop 4 --reason "the client changed their mind"
cairn task undrop 4   # back in the column it left
```

A dropped task goes to `done`, marked dropped, its steps as they are. It
leaves the progress of every objective it counts in, blocks nothing, and
leaves the `unblocked` filter. Its time spent still counts. A dropped occurrence of a
series counts as skipped. A task moved out of `done` is no longer dropped. In
the window, **Drop…** and **Bring back** are in a card's menu; the card says
`⊘` and why.

## What cairn answers a script

| code | what it means |
|---|---|
| `0` | it worked |
| `1` | understood, and refused — a title that is empty, a state that is not one — or something nobody foresaw went wrong |
| `2` | not understood at all — a flag that does not exist, a number that is not one |
| `3` | the store could not be used — unreadable, out of date, or nothing may write to it |

Code 3 is the one worth branching on: nothing was wrong with the command, so
the same command may well work once the store is reachable again.

Asked for `--json`, a refusal says the same as a document a machine reads:
`{"error": "task 4: there is no such task", "kind": "refused", "reason":
"no-such-task"}`. The kind is `refused`, `usage`, `store` or `failed`, and the
reason is a word that stays the same when the sentence is reworded — the thing
to branch on. A deletion refused for want of `--yes` names what it would have
taken.

cairn says a refusal on two lines: the reason and what was found, then why
and what to do next.

```
refused  no-such-task: 99
  No task has this number. cairn task list shows the tasks.
```

## Reporting a bug

1. Run the command that goes wrong again with `--debug`:
   `cairn --debug task edit 4 --done`. For the window: `cairn --debug gui`.
2. Run `cairn debug report`.
3. Attach the archive it writes to an
   [issue](https://github.com/vonglasow/cairn/issues). None of the text you
   typed is in it.

`--debug`, or `CAIRN_DEBUG=1` for every run of a shell, writes one line for
each command: the time to the millisecond, the action, each argument
a text only by its length, what was answered and how long the node took.
In the window, each page turn also writes a line: the page, the time to
load it and the time until it shows. `cairn debug report` packs
these lines, the last twenty runs of the node, into a `.tar.gz` in the current
folder.
