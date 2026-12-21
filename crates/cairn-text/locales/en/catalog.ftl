# The help of every action: short, does, example, and each argument.

-bin = cairn

task-new-short = Make a new task
task-new-does = Make a new task, carrying whatever of its attributes were given.
task-new-example =
    { -bin } task new "Write the spec" --column todo --priority high --label spec --deadline 2026-09-01
    { -bin } task new "Ship it" --objective 2
    { -bin } task new "Write the spec" --desc - < notes.md
task-new--title = what the task is called; #label, !priority and ^deadline in it set them, \# keeps the sign as text
task-new--desc = what the task is; what was done or decided goes in its notes
task-new--column = the column it sits in
task-new--priority = the priority it carries
task-new--label = a label it carries; when changing, x or +x adds one, -x takes one off, =x replaces them all
task-new--ref = a reference to a thing outside cairn, prefix:suffix (ado:74337); one task only carries it; when changing, x or +x adds one, -x takes one off, =x replaces them all
task-new--blocker = the number of a task in its way; when changing, 3 or +3 adds one, -3 takes one away, =3 replaces them all
task-new--link = the number of a task it is linked to; when changing, 3 or +3 adds one, -3 takes one away, =3 replaces them all
task-new--reason = what is in its way and is not a task cairn holds
task-new--deadline = the day it is wanted by, and an hour if wanted: 2026-09-01 14:00
task-new--remind = a reminder before the deadline: 1d, 1h, 0 for at it
task-new--until = hidden from the board until a day: +3d, 2027-06-21, or a time before the deadline: 15d; empty to show it again
task-new--estimate = how long it should take
task-new--spent = the time spent on it, the time in focus included; +30m adds time today, -15m takes some back
task-new--objective = the number of an objective it serves; when changing, 4 or +4 adds one, -1 takes one away, =4 replaces them all
task-new--steps = its steps, one a line: "[x] its title" for one done, "[ ] its title" for one not; they replace the steps it had
task-new--every = a rule it comes back by, in plain words: every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31; the task is its first occurrence
task-new--after-done = count the rule from the day the last one is done, rather than on the calendar
task-new--from = the day the rule counts from; today when it is not said

task-list-short = List tasks, all of them or only some
task-list-does = List every task, or only the ones carrying everything named. A task has to carry all of it, not one of it. Given numbers, only those tasks, archived or not, the answer saying under unknown which number is no task. Each row carries every field, or only the fields named. Given a limit or an offset, only that page of them, in the board's order, the answer saying under total how many there are in all. Given count, no row: only how many sit in each column or carry each label.
task-list-example =
    { -bin } task list
    { -bin } task list --filter "column:todo priority:high"
    { -bin } task list --filter "label:team archived"
    { -bin } task list --filter '#25 #18'
    { -bin } task list --limit 50 --offset 100
    { -bin } task list --count state
task-list--column = keep only the tasks sitting in this column
task-list--priority = keep only the tasks carrying this priority
task-list--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
task-list--ref = keep only the task carrying this reference; ado: keeps every reference with this prefix
task-list--objective = keep only the tasks serving this objective or one of its sub-objectives
task-list--deadline-before = keep only the tasks whose deadline is on or before this day
task-list--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
task-list--focus = keep only the tasks in focus
task-list--no-focus = keep only the tasks not in focus
task-list--archived = keep only the archived tasks, instead of the ones still on the board
task-list--with-archived = keep both the tasks on the board and the ones taken off it
task-list--waiting = keep only the tasks hidden until a day to come
task-list--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
task-list--blocker = keep only the tasks this task is in the way of
task-list--view = the name of a view, whose filters keep the tasks first; any filter beside it narrows further, and the tasks outside it touching one it keeps are named under outside
task-list--number = the number of a task to answer, and no other; named twice, both — archived or not, and a number no task carries said under unknown
task-list--fields = the fields each task's row carries in the JSON answer, among number, title, column, archived, priority, labels, blocked_by, linked, reason, deadline, estimate, time_spent, objectives, described, series, blocks, overdue, due_in, age, objective_late, dropped; every one when it is not named
task-list--count = answer no row, only how many of the tasks kept sit in each column (state) or carry each label (label), and under total how many there are in all
task-list--series = keep only the occurrences of this series, by its number; named alone, or 0, the occurrences of every series
task-list--limit = answer at most this many tasks, in the board's order, the answer then saying under total how many there are in all
task-list--offset = leave out this many tasks first, in the board's order, the answer then saying under total how many there are in all; past the last one, no task
task-list--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command
task-list--search = keep only the tasks carrying every word of it, wherever among their facts

task-show-short = Show what a task carries
task-show-does = Show what a task carries, its steps, how far along it is, and where what was written about it elsewhere lives. That directory is where a dated note of the work goes — one file per entry, added beside the others — rather than into the description, which an edit rewrites whole.
task-show-example = { -bin } task show 1
task-show--number = the number of the task

task-edit-short = Change what a task carries
task-edit-does = Change what a task carries. Put in done while one of its steps is still open, it is refused unless confirmed; confirmed, its steps are ticked with it.
task-edit-example =
    { -bin } task edit 1 --column current --estimate 2h
    { -bin } task edit 1 --label +urgent --label -spec
    { -bin } task edit 5 --column blocked --blocker 3 --reason "the client's answer"
task-edit--number = the number of the task
task-edit--title = what the task is called
task-edit--desc = what the task is; what was done or decided goes in its notes
task-edit--column = the column it sits in
task-edit--priority = the priority it carries
task-edit--label = a label it carries; when changing, x or +x adds one, -x takes one off, =x replaces them all
task-edit--ref = a reference to a thing outside cairn, prefix:suffix (ado:74337); one task only carries it; when changing, x or +x adds one, -x takes one off, =x replaces them all
task-edit--blocker = the number of a task in its way; when changing, 3 or +3 adds one, -3 takes one away, =3 replaces them all
task-edit--link = the number of a task it is linked to; when changing, 3 or +3 adds one, -3 takes one away, =3 replaces them all
task-edit--reason = what is in its way and is not a task cairn holds
task-edit--deadline = the day it is wanted by, and an hour if wanted: 2026-09-01 14:00
task-edit--remind = a reminder before the deadline: 1d, 1h, 0 for at it
task-edit--until = hidden from the board until a day: +3d, 2027-06-21, or a time before the deadline: 15d; empty to show it again
task-edit--estimate = how long it should take
task-edit--spent = the time spent on it, the time in focus included; +30m adds time today, -15m takes some back
task-edit--objective = the number of an objective it serves; when changing, 4 or +4 adds one, -1 takes one away, =4 replaces them all
task-edit--steps = its steps, one a line: "[x] its title" for one done, "[ ] its title" for one not; they replace the steps it had
task-edit--replace = a piece of the description to change, there exactly once; --by says what goes in its place
task-edit--by = what goes in place of the piece --replace names; empty takes it out
task-edit--every = a rule it comes back by, in plain words: every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31; the task is its first occurrence
task-edit--after-done = count the rule from the day the last one is done, rather than on the calendar
task-edit--from = the day the rule counts from; today when it is not said
task-edit--series = change the series it is an occurrence of as well, for the ones to come: whatever of its title, priority, labels, estimate, steps and objectives is named
task-edit--also = another one taken in the same act as the number — every one of them, or none

