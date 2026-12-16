# Listing, search and views

Two commands answer with several tasks. `task list` narrows by facts from a
closed set — the column, the priority, a label. `task search` looks for words
in everything a task says. Both narrow the same way, and the window, the command line and an agent
all use the same search.

## Narrowing a listing

```sh
cairn task list                                # the board, column by column
cairn task list --filter "column:todo priority:high"  # only what carries all of it
cairn task list --filter "label:team label:urgent"  # both labels, not either
cairn task list --filter 'label:core|sync -label:wip'  # core or sync, and not wip
cairn task list --filter "objective:1"  # what serves 1 or a sub-objective of it
cairn task list --filter "objective:=1"  # 1 alone
cairn task list --filter "due:2026-10-01"     # due on or before that day
cairn task list --filter "blocked-by:3"  # what task 3 is in the way of
cairn task list --filter "unblocked"  # what nothing stops: no open blocker, no reason
cairn task list --filter "focus"  # in focus; -focus, the others
cairn task list --filter '#25 #18'       # those tasks, archived or not
cairn task list --filter "series:0"  # occurrences of a series; series:3 for one
```

Everything named has to hold. A listing is flat and in the board's order:
column first, then the place you set.

- A column or a priority that does not exist is refused, naming those that do.
- An objective nobody made answers nothing.
- A task with no deadline is not "due before" anything.
- A number no task carries is said under `unknown` in JSON.

## One filter expression

Every list command takes `--filter` with one expression. The syntax is the
same for each list. The [reference](commands.html) lists the keys of each command.

```sh
cairn task list --filter "column:todo label:core -label:wip"
cairn task list --filter "label:core|sync due:2026-12-18 unblocked"
cairn task list --filter 'objective:=9 "sync tests" #12'
cairn objective list --filter "state:open priority:high"
```

| You write | It keeps |
|---|---|
| `key:value` | what has this value |
| `-key:value` | what has not this value |
| `key:a\|b` | what has a or b |
| `key` alone | a flag: `focus`, `unblocked`, `archived` |
| `-focus` | the tasks not in focus |
| `objective:=9` | objective 9 itself, not its sub-objectives |
| `#12` | task 12 |
| a word, `"two words"` | the tasks that say it |

- `due` is the last day of a deadline. `blocked-by` is the blocker.
- A key the list does not know is refused: `filter-not-understood`. The
  refusal names the keys the list knows.
- `--filter` and `--view` combine: all must hold.
- `task search`, `task archive` and `task label` take `--filter` too.
- Over MCP, `filter` is one argument with the same expression.
- In the window, the search takes the same expression. While you type, the
  search proposes the keys, and the values of `column`, `priority` and
  `label`. Choose one with **↑↓** and **⏎**, or click it.

## What was archived

Archiving takes a task off the board without deleting it: it keeps its column,
its trace and everything it carries.

```sh
cairn task archive 1
cairn task archive --yes --filter "column:done"  # a whole column at once
cairn task label sprint-12 --filter "column:done"  # mark a set before sweeping it
cairn task list --filter "archived"  # only what was archived
cairn task list --filter "with-archived"  # both
cairn task unarchive 1
```

Every listing leaves the archived out until asked. `task show` answers an
archived task either way. In the window, <kbd>x</kbd> archives or unarchives the card
under the cursor, and <kbd>⇧A</kbd> shows what was archived, written faintly.

## Searching

```sh
cairn task search spec                    # every word has to be found
cairn task search spec --filter "column:todo"  # narrowed like a listing
cairn task search T010 T013 --any         # any of the words
```

A search looks in a task's title, description, steps, number, column,
priority, labels, deadline, estimate and time spent, ignoring case. It does not
look in what a task carries about other tasks — what it serves, what blocks it.
A number is looked for as text, so `228` also finds `1228`.

With `--any`, the JSON says under `matched` which tasks each word found,
including the words that found none.

The window searches the same way, and filters by the same narrowings: column,
priority, label, objective, a day due by, unblocked, series, focus. Each value of a filter
says how many tasks it would keep.

## What a row carries

A row is the number, the title, and what the task carries:

```
#12  Write the spec  · current  · high  · 2026-10-09  · backend sprint-172  · ⊳2
```

With `--json`, a row carries every fact of the task, and `described` rather
than the description, which `task show` gives. It also carries facts worked
out as it answers:

| field | what it says |
|---|---|
| `blocks` | how many open tasks name it as a blocker |
| `overdue` | how many days past its deadline |
| `due_in` | how many days left before it, 0 on the day |
| `age` | how many days since it last changed column |
| `objective_late` | an objective it serves is past its deadline and not reached |

## Long boards

A listing can be cut down, which matters most to an agent:

```sh
cairn task list --json --fields number --fields title   # only those fields
cairn task list --limit 50 --offset 100                 # a page; total says how many in all
cairn task list --count column                           # only how many per column
cairn task list --count label                           # only how many per label
cairn task search spec --limit 50                       # a search pages the same way
```

`--fields` shapes the JSON only; the line a person reads stays the same. A
field a row does not carry is refused, naming those it does. A page says what
it holds — `tasks 101 to 150 of 312`.

## Views

A view keeps the filters of a listing under a name — the flags `task list`
takes, and a search — and opens them again in one act:

```sh
cairn view new Home --filter "objective:1"  # in place 1, the window's ⌘1
cairn view new Shopping --filter "label:shopping column:todo"
cairn view new Spec --filter "spec"
cairn view list                                   # in their places, with what each keeps
cairn view show Home                              # and the tasks outside it touching one it keeps
cairn task list --view Home --filter "column:current"  # a filter beside it narrows further
cairn view edit Shopping --name Groceries --place 1 --filter "column:"
cairn view delete Groceries                       # the view alone; nothing else changes
```

- A view holds at least one filter or a search, and its name is one no other
  view has.
- Its place is the key that opens it on a board: <kbd>⌘1</kbd>…<kbd>⌘9</kbd> in the window.
- It is kept in the board, so a backup and an export carry it.
- A label it names follows a rename. Deleting an objective a view names asks
  what becomes of the view.
- Keeping, changing or deleting a view changes no task and writes no trace.
