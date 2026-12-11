CREATE TABLE migrations (
	name       TEXT NOT NULL PRIMARY KEY,
	applied_at TEXT NOT NULL
);
CREATE TABLE tasks (
	number      INTEGER PRIMARY KEY AUTOINCREMENT,
	title       TEXT    NOT NULL,
	description TEXT    NOT NULL DEFAULT '',
	state       TEXT    NOT NULL,
	priority    TEXT    NOT NULL,
	deadline    TEXT    NOT NULL DEFAULT '',
	estimate    INTEGER NOT NULL DEFAULT 0,
	position INTEGER NOT NULL DEFAULT 0, because TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0);
CREATE TABLE labels (
	task_number INTEGER NOT NULL REFERENCES tasks(number) ON DELETE CASCADE,
	label       TEXT    NOT NULL,
	PRIMARY KEY (task_number, label)
);
CREATE TABLE objectives (
	number      INTEGER PRIMARY KEY AUTOINCREMENT,
	title       TEXT    NOT NULL,
	description TEXT    NOT NULL DEFAULT '',
	state       TEXT    NOT NULL,
	priority    TEXT    NOT NULL,
	deadline    TEXT    NOT NULL DEFAULT '',
	estimate    INTEGER NOT NULL DEFAULT 0
, parent INTEGER REFERENCES objectives(number), position INTEGER NOT NULL DEFAULT 0);
CREATE TABLE objective_labels (
	objective_number INTEGER NOT NULL REFERENCES objectives(number) ON DELETE CASCADE,
	label            TEXT    NOT NULL,
	PRIMARY KEY (objective_number, label)
);
CREATE TABLE trace (
	id          INTEGER PRIMARY KEY AUTOINCREMENT,
	task_number INTEGER NOT NULL,
	did         TEXT    NOT NULL,
	field       TEXT    NOT NULL DEFAULT '',
	was         TEXT    NOT NULL DEFAULT '',
	became      TEXT    NOT NULL DEFAULT '',
	through     TEXT    NOT NULL DEFAULT '',
	at          TEXT    NOT NULL
, author TEXT NOT NULL DEFAULT '');
CREATE TABLE blockers (
	task_number    INTEGER NOT NULL,
	blocker_number INTEGER NOT NULL,
	PRIMARY KEY (task_number, blocker_number)
);
CREATE TABLE task_objectives (
	task_number      INTEGER NOT NULL,
	objective_number INTEGER NOT NULL,
	PRIMARY KEY (task_number, objective_number)
);
CREATE TABLE focused (
	id          INTEGER PRIMARY KEY AUTOINCREMENT,
	task_number INTEGER NOT NULL UNIQUE
);
CREATE INDEX trace_by_task ON trace (task_number, id);
CREATE INDEX blockers_by_blocker ON blockers (blocker_number);
CREATE TABLE steps (
	task_number INTEGER NOT NULL REFERENCES tasks(number) ON DELETE CASCADE,
	place       INTEGER NOT NULL,
	title       TEXT    NOT NULL,
	done        INTEGER NOT NULL DEFAULT 0,
	PRIMARY KEY (task_number, place)
);
CREATE TABLE links (
	low  INTEGER NOT NULL,
	high INTEGER NOT NULL,
	PRIMARY KEY (low, high),
	CHECK (low < high)
);
CREATE INDEX links_by_high ON links (high);
CREATE TABLE labels_kept (
	label TEXT PRIMARY KEY
);
CREATE TABLE label_colours (
	label  TEXT PRIMARY KEY,
	colour TEXT NOT NULL
);
CREATE TABLE label_scopes (
	label TEXT PRIMARY KEY,
	scope TEXT NOT NULL
);
CREATE TABLE objective_waits (
	objective_number INTEGER NOT NULL,
	waits_on         INTEGER NOT NULL,
	PRIMARY KEY (objective_number, waits_on)
);
CREATE TABLE views (
	id            INTEGER PRIMARY KEY,
	name          TEXT    NOT NULL UNIQUE,
	place         INTEGER NOT NULL,
	state         TEXT    NOT NULL DEFAULT '',
	priority      TEXT    NOT NULL DEFAULT '',
	due_before    TEXT    NOT NULL DEFAULT '',
	itself        INTEGER NOT NULL DEFAULT 0,
	archived      INTEGER NOT NULL DEFAULT 0,
	with_archived INTEGER NOT NULL DEFAULT 0,
	search        TEXT    NOT NULL DEFAULT ''
, focus TEXT NOT NULL DEFAULT '', unblocked INTEGER NOT NULL DEFAULT 0);
CREATE TABLE view_objectives (
	view_id          INTEGER NOT NULL,
	objective_number INTEGER NOT NULL,
	PRIMARY KEY (view_id, objective_number)
);
CREATE TABLE view_labels (
	view_id INTEGER NOT NULL,
	label   TEXT    NOT NULL,
	PRIMARY KEY (view_id, label)
);
CREATE TABLE series (
	number   INTEGER PRIMARY KEY AUTOINCREMENT,
	rule     TEXT    NOT NULL,
	start    TEXT    NOT NULL,
	stopped  TEXT    NOT NULL DEFAULT '',
	title    TEXT    NOT NULL,
	priority TEXT    NOT NULL,
	estimate INTEGER NOT NULL DEFAULT 0,
	steps    TEXT    NOT NULL DEFAULT ''
, arrives TEXT NOT NULL DEFAULT 'todo');
CREATE TABLE series_labels (
	series_number INTEGER NOT NULL,
	label         TEXT    NOT NULL,
	PRIMARY KEY (series_number, label)
);
CREATE TABLE series_objectives (
	series_number    INTEGER NOT NULL,
	objective_number INTEGER NOT NULL,
	PRIMARY KEY (series_number, objective_number)
);
CREATE TABLE series_acts (
	id            INTEGER PRIMARY KEY AUTOINCREMENT,
	series_number INTEGER NOT NULL,
	did           TEXT    NOT NULL,
	task_number   INTEGER NOT NULL DEFAULT 0,
	day           TEXT    NOT NULL DEFAULT '',
	field         TEXT    NOT NULL DEFAULT '',
	was           TEXT    NOT NULL DEFAULT '',
	became        TEXT    NOT NULL DEFAULT '',
	through       TEXT    NOT NULL DEFAULT '',
	author        TEXT    NOT NULL DEFAULT '',
	at            TEXT    NOT NULL
);
CREATE INDEX series_acts_by_task ON series_acts (task_number);