task-delete-short = Delete a task, into the trash
task-delete-does = Delete a task: it goes to the trash for 30 days, then it is deleted for good, its notes included.
task-delete-example =
    { -bin } task delete 1
    { -bin } task delete 1 --also 4 --also 7
task-delete--number = the number of the task
task-delete--also = another one taken in the same act as the number — every one of them, or none

trash-list-short = List the tasks in the trash
trash-list-does = List the tasks in the trash, the last deleted first, with the day each one goes for good.
trash-list-example = { -bin } trash list

trash-restore-short = Put a task back from the trash
trash-restore-does = Put a task back from the trash, whole: its column, its place, its steps, labels, links and notes.
trash-restore-example = { -bin } trash restore 8
trash-restore--number = the number of the task

trash-purge-short = Delete a task in the trash for good
trash-purge-does = Delete a task in the trash for good, its notes included.
trash-purge-example = { -bin } trash purge 8 --yes
trash-purge--number = the number of the task

trash-empty-short = Empty the trash
trash-empty-does = Delete every task in the trash for good, their notes included.
trash-empty-example = { -bin } trash empty --yes

conflict-list-short = List what merges left that breaks a rule
conflict-list-does = List each conflict: a rule two devices broke together, as a blocking cycle, a task serving an objective and one under it, a task waiting on a deleted one, or serving a deleted objective. Each one names its tasks and the ways out; nothing is chosen for you.
conflict-list-example = { -bin } conflict list

task-search-short = Look for a task by anything it carries
task-search-does = List every task carrying everything named, wherever among its facts each one sits — or, with any, every task carrying at least one of it, the answer then saying under matched which tasks each thing named matched. Each row carries every field, or only the fields named. Given a limit or an offset, only that page of what it kept, in the board's order, the answer saying under total how many it kept in all, and matched speaking only of the tasks on the page.
task-search-example =
    { -bin } task search spec
    { -bin } task search spec team --filter "column:todo"
    { -bin } task search T010 T013 --any
    { -bin } task search spec --limit 50 --offset 100
task-search--named = what to look for, read the way it is shown
task-search--any = keep a task carrying any one of what is named rather than all of it, and say under matched which tasks each one matched
task-search--column = keep only the tasks sitting in this column
task-search--priority = keep only the tasks carrying this priority
task-search--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
task-search--objective = keep only the tasks serving this objective or one of its sub-objectives
task-search--deadline-before = keep only the tasks whose deadline is on or before this day
task-search--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
task-search--focus = keep only the tasks in focus
task-search--no-focus = keep only the tasks not in focus
task-search--archived = keep only the archived tasks, instead of the ones still on the board
task-search--with-archived = keep both the tasks on the board and the ones taken off it
task-search--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
task-search--fields = the fields each task's row carries in the JSON answer, among number, title, column, archived, priority, labels, blocked_by, linked, reason, deadline, estimate, time_spent, objectives, described, series, blocks, overdue, due_in, age, objective_late, dropped; every one when it is not named
task-search--limit = answer at most this many tasks, in the board's order, the answer then saying under total how many there are in all
task-search--offset = leave out this many tasks first, in the board's order, the answer then saying under total how many there are in all; past the last one, no task
task-search--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

task-archive-short = Archive a task, keeping everything it carries
task-archive-does = Archive a task. Everything it carries is kept, and it can be unarchived; deleting is the other thing.
task-archive-example =
    { -bin } task archive 1
    { -bin } task archive --filter "column:done"
task-archive--number = the number of the task
task-archive--also = another one taken in the same act as the number — every one of them, or none
task-archive--column = keep only the tasks sitting in this column
task-archive--priority = keep only the tasks carrying this priority
task-archive--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
task-archive--objective = keep only the tasks serving this objective or one of its sub-objectives
task-archive--deadline-before = keep only the tasks whose deadline is on or before this day
task-archive--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
task-archive--focus = keep only the tasks in focus
task-archive--no-focus = keep only the tasks not in focus
task-archive--archived = keep only the archived tasks, instead of the ones still on the board
task-archive--with-archived = keep both the tasks on the board and the ones taken off it
task-archive--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
task-archive--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

task-unarchive-short = Unarchive a task, back on the board
task-unarchive-does = Unarchive a task: it is back on the board, as it was.
task-unarchive-example = { -bin } task unarchive 1
task-unarchive--number = the number of the task

task-label-short = Put a label on every task a narrowing reaches
task-label-does = Put a label on every task the narrowing reaches, keeping the ones each already carries.
task-label-example = { -bin } task label sprint-12 --filter "column:done"
task-label--put = the label to put on them
task-label--column = keep only the tasks sitting in this column
task-label--priority = keep only the tasks carrying this priority
task-label--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
task-label--objective = keep only the tasks serving this objective or one of its sub-objectives
task-label--deadline-before = keep only the tasks whose deadline is on or before this day
task-label--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
task-label--focus = keep only the tasks in focus
task-label--no-focus = keep only the tasks not in focus
task-label--archived = keep only the archived tasks, instead of the ones still on the board
task-label--with-archived = keep both the tasks on the board and the ones taken off it
task-label--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
task-label--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

task-move-short = Move a task in the order
task-move-does = Move a task to another place among the ones it sits with, or into another column and a place in it, in one act — behind a task in another column, it goes into that column; the tasks named under also follow it there, one behind the other, in the same act. Moved into done while one of its steps is still open, it is refused unless confirmed; confirmed, its steps are ticked with it.
task-move-example =
    { -bin } task move 3 --first
    { -bin } task move 3 --after 1
    { -bin } task move 3 --column todo --after 1
task-move--number = the number of the task
task-move--first = put it at the head of the ones it sits with
task-move--after = put it directly behind this task, in this task's column
task-move--last = put it behind all the ones it sits with
task-move--column = the column to move it into first, in the same act
task-move--also = another one taken in the same act as the number — every one of them, or none

task-focus-short = Put a task in focus, or say which ones are
task-focus-does = Put a task in focus alongside whatever else is being worked on, or name every task in focus. Several can be at once. A task in backlog, todo, paused or watching goes into current, at its head, as it takes the focus; one blocked is refused while a reason or an open task stops it, and one done is refused. Each task in focus says how long its session has been up; focusing one already in focus renews its session once it is past the length the configuration gives.
task-focus-example =
    { -bin } task focus 3
    { -bin } task focus
task-focus--number = the task to focus, or nothing to name every task in focus
task-focus--also = another one taken in the same act as the number — every one of them, or none

task-unfocus-short = Unfocus a task in focus, or all of them
task-unfocus-does = Unfocus one task and keep the rest in focus, or every task in focus when no number is given. Unfocusing nothing is not a failure.
task-unfocus-example =
    { -bin } task unfocus 3
    { -bin } task unfocus
task-unfocus--number = the task to unfocus, or nothing to unfocus them all
task-unfocus--also = another one taken in the same act as the number — every one of them, or none

task-export-short = Write every task to a file, with every objective
task-export-does = Write every task, archived ones included, to a JSON file of your choosing, with every objective, served by a task or not, and the views, for task import to read into another store. A file already there is never written over.
task-export-example = { -bin } task export ~/Desktop/tasks.json
task-export--to = the file to write the tasks to

task-import-short = Add the tasks of a file written by task export
task-import-does = Add the tasks of a file written by task export, as new tasks numbered after the ones already here, with the objectives they serve as new objectives and the views after the ones here. Nothing already here is replaced or merged, so a file read twice is added twice, and a view whose name one here has is left out. A file that is not one, that holds nothing to add, or whose tasks point outside it, is refused before anything is added.
task-import-example = { -bin } task import ~/Downloads/tasks.json
task-import--from = the file holding the tasks to add

task-drop-short = Give a task up, finished without being delivered
task-drop-does = Give a task up: it goes to done, marked dropped, its steps as they are. It leaves the progress of every objective it counts in, blocks nothing, and leaves an unblocked listing. A dropped occurrence of a series counts as skipped.
task-drop-example =
    { -bin } task drop 12
    { -bin } task drop 12 --reason "the client changed their mind"
task-drop--number = the number of the task
task-drop--reason = why it is given up; kept when it comes back

task-undrop-short = Bring a dropped task back
task-undrop-does = Bring a dropped task back to the column it left; why it was dropped is kept.
task-undrop-example = { -bin } task undrop 12
task-undrop--number = the number of the task

task-skip-short = Skip an occurrence of a series
task-skip-does = Skip an occurrence of a series: it is archived as it stands, written down as skipped by its series, and the series makes the next.
task-skip-example = { -bin } task skip 12
task-skip--number = the number of the occurrence

step-new-short = Add a step to a task
step-new-does = Add a step to a task, behind the steps it already has: a smaller piece of it, done or not. A step is not a task — it has no number, column, focus or time of its own. Answers the task's steps.
step-new-example =
    { -bin } step new 3 "Write the spec"
    { -bin } step new 3 "Plan it" --done
step-new--number = the number of the task
step-new--title = what the step is called
step-new--done = add it already done

step-list-short = Name the steps of a task
step-list-does = Name the steps of a task, in their order, each with its place and whether it is done.
step-list-example = { -bin } step list 3
step-list--number = the number of the task

step-edit-short = Tick, untick, rename or move a step
step-edit-does = Tick a step of a task, untick it, rename it, or move it to another place, the step named by its place in the task. Answers the task's steps.
step-edit-example =
    { -bin } step edit 3 1 --done
    { -bin } step edit 3 2 --title "Write the tests first"
    { -bin } step edit 3 4 --to 1
step-edit--number = the number of the task
step-edit--step = the place of the step in its task, the first being 1
step-edit--title = what the step is called now
step-edit--done = tick it
step-edit--not-done = untick it
step-edit--to = the place it moves to, the first being 1

step-delete-short = Take a step away from a task
step-delete-does = Take a step away from a task, the step named by its place in the task; the ones behind it move up a place. Answers the task's steps.
step-delete-example = { -bin } step delete 3 2
step-delete--number = the number of the task
step-delete--step = the place of the step in its task, the first being 1

objective-new-short = Make a new objective
objective-new-does = Make a new objective, carrying whatever of its attributes were given.
objective-new-example = { -bin } objective new "Ship cairn 1.0" --deadline 2026-12-01
objective-new--title = what the objective is called
objective-new--desc = what the objective is about
objective-new--state = where the objective stands
objective-new--priority = the priority it carries
objective-new--label = a label it carries; when changing, x or +x adds one, -x takes one off, =x replaces them all
objective-new--deadline = the day it is wanted by
objective-new--estimate = how long it should take
objective-new--parent = the number of the objective it sits under, at any depth; none to stand on its own
objective-new--waits-on = the number of an objective it waits on, which warns when work starts on it and never blocks; when changing, 6 or +6 adds one, -6 takes one away, =6 replaces them all

objective-list-short = List objectives, all of them or only some
objective-list-does = List every objective, or only the ones carrying everything named. An objective has to carry all of it, not one of it.
objective-list-example =
    { -bin } objective list
    { -bin } objective list --filter "state:reached"
objective-list--state = keep only the objectives standing here
objective-list--priority = keep only the objectives carrying this priority
objective-list--label = keep only the objectives carrying this label; named twice, only those carrying both
objective-list--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

objective-show-short = Show what an objective carries, and how far along it is
objective-show-does = Show what an objective carries, what tasks serve it and how far along it is.
objective-show-example = { -bin } objective show 1
objective-show--number = the number of the objective

objective-report-short = Report on an objective over a period
objective-report-does = Write an objective's report over a period: how far along it is, the time spent on its tasks in the period month by month and in all, the tasks put in done in the period, and what is left.
objective-report-example =
    { -bin } objective report 6 --since 2026-07-01
    { -bin } objective report 6 --since 2026-07-01 --until 2026-09-30
objective-report--number = the number of the objective
objective-report--since = the first day of the period
objective-report--until = the last day of the period; today when left out

objective-edit-short = Change what an objective carries
objective-edit-does = Change what an objective carries.
objective-edit-example = { -bin } objective edit 1 --state reached
objective-edit--number = the number of the objective
objective-edit--title = what the objective is called
objective-edit--desc = what the objective is about
objective-edit--state = where the objective stands
objective-edit--priority = the priority it carries
objective-edit--label = a label it carries; when changing, x or +x adds one, -x takes one off, =x replaces them all
objective-edit--deadline = the day it is wanted by
objective-edit--estimate = how long it should take
objective-edit--parent = the number of the objective it sits under, at any depth; none to stand on its own
objective-edit--waits-on = the number of an objective it waits on, which warns when work starts on it and never blocks; when changing, 6 or +6 adds one, -6 takes one away, =6 replaces them all
objective-edit--replace = a piece of the description to change, there exactly once; --by says what goes in its place
objective-edit--by = what goes in place of the piece --replace names; empty takes it out

objective-move-short = Move an objective in the order, or under another parent
objective-move-does = Move an objective to another place among the ones it sits with, or under another parent and a place there, in one act; a parent moves with its sub-objectives. Behind another objective, it goes under that one's parent. Under a parent it would sit three levels deep, or with a task counted twice there, it is refused and nothing moves.
objective-move-example =
    { -bin } objective move 3 --first
    { -bin } objective move 3 --after 1
    { -bin } objective move 10 --parent 1 --last
    { -bin } objective move 13 --parent none
objective-move--number = the number of the objective
objective-move--first = put it at the head of the ones it sits with
objective-move--after = put it directly behind this objective, under this objective's parent
objective-move--last = put it behind all the ones it sits with
objective-move--parent = the objective to sit under, none to stand on its own; last there unless a place is named

objective-delete-short = Delete an objective
objective-delete-does = Delete an objective. One holding sub-objectives or carrying tasks is refused, the refusal listing them, until it is said what becomes of each: a sub-objective is kept, standing on its own, or deleted; a task is detached or deleted. Nothing is decided for the person.
objective-delete-example =
    { -bin } objective delete 1 --yes
    { -bin } objective delete 4 --sub-objectives keep --tasks detach --yes
    { -bin } objective delete 4 --keep 5,7 --delete 6 --tasks delete --yes
objective-delete--number = the number of the objective
objective-delete--also = another one taken in the same act as the number — every one of them, or none
objective-delete--views = what becomes of the views naming what is deleted: the objective taken off them, a view holding nothing else keeping it gone, or the views deleted
objective-delete--sub-objectives = what becomes of its sub-objectives: kept, each standing on its own, or deleted
objective-delete--keep = a sub-objective kept, standing on its own, whatever sub-objectives says
objective-delete--delete = a sub-objective deleted, whatever sub-objectives says
objective-delete--tasks = what becomes of the tasks attached to what is deleted: detached from it, or deleted

objective-search-short = Look for an objective by anything it carries
objective-search-does = List every objective carrying everything named, wherever among its facts each one sits.
objective-search-example = { -bin } objective search ship
objective-search--named = what to look for, read the way it is shown

backup-new-short = Make a new backup of the store as it stands
backup-new-does = Make a new backup of the store as it stands.
backup-new-example = { -bin } backup new

backup-list-short = List every backup
backup-list-does = List every backup.
backup-list-example = { -bin } backup list
backup-place-short = Choose where backups go, after trying the place
backup-place-does = Choose where backups go: nothing for this computer, a folder, s3://host/bucket/path, sftp://user@host/path or https:// for WebDAV. The place is tried first: a file is written, read back and removed. The key and the secret go to the keychain, never to the configuration. With --move, the backups made so far go there too.
backup-place-example = { -bin } backup place s3://s3.eu-central-003.backblazeb2.com/backups/cairn --key 0035e1 --move
backup-place--to = the place: a folder, s3://, sftp:// or https://; nothing for this computer
backup-place--key = the key id of S3, or the user of WebDAV
backup-place--secret = the secret of S3, or the password of WebDAV; kept in the keychain
backup-place--move = send the backups made so far there too
backup-place--try = only try the place, and change nothing
workspace-check-short = Say whether the board, its trace and each backup read, and the ways back
workspace-check-does = Say whether the board, its trace and each backup of the workspace read. A damaged file is put aside, untouched; the answer names the last backup that reads and how many other devices hold the board, which give it back at the next sync. It also names the notes put aside, in notes.orphan-<time>, when the workspace came from another device.
workspace-check-example = { -bin } workspace check

backup-show-short = Say when a backup was made and what it holds
backup-show-does = Say when a backup was made and what it holds.
backup-show-example = { -bin } backup show 3
backup-show--number = the number of the backup

backup-delete-short = Delete a backup
backup-delete-does = Delete a backup.
backup-delete-example = { -bin } backup delete 3 --yes
backup-delete--number = the number of the backup

backup-restore-short = Restore a backup, the most recent one unless told otherwise
backup-restore-does = Restore a backup, the most recent one unless told otherwise.
backup-restore-example =
    { -bin } backup restore --yes
    { -bin } backup restore 3 --yes
backup-restore--number = the number of the backup

migration-list-short = Name every change to the store, applied or waiting
migration-list-does = Name every change to the store, applied or waiting.
migration-list-example = { -bin } migration list

migration-show-short = Say what a change does, and what undoing it does
migration-show-does = Say what a change does, and what undoing it does.
migration-show-example = { -bin } migration show 4
migration-show--number = the number of the change
migration-show--from = a v1 store to read: v1 (this workspace's, main for the default), v1:main, v1:<workspace> or v1:<path>; nothing is changed

migration-apply-short = Make the changes the store is missing, or one of them
migration-apply-does = Make the changes the store is missing, or one of them. With --from v1:<name>, make a v1 store into this empty board, after a copy of the v1 store is kept in its folder; --yes says you agree.
migration-apply-example =
    { -bin } migration apply
    { -bin } migration apply 4
migration-apply--number = the number of the change
migration-apply--from = a v1 store to make into this board, which must hold no task: v1 (this workspace's, main for the default), v1:main, v1:<workspace> or v1:<path>; the v1 store is only read

migration-rollback-short = Unmake the last change applied to the store
migration-rollback-does = Unmake the last change applied to the store. On a board made by migration apply --from v1, put the board aside in its folder, so the v1 store, never written, is the one to use again.
migration-rollback-example = { -bin } migration rollback --yes

label-list-short = List every label, with what carries it
label-list-does = List every label some task or objective carries, and every one made on its own, in alphabetical order, with how many tasks and how many objectives carry it, archived tasks included, and what it may be put on. Given what the labels are for, only those that may be put on it.
label-list-example =
    { -bin } label list
    { -bin } label list --filter "for:objectives"
label-list--for = keep only the labels that may be put on tasks, or on objectives
label-list--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

label-new-short = Make a label nothing carries yet
label-new-does = Make a label before any task or objective carries it, written the one way a label is, for tasks, objectives or both; it is listed and offered until it is deleted, carried or not. Answers the labels there are.
label-new-example =
    { -bin } label new release-train
    { -bin } label new area --scope objectives
label-new--label = the label to make
label-new--scope = what it may be put on: tasks, objectives, or both, which a label nobody scoped is for

label-colour-short = Choose the colour a label wears
label-colour-does = Choose the colour a label wears wherever it is drawn, one of rosewater, flamingo, pink, mauve, red, maroon, peach, yellow, green, teal, sky, sapphire, blue and lavender; a label nobody chose one for wears one read off its name. Answers the labels there are.
label-colour-example = { -bin } label colour sp26-20 peach
label-colour--label = the label to colour
label-colour--colour = the colour it wears

label-scope-short = Say what a label may be put on
label-scope-does = Say what a label may be put on: tasks, objectives, or both, which a label nobody scoped is for. Narrowed to one, it is refused while the other carries it, and putting it on the other is refused after. Answers the labels there are.
label-scope-example = { -bin } label scope area objectives
label-scope--label = the label to scope
label-scope--scope = what it may be put on: tasks, objectives, or both, which a label nobody scoped is for

label-delete-short = Take a label off everything carrying it
label-delete-does = Take a label off every task and every objective carrying it, each change written in its task's trace. Answers the labels left.
label-delete-example = { -bin } label delete sp26-20 --yes
label-delete--label = the label to take off everything

label-rename-short = Rename a label on everything carrying it
label-rename-does = Rename a label on every task and every objective carrying it, the new name written the one way a label is; renamed to one already there, the two become one. Answers the labels there are.
label-rename-example = { -bin } label rename sp26-20 sprint-20
label-rename--label = the label to rename
label-rename--to = the name it takes

view-list-short = List the views
view-list-does = List every view in its place, with what it holds, what of it is gone, and how many tasks it keeps today.
view-list-example = { -bin } view list

series-list-short = List the series
series-list-does = List every series, active and stopped, with its rule, its next day and what it did so far, or only those in one state, or carrying every word of a search in their title or their rule.
series-list-example =
    { -bin } series list
    { -bin } series list --filter "state:stopped expense"
series-list--state = keep only the series in this state
series-list--search = keep only the series carrying every word of it in their title or their rule
series-list--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

series-show-short = Show a series, its occurrences and what happened to it
series-show-does = Show a series: its rule in words and its next days, what its next occurrence is made from, what it did so far, every day it made a task for or missed, archived tasks included, and everything that happened to it, its trace.
series-show-example = { -bin } series show 3
series-show--number = the number of the series, as 3 or ↻3, to show

series-edit-short = Change a series, for the ones to come
series-edit-does = Change what the next occurrence of a series is made from — its title, priority, labels, steps, estimate, the objectives it serves — its rule, or the day it counts from. The occurrences already made never change; each change is written down in its trace.
series-edit-example =
    { -bin } series edit 3 --title "Stand-up" --estimate 15m
    { -bin } series edit 3 --every "every tuesday 10:00"
series-edit--number = the number of the series, as 3 or ↻3, to change
series-edit--title = what its occurrences are called
series-edit--priority = the priority its occurrences carry
series-edit--label = a label its occurrences carry; x or +x adds one, -x takes one off, =x replaces them all
series-edit--estimate = how long each occurrence should take
series-edit--objective = the number of an objective its occurrences serve; 4 or +4 adds one, -1 takes one away, =4 replaces them all
series-edit--column = the column its occurrences arrive in: backlog, todo or current
series-edit--steps = its steps, one a line: "[x] its title" for one done, "[ ] its title" for one not; they replace the steps it had
series-edit--every = a rule it comes back by, in plain words: every weekday 10:30, every other thursday 14:00, every 3 days after done, every monday 10 times, every day until 2026-12-31; the task is its first occurrence
series-edit--after-done = count the rule from the day the last one is done, rather than on the calendar
series-edit--from = the day the rule counts from; today when it is not said

series-stop-short = Stop a series
series-stop-does = Stop a series: nothing more is made until it is resumed. Its open occurrence stays an ordinary open task, and every task it made stays where it is.
series-stop-example = { -bin } series stop 3
series-stop--number = the number of the series, as 3 or ↻3, to stop

series-resume-short = Resume a stopped series
series-resume-does = Resume a stopped series from today: with no occurrence open, the next is made at once, on the first day of its rule from today. Nothing missed while it was stopped is made or written as missed.
series-resume-example = { -bin } series resume 3
series-resume--number = the number of the series, as 3 or ↻3, to resume

series-delete-short = Delete a series, saying what becomes of its tasks
series-delete-does = Delete a series: its rule and what its next occurrence is made from; its trace stays. Refused until what becomes of the tasks it made is said: keep-tasks keeps every one as an ordinary task, delete-open deletes the one open and keeps the rest, delete-tasks deletes them all.
series-delete-example = { -bin } series delete 3 --keep-tasks --yes
series-delete--number = the number of the series, as 3 or ↻3, to delete
series-delete--keep-tasks = keep every task it made, as an ordinary task
series-delete--delete-open = delete the occurrence open, and keep the others
series-delete--delete-tasks = delete every task it made as well

trace-show-short = Show what has been done to a task
trace-show-does = Show everything done to a task, oldest first, with what each change went from and to.
trace-show-example = { -bin } trace show 1
trace-show--number = the number of the task

trace-undo-short = Undo the last act you did through this surface
trace-undo-does = Undo the last act you did on this device through this surface, while the node runs, the acts before it in turn. It is refused when what it changed was changed again since, here or on another device.
trace-undo-example =
    { -bin } trace undo
trace-undo--since = only an act done at or after this time, in milliseconds since 1970; the window gives the time it opened

trace-redo-short = Redo the last act you undid
trace-redo-does = Redo the last act you undid through this surface, while you did nothing else after it. It is refused when what it changed was changed again since.
trace-redo-example =
    { -bin } trace redo
trace-redo--since = only an act undone at or after this time, in milliseconds since 1970

trace-list-short = List what was done over a period
trace-list-does = List what was done from a day onward, today when none is given, up to a last day when one is, across every task, each act saying who did it and through what — or only what one author did.
trace-list-example =
    { -bin } trace list
    { -bin } trace list --filter "since:2026-09-01"
    { -bin } trace list --filter "since:2026-09-29 until:2026-09-29"
    { -bin } trace list --filter "by:sam"
trace-list--since = the first day to look at; today when left out
trace-list--until = the last day to look at, the whole of it; no end when left out
trace-list--by = keep only what this author did: a name, a login, an agent, a Claude session
trace-list--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

timesheet-show-short = Say how long the work took, day by day
timesheet-show-does = Say how long the work took, day by day and task by task: the time each task was in focus, the minutes several shared split between them, and what was added by hand — each to the minute begun, the day the sum of those, with no ceiling. A span that reaches past today also says, for each day to come, the deadlines of the open tasks and the occurrences of a series still to make.
timesheet-show-example =
    { -bin } timesheet show
    { -bin } timesheet show --filter "since:2026-09-01 until:2026-09-07"
timesheet-show--since = the first day to say; today when left out
timesheet-show--until = the last day to say; today when left out; a day to come adds what falls on it
timesheet-show--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

timesheet-add-short = Add time spent on a task without it being in focus
timesheet-add-does = Add time spent on a task without it being in focus — a meeting, an afternoon nobody focused — to the day it was spent. Less than nothing takes some back. Answers that day's timesheet.
timesheet-add-example =
    { -bin } timesheet add 3 1h30m
    { -bin } timesheet add 3 --on 2026-09-01 -- -30m
timesheet-add--number = the task the time was spent on
timesheet-add--time = how long: 1h, 45m, 1h30m; a length under zero, -30m, takes some back
timesheet-add--on = the day it was spent; today when left out

config-show-short = Show each setting in force and where it comes from
config-show-does = Show each setting with the value in force and where it comes from: this device, the person, the board, or the default when no level sets it. The most precise level wins. A key that cairn does not know is shown apart and has no effect.
config-show-example = { -bin } config show

debug-report-short = Pack what debug mode wrote down into one archive to send
debug-report-does = Pack every file debug mode kept, and a header saying what this machine and this board are now, into one .tar.gz archive, written in the folder named or the current one, to send to whoever looks into a bug. Nothing a person wrote is in it: debug mode masks every text.
debug-report-example = { -bin } debug report
debug-report--to = the folder to write the archive in; the current one when not said

workspace-list-short = List the workspaces, the default marked
workspace-list-does = List every workspace this device knows, from its device file: its name and the folder holding its board and its notes, the default marked.
workspace-list-example = { -bin } workspace list

workspace-show-short = Say which workspace answers, and why
workspace-show-does = Say which workspace answers this command and why — a flag, the environment, a project, a project file, the default workspace or home — with the folder and the notes it uses.
workspace-show-example =
    { -bin } workspace show
    { -bin } workspace show --workspace home

plugin-write-short = Write the Claude Code plugin this cairn carries
plugin-write-does = Write the Claude Code plugin this cairn carries, as a marketplace Claude Code installs from, in the claude-plugin folder of cairn's data folder. Writing it again replaces what was written before, and the MCP server writes it again whenever another version of cairn wrote it. Its opencode folder is the plugin of OpenCode.
plugin-write-example = { -bin } plugin write

plugin-show-short = Say how to install the Claude Code plugin of this cairn's version
plugin-show-does = Say the commands that install, in Claude Code, the plugin of this cairn's version from its tag on GitHub; the first removes a plugin of another version, and is left out the first time. A cairn that is no version released has no tag: its plugin is written with cairn plugin write.
plugin-show-example = { -bin } plugin show

workspace-add-short = Name a workspace, a folder holding a board and its notes
workspace-add-does = Name a workspace in the device file, and make its folder with an empty notes folder in it. Its board is in the folder, its notes in the notes folder unless --notes names another; cairn workspace use makes it the default.
workspace-add-example = { -bin } workspace add work ~/cairn/work
workspace-add--name = the workspace's name: lowercase letters, digits and dashes
workspace-add--folder = the folder holding its board and its notes: absolute, or under ~; without it, under cairn's data folder
workspace-add--colour = the colour it wears, one of the label colours; without it, one read off its name
workspace-add--here = keep it on this device only: it does not sync with your other devices
workspace-add--notes = the folder its notes are written in, a vault's for one: absolute, or under ~; without it, notes in its folder

workspace-use-short = Make a workspace the default
workspace-use-does = Make a workspace the default, the one used when neither a flag nor the environment names another, and say which one it was.
workspace-use-example = { -bin } workspace use home
workspace-use--name = the workspace's name

workspace-sync-short = Sync a workspace with every device, or keep it on this device only
workspace-sync-does = With --here, keep a workspace on this device only: no device syncs it any more, and each other device keeps its copy as it is. With --everywhere, sync it again with every device; each copy takes the changes of the others. cairn workspace list says here for a workspace that does not sync.
workspace-sync-example =
    { -bin } workspace sync work --here
    { -bin } workspace sync work --everywhere
workspace-sync--name = the workspace's name
workspace-sync--here = keep it on this device only
workspace-sync--everywhere = sync it with every device

workspace-leave-short = Leave a workspace out of this device, its files kept or deleted
workspace-leave-does = Take a workspace off this device for good: this device forgets it, stops syncing it, and does not take it again from your other devices, which keep it and sync it. Its folder and notes stay on the disk; with --delete, its folder and all it holds are deleted from this device. The default workspace is refused until another is the default. cairn workspace take brings it back.
workspace-leave-example =
    { -bin } workspace leave work --yes
    { -bin } workspace leave work --delete --yes
workspace-leave--name = the workspace's name
workspace-leave--delete = delete its folder and all it holds from this device
workspace-take-short = Take back a workspace this device left out
workspace-take-does = Take back a workspace that cairn workspace leave left out: this device names it again, in the folder it had, and syncs it with your other devices at the next round.
workspace-take-example = { -bin } workspace take work
workspace-take--name = the name it had

workspace-forget-short = Forget a workspace, leaving its folder as it is
workspace-forget-does = Take a workspace out of the device file, leaving its folder, its board and its notes untouched; the default is refused until another is made the default. A folder moved is named again with cairn workspace add.
workspace-forget-example = { -bin } workspace forget play
workspace-forget--name = the workspace's name
workspace-settle-short = Choose what becomes of two workspaces of one name
workspace-settle-does = Two devices that each had a workspace of the same name, joined, hold both: this device shows its own under the name and the other under the name and the end of its id, and cairn workspace list names it under clashes. both keeps the two, the other under the name given with --as, the name and -2 otherwise; merge adds the tasks of the other to this one, then forgets the other; here keeps this one; there keeps the other. Every device follows; a workspace forgotten keeps its folder on each device.
workspace-settle-example = { -bin } workspace settle home --keep merge
workspace-settle--name = the name the two workspaces have
workspace-settle--keep = both, merge, here or there
workspace-settle--as = the name the other one takes, with both
workspace-rename-short = Give a workspace another name
workspace-rename-does = Give a workspace another name, on every device of the person; its folder, its notes and its links stay. A name another workspace has is refused.
workspace-rename-example = { -bin } workspace rename home-2 office
workspace-rename--name = the workspace's name
workspace-rename--to = its new name

notes-move-short = Move a workspace's notes to the folder it now names
notes-move-does = Move the notes of the workspace in use from where they were to the folder the workspace now names, the one a vault may hold; a folder already holding something is refused, and nothing is moved.
notes-move-example = { -bin } notes move
workspace-notes-short = Name the folder a workspace keeps its notes in
workspace-notes-does = Name the folder a workspace keeps its notes in, the one a vault may hold; with no folder, the notes go back to the workspace's own folder. A folder the board file is under is refused. The notes already written stay where they were until cairn notes move moves them.
workspace-notes-example = { -bin } workspace notes work ~/vaults/work
workspace-notes--name = the name of the workspace
workspace-notes--notes = the folder of its notes
notes-move--leave = leave the notes where they are, and stop saying they are there

view-new-short = Keep filters under a name
view-new-does = Keep under a name the filters task list takes, and a search, so task list --view opens them again in one act. A name is one no view has yet, whatever its case or its accents, and a view holds at least one filter or a search. An objective is held by its number and a label by its name, kept as a label until it is deleted, so a rename follows. No task changes, and no trace is written.
view-new-example =
    { -bin } view new 'Home automation' --filter "objective:4"
    { -bin } view new Shopping --filter "label:shopping column:todo"
view-new--name = what the view is called
view-new--column = keep only the tasks sitting in this column
view-new--priority = keep only the tasks carrying this priority
view-new--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
view-new--objective = keep only the tasks serving this objective or one of its sub-objectives
view-new--deadline-before = keep only the tasks whose deadline is on or before this day
view-new--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
view-new--focus = keep only the tasks in focus
view-new--no-focus = keep only the tasks not in focus
view-new--archived = keep only the archived tasks, instead of the ones still on the board
view-new--with-archived = keep both the tasks on the board and the ones taken off it
view-new--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
view-new--search = keep only the tasks carrying every word of it, wherever among their facts, the way task search looks
view-new--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

view-show-short = Show what a view holds and keeps
view-show-does = Show what a view holds, what of it is gone, how many tasks it keeps of how many, and the tasks outside it that block, wait on or are linked to one it keeps, each once.
view-show-example = { -bin } view show "Home automation"
view-show--view = the name of the view, to show

view-edit-short = Rename a view, change its filters or move it
view-edit-does = Rename a view, change the filters it holds, or move it to another place, the others moving along. A filter named takes the place of the one the view held, and named empty takes it away; what is not named stays. No task changes, and no trace is written.
view-edit-example =
    { -bin } view edit Shopping --name Groceries --filter "label:shopping label:garden"
    { -bin } view edit Groceries --place 1
view-edit--view = the name of the view, to change
view-edit--name = the name it takes
view-edit--place = the place it moves to, from 1
view-edit--column = keep only the tasks sitting in this column
view-edit--priority = keep only the tasks carrying this priority
view-edit--label = keep only the tasks carrying this label; a|b for one or the other, -a for the ones without it; named twice, only those that meet both
view-edit--objective = keep only the tasks serving this objective or one of its sub-objectives
view-edit--deadline-before = keep only the tasks whose deadline is on or before this day
view-edit--unblocked = keep only the tasks nothing stops: no open task in their way, and no reason said
view-edit--focus = keep only the tasks in focus
view-edit--no-focus = keep only the tasks not in focus
view-edit--archived = keep only the archived tasks, instead of the ones still on the board
view-edit--with-archived = keep both the tasks on the board and the ones taken off it
view-edit--itself = keep to the tasks serving the objective named itself, leaving out those serving only its sub-objectives
view-edit--search = keep only the tasks carrying every word of it, wherever among their facts, the way task search looks
view-edit--filter = keep only what the expression names: key:value, -key:value for not, a|b for or, a key alone for a flag, a word to search; the reference lists the keys of this command

view-delete-short = Delete a view
view-delete-does = Delete a view, the views after it moving up a place. No task, objective or label changes, and no trace is written.
view-delete-example = { -bin } view delete Groceries
view-delete--view = the name of the view, to delete

config-set-short = Set a setting at one level
config-set-does = Set one setting to a value that it takes, at one level: device, person or board. When --level is not given, the widest level that the key permits is used. The change applies at once, on every surface. A value that the key does not take is refused with its name.
config-set-example = { -bin } config set pages.time hidden
config-set--key = the key, dotted under its table: pages.time, window.theme, focus.session
config-set--value = the value, as the key takes it: a word, true or false, a duration, a day, a number, a path
config-set--level = the level: device, person or board

config-unset-short = Remove a setting from one level
config-unset-does = Remove one setting from one level, so that the next level or the default applies again. When --level is not given, the widest level that the key permits is used.
config-unset-example = { -bin } config unset pages.time
config-unset--key = the key, dotted under its table: pages.time, window.theme, focus.session
config-unset--level = the level: device, person or board

upgrade-short = Put the newest release of cairn in the place of this one
upgrade-does = Take the newest release of cairn from GitHub, check its archive against the release's SHA256SUMS, and put its binary in the place of the cairn that was run. Whatever runs cairn from there runs the new one: the terminal, the Mac application, and a cairn mcp serve already running, at its next call. Its place is tried before anything is fetched, and one that cannot be written is refused. A cairn already the newest is left as it is; one built from its source, or installed by Homebrew, is left to whoever keeps it. With --json it answers from, to and binary; the newest already answers to equal to from.
upgrade-example =
    { -bin } upgrade
    { -bin } upgrade --json

device-list-short = List the devices of this board
device-list-does = List the devices that sync this board, and when each was last seen.
device-list-example = { -bin } device list

device-pair-short = Make a ticket to add a device
device-pair-does = Make a pairing ticket, shown as a QR code and as a link. It works for 10 minutes, once.
device-pair-example = { -bin } device pair

device-recover-short = Get your work back on a new device with the recovery words
device-recover-does = Get your workspaces back from your server on a new device, with your 24 recovery words, when no device of yours is left to add it. Set the server first.
device-recover-example = { -bin } device recover
device-recover--words = the 24 recovery words, in their order
device-join-short = Join a board with a ticket
device-join-does = Join the board a pairing ticket names, and sync it on this device.
device-join-example = { -bin } device join cairn:ticket...
device-join--ticket = the pairing ticket, as a link or the text of the QR code

device-remove-short = Remove a device
device-remove-does = Remove one of your devices. It stops syncing at once, and the key your devices seal with changes, so it cannot read what comes after; what it holds stays on it.
device-remove-example = { -bin } device remove "Ana's phone"
device-remove--device = the name of the device

lock-set-short = Set or change the password of a workspace
lock-set-does = Set or change the password of the workspace. It is asked when the node starts and after cairn lock close. Your recovery words open it too: make them first.
lock-set-example = { -bin } lock set
lock-set--password = the new password
lock-remove-short = Take the password off a workspace
lock-remove-does = Take the password off the workspace. Its key goes back to the keychain of this device.
lock-remove-example = { -bin } lock remove
lock-close-short = Lock a workspace now
lock-close-does = Lock the workspace now. Nothing shows it until its password or your recovery words open it.
lock-close-example = { -bin } lock close
lock-open-short = Open a locked workspace
lock-open-does = Open the locked workspace with its password, asked at the terminal.
lock-open-example = { -bin } lock open
lock-open--password = the password of the workspace
lock-recover-short = Open a locked workspace with the recovery words
lock-recover-does = Open the locked workspace with your 24 recovery words, when its password is lost. Then set a new password.
lock-recover-example = { -bin } lock recover
lock-recover--words = the 24 recovery words, in their order
recovery-new-short = Make the 24 recovery words
recovery-new-does = Make a new recovery key and show its 24 words, once. Write them down, and keep them away from your devices. The words made before stop working.
recovery-new-example = { -bin } recovery new
recovery-show-short = Say when the recovery words were made
recovery-show-does = Say when the recovery words were made, or that none were.
recovery-show-example = { -bin } recovery show
recovery-check-short = Check the recovery words
recovery-check-does = Check that the 24 words written down are the recovery words. They are asked at the terminal.
recovery-check-example = { -bin } recovery check
recovery-check--words = the 24 recovery words, in their order
sync-show-short = Say if the board is up to date
sync-show-does = Say whether this device is up to date, sending or offline, and when each other device was last met.
sync-show-example = { -bin } sync show

node-status-short = Say if the node runs
node-status-does = Say whether the node of this person runs, and since when.
node-status-example = { -bin } node status

node-stop-short = Stop the node
node-stop-does = Stop the node of this person. Any surface starts it again.
node-stop-example = { -bin } node stop
node-stop--all = close the windows and the systray too: cairn quits
workspace-link-short = Link a project folder to a workspace
workspace-link-does = Link a project folder to a workspace: a run of cairn in that folder, or under it, uses this workspace.
workspace-link-example = { -bin } workspace link work ~/code/cairn
workspace-link--name = the name of the workspace
workspace-link--folder = the project folder

# The groups of commands, and the command line itself.

cairn-about = cairn — the markers that show the path you are on
cairn--workspace = the workspace this command uses, whatever the environment says
cairn--yes = confirm, since this loses work, reaches everything a narrowing does, or ticks the steps of a task put in done
cairn--stdin = - reads it from standard input
cairn-examples = Examples:
group-task = New, list, show, edit and delete tasks
group-step = New, list, edit and delete the steps of a task
group-objective = New, list, show, edit and delete objectives
group-backup = New, list, show, restore and delete backups of the store
group-migration = Read and undo what has been done to the shape of the store
group-label = List every label, and delete or rename one on everything carrying it
group-view = Save the filters of a listing under a name, and list, show, edit and delete them
group-series = List, show, edit, stop, resume and delete the series tasks come back by
group-trace = Read what was done to a task, or over a period
group-timesheet = Say how long the work took, day by day, and add what was done without focus
group-trash = Empty the trash of deleted tasks
group-conflict = See what two devices changed against a rule
group-config = Show and change the settings, and where each comes from
group-debug = Pack what debug mode wrote down, to send with a bug
group-workspace = List, add, use, show and forget the workspaces, each a folder holding a board and its notes
group-plugin = Write the Claude Code plugin this cairn carries
group-notes = Move the notes of a workspace
group-device = List, pair, join and remove the devices of this person
group-sync = Say what this device has sent and received
group-node = Run the node, say if it runs, and stop it
group-gui = Open the window
gui--task = the task to open
group-tray = Show the task in focus in the menu bar, while the node runs
group-anchor = Run the anchor of your own server: it keeps the sealed work of two devices, and prints the link to give them
anchor-forget-short = Free the room of a device you no longer have
anchor-forget--device = the key of the device, as the anchor lists it
node--socket = The socket the node answers on; the person's when not said
fixtures-short = Fill the workspace in use with believable work
fixtures-example =
    cairn fixtures
    cairn fixtures --from board.json
fixtures--from = a file exported by cairn to fill it with, in place of the built-in one
fixtures--notify = make three sessions start to wait, to see the notifications: a permission, one question, nothing asked; those it made before go
completion-short = Write the completion script of a shell
completion-example =
    cairn completion zsh > ~/.zfunc/_cairn
completion--shell = the shell
cairn--json = answer as JSON, on standard output, refusals too
cairn--debug = write what this run asks in the debug log, for cairn debug report
mcp-instructions = A task's description says what the task is; what was done or decided on it goes in its notes, never in its description. Its notes are the directory task_show names as its context: a dated entry, YYYY-MM-DD-<subject>.md, for each piece of work, and summary.md, rewritten whole, for where the task stands.
group-mcp = Answer an agent over MCP
group-agent = List the Claude sessions running, answer them, tie them to a task and start one
group-lock = Set, open, close and remove the password of a workspace
group-recovery = Make, show and check the 24 recovery words
mcp-serve-short = Answer an agent over MCP, on standard input and output
mcp-serve-example =
    cairn mcp serve --access write
mcp-serve--access = how far the agent may reach: read, write or full

agent-list-short = List the Claude sessions running in this workspace
agent-list-does = List the agent sessions on this machine: the Claude sessions running, and the sessions agent report names. Each says whether it is tied to the workspace in use — it holds one of its tasks, or runs in a folder linked to it — and what it is doing: working, waiting for the person, idle, unknown when a working session says nothing for agents.silent, or done for 5 minutes once it ended. Each says the task it holds, its branch, model and context, and the terminal it runs in. A session run in a terminal and one run in Claude Desktop show alike.
agent-list-example = { -bin } agent list
agent-list--listening = say a window listens for the permissions sessions ask, for the next 10 seconds

agent-report-short = Say the state of an agent session
agent-report-does = Say what an agent session is doing: working, waiting, idle or done. A hook or the agent itself runs it; the Agents page and agent list show it. A report with a seq lower than or equal to the last one is not kept. A working session that says nothing for agents.silent shows unknown; a session done leaves the page 5 minutes later. The state stays on this machine: it is not synced.
agent-report-example = { -bin } agent report 7f3a2c working --agent codex --seq 12 --message "Runs the tests"
agent-report--session = the session, by the id its agent gives it; - reads the session_id of the JSON a hook gets on standard input
agent-report--state = what it is doing: working, waiting, idle or done
agent-report--agent = the agent that runs it: claude, codex…
agent-report--seq = a number that grows at each report; an older one is not kept
agent-report--message = what it does, in a few words

agent-go-short = Bring the terminal of a Claude session to the front
agent-go-does = Bring the terminal a running Claude session runs in to the front: iTerm2, Terminal and Ghostty on macOS, kitty on Linux. Any other terminal, an editor or Claude Desktop is refused with the command that resumes the session in a terminal of one's own.
agent-go-example = { -bin } agent go a3f9c1
agent-go--session = the session, by its id or its last 6 characters

agent-start-short = Start a Claude session in a terminal
agent-start-does = Start claude in a new tab or window of a terminal installed, in a folder. With a task, claude is asked to work on it, and the cairn skill ties the session to it.
agent-start-example = { -bin } agent start --folder ~/code/cairn --terminal iTerm2 --task 12
agent-start--folder = the folder the session works in
agent-start--terminal = the terminal it runs in
agent-start--task = the task it is asked to work on
agent-start--worktree = start it in a worktree of its own, on a branch named from the task's title (git.on true)

agent-terminals-short = Name the terminals a Claude session can be started in
agent-terminals-does = Name the terminals installed on this machine that agent start opens a session in: iTerm2, Terminal and Ghostty on macOS, Ghostty, kitty and gnome-terminal on Linux.
agent-terminals-example = { -bin } agent terminals

agent-tie-short = Tie a Claude session to a task
agent-tie-does = Tie a running Claude session to a task, as its hook does when it focuses one: the entry of the task it held is released, an entry saying how to resume it is written in the task's notes, and the task goes in focus. With a title, the task is made first.
agent-tie-example =
    { -bin } agent tie a3f9c1 --task 12
    { -bin } agent tie a3f9c1 --title "Look into the pod restarts"
agent-tie--session = the session, by its id or its last 6 characters
agent-tie--task = the task to tie it to
agent-tie--title = the title of a task made to tie it to

agent-ask-short = Ask the window for a permission, or the answers to questions, a session of Claude Code, Codex or OpenCode asks
agent-ask-does = Run by the PermissionRequest hook of the Claude Code plugin, and by its PreToolUse hook when Claude asks questions, with the request on standard input; also by the PermissionRequest hook of Codex, and by the OpenCode plugin. While agents.permissions is on and a window listens, the request waits there for an answer — allow, deny, or allow for good in the project's or the user's settings, or an option chosen for each question — and the answer is printed for the agent. Otherwise, or once the window stops listening, nothing is printed and the terminal asks.
agent-ask-example = { -bin } agent ask --request - < request.json
agent-ask--request = the PermissionRequest, or the PreToolUse of AskUserQuestion, Claude Code hands its hook, as JSON

agent-answer-short = Answer the permission, or the questions, a Claude session asks
agent-answer-does = Answer the permission a Claude session asks the window: allow, deny, always-project to allow it for good in the project's settings, or always-user in the user's. Answer the questions it asks with --choice, once for each question in their order: the label of the option chosen, the labels joined by commas where a question takes several.
agent-answer-example =
    { -bin } agent answer a3f9c1d2-… allow
    { -bin } agent answer a3f9c1d2-… --choice Postgres --choice "Tests, Docs"
agent-answer--session = the session asking, by its id
agent-answer--answer = allow, deny, always-project or always-user, for a permission
agent-answer--choice = for questions: the option chosen for each, in their order, its labels joined by commas where it takes several
