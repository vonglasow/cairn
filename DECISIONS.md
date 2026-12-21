# Decisions

How cairn is built, one line per decision: what was decided — why. The
decisions a person using cairn meets are in [docs/decisions.md](docs/decisions.md).
A decision added, changed or undone is a line here, in the commit that does it.

## Shape

- cairn is a Cargo workspace. It grew beside the Go cairn, on its own branch, until it replaced v1.
- The workspace moves to the root once v1's code is gone: one cairn, its paths without a prefix; v1 stays in history and at its tags.
- cairn is under the MIT license, one LICENSE at the root for v1 and the Rust cairn: the crates said MIT and the README said none. GPL-3.0 was the other choice; MIT lets anyone build on it, and Slint stays under its royalty-free license.
- The binary is `cairn`, as v1's: the Rust cairn takes v1's place, and the boards stay apart.
- A crate is created by the task that needs it — an empty crate is code nobody asked for.
- `cairn-core` does no I/O; `cairn-node` does it — the rules are tested without a disk, a socket or a clock.

## Checks

- `unsafe_code` is forbidden in every crate, and `unwrap`, `expect`, `panic!` outside tests — a refusal is an answer, never a crash.
- `cargo deny` alone checks licences, bans and advisories — `cargo-audit` reads the same advisory database.
- Coverage floors: 90 % of lines in all, 85 % per crate, read from `cargo llvm-cov` by `scripts/cover.sh` — the total alone hides a crate nobody tests.
- The toolchain is pinned in `rust-toolchain.toml` — a new compiler lint fails a commit for a reason that is not in the repository.
- The checks run on the newest runners, ubuntu-26.04 and macos-26; the Linux archives of a release are built on ubuntu-24.04: a binary needs the glibc it was built with or a newer one, and 24.04 keeps Ubuntu 24.04 and Debian 12 able to run cairn.

## Catalogue

- The v1 actions were declared from a dump of v1's own catalogue — written by hand, 72 actions drift from v1.
- Help text is Fluent in `cairn-text`, the binary a Fluent term `-bin` — the catalogue holds no word a person reads.
- The task flag `--state` is `--column`, `--because` is `--reason`; the objective keeps `--state` — an objective has states, not columns.

## Documents

- Loro holds the board — a CRDT with maps, movable lists, movable trees and text, in Rust.
- `BSL-1.0`, and `MPL-2.0` for `imbl` and `option-ext` alone, are allowed — Loro and `directories` need them; both allow use without opening cairn's code.
- `RUSTSEC-2023-0089` is ignored — `atomic-polyfill` comes with Loro, unmaintained, not unsafe, and has no upgrade.
- A container inside another is a Loro mergeable container — a plain one, made on two devices at the same time, keeps only one of them.
- The order in a column is a fractional rank, not a list — a move is one field, and moves made at once never duplicate a task.
- The hybrid clock is cairn's own (`hlc.rs`), not `uhlc` — `uhlc` reads the system clock, and `cairn-core` reads no clock it is not given.
- The trace is its own Loro document, sorted by the hybrid clock when read — the board stays small, and devices whose clocks differ agree on the order.
- The person level lives in a person document of its own, `person.loro`, kept beside `device.toml` and given to every board the node opens: in a board it went to each member, and stayed behind when the person opened another board. A board still holding `settings/people` gives it up when opened. Personal views wait for a mockup: the views menu shows shared ones only.

## Numbers

- Each device takes numbers from its own ranges, kept in `numbers/<device>` — two devices offline never give the same number, and only a device writes its own ranges.
- Without an anchor, the device that made the board gives blocks of 20 to the other at pairing and at each sync, when it has 10 or fewer left — numbers stay short; out of numbers, a task is `number pending`.
- A board says its format in `meta.format`; a newer format opens read-only and refuses changes with `read-only-format`, an older one asks for a migration (`store-behind`) — devices on two versions share a board, and none writes what it cannot read.

## Places

- A workspace named by a name is a folder under the system data folder, `cairn/workspaces/<name>`; a path is itself — v1 keeps its stores in `.cairn` folders and `~/.config/cairn`, and never writes there.
- A folder holding a v1 `cairn.db` is refused with `v1-workspace` — cairn never writes over a v1 store; the migration reads it.
- `CAIRN_STORE` is not read — the store follows from the workspace.
- The workspaces of a device are in `<data>/cairn/device.toml`, written with `toml_edit` — a person's own comments and order stay.
- The workspace is chosen by `--workspace`, `CAIRN_WORKSPACE`, the project the current folder is in, the default, then `home` — v1's order; `home` replaces v1's `main` in `~/.cairn`, which v1 keeps.
- A project folder is linked to a workspace by `workspace link` — v1 knew only a current folder under the workspace's own folder.
- A board's `local.toml` keeps where its notes were last on this device; when `device.toml` names another folder and the old one still holds notes, `workspace show` says `notes_were` and `notes move` copies them, then takes the old folder away. cairn never asks `[y/N]` itself: the command line only parses and prints.
- The node answers the `workspace.*` actions from `device.toml`, not the engine — they choose a board, they are not on one. `why` is one word, not v1's sentence and its rungs passed over.

## Engine

- A surface asks with a `Request` (an action, its arguments, confirmed or not) and gets an `Answer`: a shape name and a `serde_json::Value` — every surface prints the same answer, and the JSON a machine reads is v1's.
- The answers keep v1's JSON shapes, with the new words: `column`, `reason`, `notes` — a script written for v1 changes few names.
- The catalogue checks the arguments before an action runs: an argument the action does not take, a missing one, or a value of the wrong sort is `not-understood`; a `Full` action not confirmed is `not-confirmed` — no action repeats the check.
- A task is written field by field, only what changed — two devices changing two fields of one task at the same time keep both.
- An edit or a delete with `--also` reads and checks every task before it writes one — all or nothing, as v1.
- A deleted task is kept whole in the `before` of its trace entry — it can be read back after the delete.
- An argument a later task ports is refused as `not-understood` until then — it is never ignored without a word.

## Order and focus

- The board order is v1's: backlog, todo, current, blocked, watching, paused, done, then the rank, then the id — two ranks made at once on two devices never tie. The focus moves nothing in the list; putting a waiting task in focus puts it first in current, as v1. Parity (#339) found the focus at the head of current and done before the stopped columns.
- An objective lists its tasks in the board's order; a report lists what was done by day, then number — v1's.
- Focus is per person, `focus/<person>/<task id>` holding since when — each person of a board has their own; renewing writes the moment again.
- A task moved into done or blocked leaves the focus of every person — v1's rule, for each person now.
- The length of a focus session is the setting `focus.session`.

## Blockers, steps, links and labels

- A step moves with `step edit --to <place>`, a move in the movable list — a move and a tick made at once on two devices both hold; v1 had no way to reorder.
- `step` actions change the list in place; `--steps` on a task replaces all its steps — only the action that rewrites them all rewrites them.
- A row says `free` when its task is blocked and every blocker is done — the person sees it can go, and nothing moves it on its own.
- A label's colour, scope and whether it is kept are `labels/<name>`; a label is listed when kept or carried — v1's rule, one place for each.
- Renamed onto a label already there, the label keeps its own colour and scope — the two become one, as v1.

## Objectives

- An objective is a node of the `objectives` tree, its fields in the node's data — parent and order are one move, and a parent moves with its sub-objectives.
- `proposed_reached` is v1's: `objective show` says the objective itself when every sub-objective is reached; the act that reaches the last one says its parent; a report says neither.
- Objectives take numbers from their own ranges, `numbers/<device>/objective` — a task and an objective have numbers apart, as in v1.
- The objective report and time per person come with the trace and time (#336) — both read the time worked, which is ported there.

## Series

- The rule is v1's own words and calendar, ported — no `rrule` crate: v1's words are not RFC 5545, and a dependency would only translate them.
- Series are on with the setting `series.on`, off by default as in v1.
- An occurrence a series makes has the id `<series id>/<day>` — two devices that make the same day's occurrence make one task.
- A series is `series/<id>`: its template, rule, start and stop as fields, labels and objectives as sets, its acts in a movable list; deleting it marks it, and its acts stay.
- Series take numbers from their own ranges, `numbers/<device>/series`.
- Each ask makes the occurrences due today first, then, for a write, the next occurrence of each series it left with none open — v1's order, in the one door.

## Trace and time
- An entry keeps the whole task before and after; `trace show` and `trace list` read it back as v1's acts — a `created` act for each field a new task got, a `changed` act for each field that differs, in v1's field names (`blockers`, `links`, `because`) and v1's way of writing values (`#3, #5`, `[x] a; [ ] b`).
- A link gained or lost is also written down on the other task, as v1 does: a link is a relation of the board, and the other task's trace says it.
- v1's `created` rows of one task, migrated, make its one `task.new` entry.

- Time spent is never written: it is read from the trace, focus taken and released and time added by hand — v1's rule, and two devices never add the same minutes twice.
- An edit of the time spent writes the difference down as time added by hand today, as v1.
- Time is per person: a focus is the span of one person, minutes are shared only between the tasks one person holds at once, and a task's time is the time of all.
- A person's timesheet is their own; `objective show` says the time of each person, `time_by_person` — the team's time without a new action.
- `trace show` and `trace list` read v1's acts out of the whole shapes kept before and after — the trace keeps everything, the acts are a way to read it, and a task is read as it was at any moment from them.
- How time shows is the setting `pages.time` — `on`, `hidden` or `off`.

## Search, filters, views and archive

- One narrowing reads every filter, for a listing, a search, an archive, a label put on many and a view — a filter is read and kept the same way wherever it is named.
- A view is shared by the board, in the `views` movable list; personal views wait for members (#9), when a person is more than the one asking.
- `fields` and `count` name `column` and `reason`, the words of the row — v1's `state` and `because` are gone with the rename.
- An archived task leaves every focus — off the board, nobody works on it.
- Done tasks are archived on their own with the settings `archive.start` and `archive.days` (14 when not said); the day a task went into done is `column_since`.

## Settings

- A setting has three levels, device, person and board; the most precise that says it answers, then the default — no `figment`: the levels are a table of keys in `model/settings.rs`, and a dependency would only read it.
- Each key names the levels it permits: a theme is not the board's, series are not a device's.
- The board and person levels live in the board, `settings` and `settings/people/<person>`, so they follow the person on every device; the device level comes in through `Context`, and the engine never writes it — the node keeps it.
- A value no key takes stops every action but `config`, naming the key — v1's refusal; a key no one knows is said by `config show` and changes nothing.
- `config init` and `config fill` are gone: there is no file to write, the board holds the settings.
- Pages turned off are a setting the surfaces read from `config show`; the engine still answers every action.

## Export

- The engine makes the whole file and answers it in `file`; the node writes it with `create_new`, so a file already there is refused (`file-there`) — the engine does no I/O.
- Version 8: v7 in the new words, `column` and `reason`, and each series with its `state`; assignees join it with members (#9).
- `spent` is everyone's time day by day, `focused` the focus of the person who exports — v7's shape, read by v1's import.
- Import plays the file through the engine's own actions — `label.new`, `objective.new`, `task.new`, `timesheet.add`, `task.edit` — so a file is refused for exactly what a person would be; only series and their acts are written straight, as no action makes an act.
- An import runs first on a fork of the board and of the trace, then on the board: a file refused anywhere adds nothing, and no check is written twice.
- The node reads the file and gives its text in `Context.given`; the engine reads no file.

## Node

- One node per person: a lock file in the temporary folder, held while it runs; a second node finds it held and stops at once.
- The node owns the socket name once it holds the lock, so a name left by a node gone is taken over.
- A surface that starts a node waits for its `ready` line, or for it to end when another holds the lock; an older node is waited for until it closes the line. No wait is counted in time: under load, 5 s ran out.
- `cairn-ipc` is one JSON line each way over `interprocess` local sockets — Unix sockets and Windows named pipes with one API; threads, no tokio, as one line in and one out needs no runtime.
- A surface that finds no node starts `cairn-node` beside its own binary (`CAIRN_NODE_BIN` names another) and connects again; `node stop` starts nothing.
- A board is kept in its folder as `board.loro` and `trace.loro`, Loro snapshots written whole after each change; `local.toml` keeps this device's peer and its settings.
- Ids are ULIDs made by the node.
- Days, the midnight cut and "today" are counted in the time zone of the node, summer time included, as v1 counts them in local time: `Context` carries a `jiff` time zone, a value with its rules, so the core reads no file. A fixed offset was not enough: a real board crossed summer time and lost 2 226 minutes.
- A watcher sends `{"watch": true}` and gets `{"changed": <folder>}` after each change of a board, and `{"changed": "agents"}` after an agent write or a change of the Claude sessions folder, which the node looks at every 2 s by size and time.
- `serde_json` in `cairn-node`: the lines it reads and writes are JSON.
- `upgrade` is the node's: it fetches over HTTPS with `ureq` (blocking, rustls, no runtime), checks `SHA256SUMS` with `sha2`, unpacks `cairn-<os>-<arch>.tar.gz` with `flate2` and `tar`, and puts `cairn` and `cairn-node` beside the running node, the old one renamed aside first so Windows lets a running binary go. The node stops after a replacement; the next command starts the new one.
- The newest release is the first one GitHub lists that holds this system's cairn archive and `SHA256SUMS` — v1's releases sit in the same list and are passed over. The release pipeline (#413) publishes those names.
- `webpki-roots` is under CDLA-Permissive-2.0, Mozilla's list of roots; it is allowed for that crate alone.
- An action with no group, as `upgrade`, is a command at the root of `cairn`.
- Backups are the node's: `backups/<n>/` in the board's folder holds `board.loro`, `trace.loro`, the notes and `made`, copied from disk, since the node writes the board after each change. Not encrypted yet: that comes with `cairn-crypto`. A shared board's restore waits for sync and roles.
- A backup is read before a restore replaces anything; a newer format is read, an older one refused as `store-behind` would be, both said as `damaged-backup`.
- A record shows a flat object on one line, `key value, key value`, as `holds` of a backup.
- Debug mode is the node's, asked per command: `CAIRN_DEBUG` crosses the socket with the request, so a node started under it does not log every later command. A line holds the action, each argument a text only by its length unless it is digits or one of its words, and the shape or the refusal's reason — never its detail, which may quote a title.
- The debug report is a `.tar.gz`, not v1's zip: the node already carries `tar` and `flate2` for the upgrade.
- Pairing is device to device first, over iroh: the ticket is a link `cairn://join/<key>?c=<code>&r=<relay>&a=<address>`, read without a crate more. The code is used once and works 10 minutes; the dialer says code, name and where it listens, the other answers its own or nothing. A server for devices not on together comes later.
- iroh 1.6 has no discovery on the local network: the ticket carries the local addresses, and each device keeps the others' last link in the person document.
- The node starts its endpoint on the first `device pair` or `device join`, and at start when the person has another device. It runs its own tokio runtime beside the threads of the socket: iroh needs one.
- The device key is in the keychain of the system; `CAIRN_KEYCHAIN` names a folder that keeps it in a file, for tests, so no test touches the person's keychain. `CAIRN_RELAYS=off` keeps tests off the public relays.
- A device is named by `HOSTNAME`, else the host name the system gives, cut at its first dot.
- A meeting of two devices is one connection: hello, then the board ids the dialer has, answered with those both have, then one sync of the person document and those boards with their traces. Boards and traces are shared with the stores that hold them: a Loro document cloned is the same document, so a sync shows in the store at once.
- The node syncs at start, after each change it writes, and every 60 s; each device has 10 s to answer, then waits for the next round. No sync waits on another device.
- A workspace kept here is `here = true` in `device.toml`: it is in neither the person document nor a sync.
- The person document lists each workspace by board id, with its name and colour; a device makes the ones it lacks in its data folder and forgets the ones taken out. An unnamed board joins the list only once it holds a task, so an empty home board stays local.
- The side that accepts a sync closes the connection after it keeps what it got and follows the person document: a dialer that returns sees the other device settled. A node that opens a board the network holds takes its documents, never a second copy from disk. `device.toml` is written whole, by rename.
- Notes sync as files: the board holds each note by its path and its SHA-256, so a deletion syncs like an edit; the engine decides what to keep, take out, get or delete from the disk, what the device saw last and the board. The dialer asks the other device for the files it lacks by hash, on the same connection, after the documents; a device that accepts and lacks files dials back at once. No iroh-blobs: one request by hash on the connection already open does it, with sha2 already in the node. A file is written only over the version the device saw, so an edit made meanwhile is never lost. The files are encrypted with the updates, later.
- The recovery words are BIP39 (the crate bip39): 24 words for 32 random bytes, a list known and checked by its last word. The person document keeps only the public key of the words, so the words check but no device holds them. A secret is an argument of its own kind, asked at the terminal and never a flag: a password or the words stay out of the shell history.
- A workspace is sealed on the disk with a key of its own (XChaCha20-Poly1305): the keychain keeps the key; with a password, the key leaves the keychain, sealed under the password (Argon2id) and under the recovery words (X25519 with a key derived from the words, not the signing key). Files written before stay readable and are sealed at the next write. Notes stay clear: other tools read them. The key opened is kept in the node's memory only, so the lock closes when the node stops. A locked workspace does not sync on this device; the others keep their copy.
- One round of sync at a time on a device: a background round and one asked for ran at once, and the late one wrote back a note edited meanwhile.
- Each update sent goes signed by the device key (ed25519, the key of its iroh endpoint), and is checked against the key the person document lists for that device: a relay or a server that keeps updates can change none. The signature covers what one meeting sends, not each Loro change: the trace already says which device made each change.
- What leaves a device is sealed with the group key, one symmetric key the devices of the person share (XChaCha20-Poly1305), over the signature: the server to come keeps only sealed bytes. The device that accepts gives its key to the one that dials, so a new device takes the person's key and two keys made apart become one. Backups stay on the device, sealed with the workspace; exports stay clear: they are made for another tool.
- The server is an anchor, `cairn anchor`, beside an iroh relay: a store of sealed snapshots, one per name and device, over the ALPN `cairn/anchor/1`. It merges nothing and holds no key; each device takes the others' snapshots and Loro merges them. It keeps two devices (the free limit), a room in bytes and requests per minute; `cairn anchor forget` frees a device's room, since the anchor cannot tell a device lost from one off.
- A device with `sync.server` uses the server's relay in place of n0's. The server keeps the group key sealed to the recovery words' sealing key, so the words and the link alone get the work back on a new device (`device.recover`).
- The patience of a meeting comes from `CAIRN_PATIENCE_MS`, so a test with a device off does not wait ten seconds.
- A board made before devices were named by their host keeps its numbers under `device`: a device with no numbers of its own takes them when the board opens, and numbers then what waited for one.
- The sync state is the engine's, from three facts of the network: the other devices of the person, whether one answered the last round, and the changes written here since a device last took them. Any device met takes them all: it passes them on. There is no conflict state: Loro merges every change. A device with no other device reads no key, so `sync.show` never makes one.
- The window opens on a welcome when the board is home, the person holds no workspace and has one device; the node answers it as `fresh`. The joined toast comes from the window that shows the ticket, which asks the device list each second while it is open: no event from the node.
- The QR code is drawn by the window from `qrcode`, with no image crate: one pixel a module, scaled without smoothing.

## Demo board

- `cairn fixtures` fills the workspace in use with v1's `fixtures.json` through `task.import`: one door, and the demo is the import's first test.
- The file is built into `cairn` and sent as the request's `given`, so the demo needs no file beside the binary; `--from` names another file.
- A board already holding tasks is left as it is: `{"made": false}`. Series are turned on, as the fixtures hold series.
- `--open` waits for the window (#441); `team.json` waits for members (#9).

## Migration

- Only v1's last shape is mapped; v1's own `migration apply` brings an older store up first — one reader, not one per shape.
- A migrated task gets a new ULID and keeps its number, so notes folders and habits stay.
- v1's focus has no person: it goes to the person who migrates, with the time added by hand, whoever v1 names as author.
- A task v1 deleted gets an id of its own and its number in the delete entry, so its time stays apart and the timesheet says its number.
- `migration apply` is `Full`: the catalogue says it asks a yes, so every surface offers it.
- Backups and debug files stay with v1: they are v1's files, and cairn makes its own.
- `cairn-v1` reads the SQLite store read-only into one JSON document; the engine makes the board from it in `migration.apply --from v1:<name|path>`, numbers, days, ranks and trace kept — the node reads, the engine decides.
- `migration.show --from` is the dry run: the same migration on a fork, its counts answered.
- The migration writes the model straight, not through actions: actions give new numbers and today's clock, and a migration keeps both.
- A v1 trace row becomes the entry cairn writes for it: focus and time as `task.focus`, `task.unfocus`, `timesheet.add`, so time is counted the same; any other change as a `task.edit` of that one field, so `trace list` reads it back in v1's words.
- v1 settings go to the board level, else the person level; a key no level takes is answered in `left_out`.
- A board already holding a task is refused (`migration-not-empty`): a migration makes a board, it does not merge into one.
- Notes are copied into the workspace's notes folder; a note already there is kept.
- `rusqlite` 0.43: the releases before 0.41 bundle a SQLite with RUSTSEC-2026-0459.
- `migration apply --from v1` asks first: refused `not-confirmed` until `--yes`.
- The v1 store is never written; a copy of it and its settings is kept anyway in the board's folder, `v1/`, before the migration.
- `migration rollback` on a board made from v1 puts `board.loro`, `trace.loro` and `local.toml` aside in `rolled-back-<ms>/` — nothing is deleted, and the v1 store is the one to use again. Notes copied stay.
- cairn has one format yet; a format migration of a board will keep a snapshot first when there is a second.

## Text

- An answer reads by its body, not by its action: lists of known rows are tables, objectives with a parent a tree, anything else a record — one renderer for every action.
- A field's name is the Fluent id `field-<key>`; a key with no id reads as itself, so a new field shows before it is named.
- French adds only what it says differently; a missing French id falls back to English.
- Tones are on or off, never chosen by the renderer: the surface knows whether it writes to a terminal and whether `NO_COLOR` is set.
- `insta` snapshots hold what a person sees; a snapshot changes only on purpose.

## Command line

- The clap tree is built at run time from `ACTIONS` and the Fluent help: an action declared once is a command, with its help and examples, and no derive.
- A positional argument takes one value unless it repeats; `-` reads a text from standard input, once a run, as v1.
- `--yes` is on the actions that lose work, sweep, or finish a task — v1's rule.
- Answers go to standard output, refusals to standard error, as v1.
- A closed standard output, as `| head` closes it, is not an error: the command ends with its usual code and says nothing.
- `--version` says the platform too; the commit and the build day wait for the release build.
- `--json` prints the answer, or the refusal as `{error, kind, reason}`, on standard output — v1's shape, so a script reads one stream; a clap usage error takes the same shape when `--json` is among the words.

## Parity

- `parity` fills a v1 board and a cairn board from the same `fixtures.json`, asks both the reads of `commands.txt` in JSON, and lists each field that differs — v1 is the reference, its answers the expected ones.
- It runs on demand (`cargo test -p parity -- --ignored`): it needs v1's `cairn`, which the Rust checks do not build.
- `renames.toml` holds the renames, each for the commands it applies to (`state` is a column for a task, not for an objective); `accepted.toml` holds each difference kept on purpose, with its reason. Any other difference is a task.
- A refusal is compared by kind and reason, not by its text: the reason is the contract.
- v1's Go scenarios in `bdd/` are not run in Rust: 547 scenarios, most of them the window and the terminal, would need their steps written again; the reads are compared on data instead.

## MCP

- The server is written by hand over standard input and output, one JSON-RPC message a line: four methods (initialize, ping, tools/list, tools/call) do not need rmcp and its async runtime.
- Each action is a tool named `group_verb`, its title, description and argument help from the same Fluent ids as the command line; the hints follow the catalogue: read-only for `Read`, destructive for `Full`, idempotent when a second call changes nothing more.
- A tool above the access the server was started with, or one only a person may use, is not listed and is refused; a call is confirmed, since the access is the agent's yes — v1's rule.
- The board is the one named or found at start; the tools that change workspaces are a person's, so an agent never moves the session to another board.
- An answer is its text, as the command line prints it, and its body as `structuredContent`; a refusal is `isError`, its text, and `{reason, kind, detail}` under `_meta` `cairn/refusal`, as v1.
- The tool shape is pinned by an `insta` snapshot; the pages settings do not hide tools yet.
- The Claude Code plugin is carried by the node, `include_str!` from `cairn-node/plugin/`, and written by `plugin.write` into `<data>/cairn/claude-plugin` — the node does the I/O; one folder per device, not one per workspace as v1.
- The plugin is named `cairn`, its MCP server `cairn`, as v1's: it takes the place of v1's plugin. Its hook and skills are v1's in cairn's words — `notes` for `context`, `column` for `state`, the notes folder read from `workspace show`.
- `plugin show` gives the commands for the plugin written on this device: cairn has no release and no tag yet.

## Theme

- `cairn-view::theme` is v1's theme: a base16 palette gives 54 roles and 14 label colours, a scheme's `cairn.tokens` and `cairn.labels` set its own, and v1's contrast pairs hold every scheme.
- The nine schemes are v1's files, read in place with `include_str!` — one copy until v1 goes (#451).
- A colour role is a name, `surface.back`, and a `#rrggbbaa` value: Slint and the phones read the same map, so no struct per surface.
- YAML is read with `serde-saphyr`: `serde_yaml` is archived and pulls `unsafe-libyaml`, unmaintained (RUSTSEC-2024-0449).

## View models

- `cairn-view` reads what the node answers, JSON, as the desktop and the phones get it: a card is made from a task of a listing, a form from an action of the catalogue.
- A card says what the engine counted — `due_in`, `overdue`, `blocks` — and decides nothing; a listing has no focus, so `deal` takes the focus order and puts it first in `current`, as v1.
- A form checks nothing: the engine refuses what is missing or wrong, the same refusal on every surface.
- `catalog::offered` is in the core: which page shows an action, and that series' actions need series on — v1's `Pages.Offers`. The catalog's `repeats` says an action may run again, so the series' actions are named by group.
- The objectives tree is `cairn_text::tree`, the one the command line prints, so the order exists once.
- A refusal in text gives its reason word, then one sentence of why and what to do, the Fluent id `refusal-<reason>`; a test holds that each reason has one. The sentences are English only for now, as v1's; French falls back to them.
- The budget of QUA-01 is a test over a board of 5,000 tasks written straight into the board: open and list, then one change, each under a second. It runs in the release build only, as a step of CI; a debug build is about nine times slower and is not what ships. Release measured 173 ms to open and list, 164 ms for a change.
- cairn is released on tags `cairn-vX.Y.Z`, as GitHub pre-releases: a `v*` tag would start v1's release, and v1's `cairn upgrade` reads `/releases/latest`, which skips pre-releases. `cairn upgrade` reads every release and the version after `cairn-v`.
- The release sets the workspace version from the tag at build time; the tree keeps 0.0.0, which `cairn upgrade` refuses as built from source. The changelog is git-cliff over the commits since the last tag, after `NOTES.md`, the notes of the next release.
- The device key is an ed25519 key made from 32 random bytes and kept in the system keychain under the service `cairn`; `Keep` is the seam, and the keychain's tests use keyring-core's mock store, never the real keychain. iroh's key is the same ed25519 key, so a device is dialed by the public half of its key.
- `cairn-net` binds iroh with the ALPN `cairn/sync/1` and the `Minimal` preset (ring for TLS): relays off, or n0's public relays until cairn has its own (#373). It takes the secret as bytes, not `cairn-crypto`, so the network does not hold the keychain.
- The node reads the keychain only when a device syncs (#353): read at every `node.status`, macOS asks for access after each rebuild and Linux CI has no Secret Service.
- Adding and joining a device live in a **Devices** sheet of their own (⌘⇧D, the Options menu, the palette, the sync state), not in Settings: Settings keeps the list of devices and one row that opens the sheet.
- Two workspaces of one name, met when a device with boards joins, are both held: the one of the other device under the name and the end of its id, its name in the person document unchanged. `workspace settle` chooses (both, merge, here, there); merge goes through export and import, so the numbers are given again. A device takes the person's name for a board whenever that name is free here, so a rename or a choice made on one device reaches the others.
- The node keeps every secret in one keychain entry, `secrets`, read once a process (`Bundle`): one entry a secret, read at each ask, made macOS ask several times at each start. An old entry moves into it at its first read.
- `make build` signs the app with a local identity, `cairn dev` (`make identity` makes it once): macOS grants the keychain to the identifier and the certificate, so "Always allow" holds across builds; an ad-hoc signature changed at each build, and the keychain asked for the session password each time. The keys stay in the keychain.
- Local discovery waits: iroh 1.x has no mDNS of its own, and `iroh-mdns-sd` is a pre-release.
- cargo deny: the licenses of iroh's crates (MPL-2.0 attohttpc, BSD-2-Clause spez, CDLA webpki-root-certs, Unlicense wasm crates) are excepted by name; five unmaintained crates under iroh and keyring are ignored, none unsafe, none with an upgrade.
- Sync swaps the Loro version vectors of the board and of the trace, then the updates each side lacks, over one stream that the dialing side opens; both sides write and read at the same time, so two large boards cannot block each other. The side that accepted closes the connection once the dialer has received its stream, and the dialer waits for that close: a close from the dialer could drop what the other side had not read yet (#463).
- A sync applies what it received only at the end: a sync cut short changes nothing, and the next one starts from the versions again. Loro's import is idempotent, so there is no state of a sync to keep.
- `cairn-net` knows `Replica`, not Loro: `cairn-node` brings Board and Trace to it, and it re-exports iroh's `Endpoint` and `Connection`, so the node does not use iroh.
- `merge` of two documents in memory is the same version, missing and apply as a sync, so the two paths cannot differ.
- The node starts no sync yet: which devices sync is pairing (#355), whose mockup the person validates first.
- Slint is used under its royalty-free licence: the About box shows `AboutSlint`. cairn stays MIT; GPL-3.0 was the other choice. Slint's tray feature is off: its Linux crate is the one Unlicense crate, and cairn has no tray.
- `cairn-desktop` sets `unsafe_code` to `deny`, not `forbid`: the code Slint generates allows `unsafe` for itself, which `forbid` refuses. Our code still cannot use it. The generated module allows the doc and panic lints it does not meet.
- The window draws with v1's Figtree and symbols fonts, imported from `internal/gui/design`, so v1 and cairn read the same.
- The window reads the board when the node tells it a change, on a line of its own, and once a minute for what only time changes (a day, a silent session); its 2 s timer reads nothing from the node, it only keeps the draft of the open sheet; one picture test draws the Tasks page with the software renderer, and the same test drives `wire` over a real node, as the surface's contract test.
- The switcher, the New workspace dialog and About are drawn over the window, not as Slint `PopupWindow`s: on macOS the native window put a popup at its corner whatever its `x` and `y`. A click on the veil, or esc, closes them.
- All the windows of a workspace share one process: a second open of a workspace brings its window forward. Each window has its own line to the node, which names its workspace.
- The screen state (page, chosen, gathered, open) is `cairn_view::screen::Screen`, after v1's rules: ⌘ gathers, ⇧ stretches within a column and gathers across columns, esc lets go of the form first, and a right-click on a card taken keeps every card taken for its menu. The phones will use the same.
- A card's facts, its steps and its pills are made in `cairn-view` (`Card::facts`, `steps_done`, `pills`), with v1's words: `−2d`, `← #2`, `⊳1`, `5h/8h`, `◇ Parent › Objective +n`. The window only draws them.
- The step box is drawn, not written: Figtree and v1's symbols font have no `☐`. `⊳` is written and comes from the system's fonts; the software renderer of the tests has none and draws nothing in its place.
- The window's test pictures are drawn in Figtree, as the window is, and compared on macOS only: each system takes a sign Figtree lacks, such as `⌘`, from its own fonts.
- Who focuses a card, a conflict and a number on its way wait for teams and sync: one person's card shows v1's glowing dot.
- The window asks `Words.say(id)` for each word it shows; the words are in `cairn-text/locales/en/desktop.ftl`. A test reads the `ui/` files and refuses a word written in them.
- Cards talk to the window through the `Cards` global, not through callbacks passed up from Card to Column to Lane.
- A drag is Slint's `DragArea` and `DropArea`, carrying the card's number as plain text. A drop above a card lands before it, below it before the next; `cairn_view::screen::landing` turns that into `first`, `after` or `last`, the cards moved left out. The picture test drags with pointer events through the software window.
- A refusal `step-still-open` or `not-confirmed` opens a dialog; yes sends the same request confirmed, with what waited behind it. The engine ticks open steps when a task enters done confirmed, so the mockup's "Move, leave them open" is not offered.
- A card opened shows `task.show` as the terminal prints it until the form (#382). The source card dims while dragged; no ghost follows the pointer, since Slint's drag image is a bitmap. Gutters come with kept sizes (#386); the gathered key bar with the keys (#381).
- Acts read as v1 writes them. The answer does not say which action made it, so acts of one task read as `trace show`, with the fields of its birth under it; acts of several read as `trace list`, each naming its task. The moment is written in UTC, as the answer carries it.
- The task form is `cairn_view::form::Form` over `task.edit`, filled from `task.show`. A save sends `Form::changes` against what the node last accepted: only what differs, lists whole. ⌘Z keeps the forms saved before; undoing sends the older form and keeps nothing.
- A field changed elsewhere while a form is open is written into the form as it opened and into each form ⌘Z keeps: Cancel and ⌘Z then put back only what this form changed. Putting back the whole form as it opened undid an agent's done, its ticked steps and its time when a form left open for days was cancelled.
- A click in a list, a step or a day saves at once; typing waits for the window's two-second timer, or esc. There is no Done or put-back in the lists, as each tick is already saved and ⌘Z brings it back.
- The calendar is `cairn_view::screen::month`; a typed day goes to the engine as is, so `+3d` works and a word it refuses shows on the form. The Notes tab says the folder and opens it with `open`, `explorer` or `xdg-open`: the node has no action that lists notes.
- Waiting in the form: In focus beside the title, dragging the form, ⇥ order, weekday names over the calendar, and the series scope dialog (the engine's `series` argument).
- Keys are `cairn_view::keys::KEYS`: chords, caps, what each does, its group. The help, the palette's actions and the key bar are made from it, so a key is listed where it works. Keys of screens to come (filters, views, labels, backups, settings) join with their task.
- The palette lists the window's commands, as v1 does, not the whole catalogue. A command that needs a value (column, priority, title) keeps the palette open for it.
- ⇧ with the arrows carries the card in `Screen::carry`; the board draws it where it would land, and the release of ⇧ moves it through `Screen::dropped`. ⇧X archives the column, #384.
- The pages beside the board read the node when shown and with the board: `objective.list`, `timesheet.show`, `series.list` and `series.show`. The grid and the series rows are `cairn_view::pages`; the tree is `cairn_view::tree` with each objective's progress.
- Waiting on the pages: their keys (1 2 3, ← →, t, a), the objective form, Report and Show tasks (filters, #384), a person or the team on Time (team), Skip next (no action yet), weekends hidden. A month shows a column a week, as 31 day columns do not fit.
- The search and the filters go to the engine: `cairn_view::filter::Filters` makes the `task.list` or `task.search` request, so a word is found as the CLI finds it. The pill counts ask once per pill; the menu counts are counted in the cards shown.
- A view applied loads its filters into the pills, so each can be taken off. A view's key is its place; Save as a view with another key moves it there with `view.edit`.
- ⇧X archives the chosen card's column at once: the engine does not ask, and `task.unarchive` brings each back.
- Waiting on the filters: the series and the person filters (team), the match marked in the titles, and ⌘0.
- Settings, labels, backups, export and import are sheets over the board, made from `config.show`, `label.list`, `backup.list`/`backup.show`. The settings rows are `cairn_view::manage::settings`; each key's name and words are in `desktop.ftl`.
- A setting is typed in its field and set with ⏎; the engine refuses a value its key does not take, and the sheet says why. No chooser per kind of value: one field serves every key.
- Export and import take a typed path: a file dialog would need a dependency. The workspace's Files tab waits: cairn has no notes folder setting yet.
- Deleting a label or a backup and restoring a backup go through the same ask as deleting a task: the engine asks for all three.
- The window reads `config.show` with the board and wears `window.theme`, `window.ghost` and the kept sizes from it, so a change from any surface shows at once in every window. Its colours live in `Held`.
- A theme is a shipped scheme or a file path, `cairn_view::theme::chosen`; a file under the contrasts is refused as v1 refuses it. Follow the system and the intro animations wait.
- The sizes are a device setting, `window.sizes`: eight numbers, `cairn_view::sizes::Sizes`. No new action: the settings already keep a value per device, and Default resets them.
- The window enables jiff's `tz-system`, as the node does: cairn-core builds jiff without it, so `Zone::system()` in the window was UTC and its today the UTC day.
- The window ships in the archive `cairn upgrade` takes, so one upgrade replaces cairn, the node and the window; the menu "Update cairn…" asks the node `upgrade`. The installers (dmg, nsis, deb, AppImage) come from cargo-packager in the release job, unsigned at first.
- The window's Slint is in layers: `tokens.slint` (globals and structs), `atoms`, `molecules`, `organisms`, then `app.slint`. Each component has a picture in `cairn-desktop/pictures/`, drawn through the test-only `Gallery` window and compared within 0.5 % of its pixels; `CAIRN_PICTURES=1` draws them again. No `slint-interpreter`: one more dependency for a window the build already compiles.
- The language is the person key `language` (`system`, `en`, `fr`), read by every surface; `system` follows `LANG`, without `sys-locale`. cairn-text holds it process-wide (`speak`, `spoken`), so `message` and `Style` follow it without a parameter through every call. In the window every `Words.say` takes `Words.lang`, so Slint says the words again when it changes. A missing French id falls back to English; a test holds the French ids within the English ones. An argument that reads as an integer goes to Fluent as a number, so a count chooses its plural, French putting 0 and 1 in the singular.
- The logo: the window's `icon` for Windows and Linux, the bundle's `cairn.icns` for macOS, both from `internal/logo`. macOS gives the Dock no window's icon, and setting it at run time needs `unsafe`, so `make run` starts the window from the bundle. The icns is `internal/logo/cairn.icns`, made by `scripts/logo.sh` from the logo drawn to its corners, as v1's: macOS rounds a bundle's icon itself, and set the rounded card on a light plate. Linux and Windows keep the rounded card.
- The window is checked against `bdd/gui.feature`, v1's scenarios, by `cairn-bdd`: cucumber drives the window on Slint's testing backend, with no screen, through pointer and key events, and reads it through accessibility (role and label). A scenario still red is named in `bdd/gaps.txt`; the run fails on a red scenario not named there and on a named one gone green, so the list only shrinks. `CAIRN_GAPS=1` writes it again. cucumber brings anyhow and humantime, allowed for it alone: they never reach a binary. The window is cairn-desktop's library; a debug build carries Slint's element ids for the search.
- A behaviour v1's scenarios do not hold, such as shift and the arrows carrying a card, is a scenario in `bdd/window.feature`, run by the same runner; v1 runs only the files it names. A lane sets its scroll view's content height from its column, since Slint takes it from the column's minimum height, which filling the lane had set to the lane's height, so nothing scrolled. A panel that closes gives the keys back to the board.
- The form is as tall on every tab and scrolls, so a field never moves another. Its steps are chosen with the cards' own rule (`Screen::click`), and moved, ticked and removed together through `cairn_view::steps`. ⌘N keeps the one-line title of the Rust cairn, and a title left unsaved is offered again at the next ⌘N while the window is open: v1's draft across a restart, the full form for a new task and the caret scenarios stay in `bdd/gaps.txt`.
- A panel moves and resizes through the `Moved` global, put back to nothing when the overlay changes, so a panel opens where it always opens. Its left and top stay where they are while it resizes, so its corner follows the pointer although it opens centred. A key scope takes the click before what is under it, so the task form's mover is inside its key scope.
- The objectives page follows v1's tab. The tree rules (rows, folds, shift and the arrows, where a drop lands, what a fold hides, an objective proposed reached, work started early, counting twice) are pure functions in `cairn_view::tree`, tested in a table. A parent is folded until opened, as in v1. The tree takes the pointer on one ground under the rows, so opening a parent under a drag keeps the drag. The window takes `today` as a property, so a scenario sets the day. v1's hover light, its "filtered by" line, its multi-choice of objectives and the objective's own form with its work stay in `bdd/gaps.txt`: cairn shows the filter as a pill, and the form here holds the title, the parent, the deadline and the description.
- The intros are v1's, ported to `cairn_view::motion` as pure functions of the time since the first frame, held to v1's lengths in a table. The window draws a scene through the `Motion` global: each card, lane, the camera, the top and the bar take a pose (opacity, offset, scale and rotation as Slint transforms); the flying cards, the ripple, the sweep, the grains, the stones and the focus pulse are a layer over the board. The cards and lanes report their places at each frame, since Slint gives Rust no geometry. Slint has no blur, so a soft pose fades instead; the stones have no grain. The software renderer of the tests draws no scale or rotation; femtovg, the window's, does. The window reads the system's less-motion setting once, through `defaults` on macOS and `gsettings` on GNOME; a key ends an intro, a click does not. A replay in the chooser starts at the instant of its key, read from Slint's `animation-tick`. cairn-bdd reads cairn-text to click a control by its words; a workspace in a scenario is a folder of its name.
- The header is one line, as v1's top bar. On macOS the window draws under a transparent title bar, through Slint's `unstable-winit-030` feature, which only opens winit's window attributes and the window's drag, so no crate is added; a press where the line holds nothing drags the window, a double-click zooms it. Each tab counts its page as v1 does (`cairn_view::pages::count`); the time tab counts the tasks worked in the span shown. The bar under the board offers v1's keys when no card is chosen. "Save as a view…" stays on the line, since a scenario reaches it there; **Views** opens the filter menu, which lists the views.
- A card says what v1's card says; the rest is a tooltip after 600 ms at rest, or on <kbd>i</kbd>. Its rows are a pure function, `cairn_view::card::tip`, tested in a table; Rust fills them when the pointer rests, from `task.show`. A row of `task.list` keeps its `progress`, so a card counts its steps without a `task.show` each; `parity/accepted.toml` accepts it.
- The time page has two looks, one window setting `window.time`: `week`, v1's (the default), and `table`, the new one. Only the time page has two looks. The week look draws the board's own cards, so a card reads the same on every page; a task off the board, deleted or archived, is a card with its number and title. Its days and the cut of a month's day are pure functions in `cairn_view::pages`. v1's twelve-month and year grids and the double-click in a month's day stay in `bdd/gaps.txt`.
- The window is installed by cargo-packager's installers: the dmg puts it in Applications, the nsis installer in the Start menu, the deb in the applications menu. An AppImage or an archive has no installer, so the window run from one writes its own desktop entry and logo under `XDG_DATA_HOME`, as v1's window does, and leaves alone an entry it did not write. The node starts with the window, as it does with a command.
- A test starts its own node with a home of its own (`HOME`, `XDG_DATA_HOME`, `APPDATA`) and no `CAIRN_WORKSPACE`, so the workspaces the person named never reach it.
- A panel is held inside the window by its mover, given the room in window coordinates, since Slint gives `absolute-position` in them. The task form's Save and Cancel stand at its foot, as v1's; Cancel puts back the form as it opened. A card's tip stands above it, else under it, as v1's bubble, so the card stays free for a double-click. A card takes its focus from the board's `in_focus`, as the open form does: the cards a column draws are the board's rows, not the dealt ones. Slint scrolls a form only to the caret; the description scrolls it on to the foot of its box, when the caret stays in sight.
- Only `current` holds a focus, unlike v1, where a task focused in blocked or watching stayed there and one moved to todo or watching kept it: the focus is the work being done now. A blocked task that nothing stops may be focused, so it needs no move first; one a reason or an open task stops is refused, as `blocked-holds-no-focus`.
- <kbd>f</kbd> and the menu's Focus take the focus off when every card taken is in focus, as v1's key does; the window reads that from the board it holds, so the engine keeps two plain actions.
- A day's cards on the time page sit in a Flickable whose list keeps its own height: a Slint Flickable lays its child out in its own height, so a day of fifty tasks squeezed each card to nothing and left only the times.
- A workspace is drawn as a label, by the `Tag` atom the cards' labels use and v1's `label_pill` colours: the dot and the bar it replaces stretched with the row in Slint.
- `config.show` says each setting's kind and, for words and colours, its choices, so the window draws the control of its kind from the one declaration in `cairn-core`; each word is said by its Fluent id `desktop-setting-<key>-<word>`. The intro keeps its chooser and the theme its field, as agreed.
- A test that starts a node stops it in a `Drop`, whatever its asserts say: `node.stop` is for the person only, so the MCP test cannot stop its node through a tool. A window scenario hides its window first: Slint keeps a shown window alive, and its palette asked the node again in a later scenario, starting it anew.
- The card carried follows the pointer at `window.ghost`, over a quarter-seen copy in its place, as v1 draws it; the line still says where it lands. It is placed from its own frame, since a window's menu bar, drawn by Slint where the system has none, moves the content under it.
- The edge above the band gives the band its first height on a double-click, as a gutter evens its columns: v1 does both, and only the gutters had it.
- `window.sizes` is of the kind `kept`: the window writes it, a person never types it, so the settings screen does not list it. It stays a device key, so `config` still shows and clears it.
- `window.ghost` holds to 20–90 %, as v1 and its refusal say: under 20 the card carried is not seen, over 90 it hides the line.
- `window.keep_sizes` is off by default, as in v1: a window opens with even columns until the person asks it to keep what they drag.
- The backdrop of every panel is a `Backdrop`, a TouchArea that takes the wheel: Slint gives a scroll the panel does not take to what lies under it, so the board scrolled under the settings.
- A client says on connect when its node binary was built; a node older than that stops, and the client starts the new one. Only a newer client restarts it, so an old window left open does not bring an old node back. The check is a message of its own, as `watch` is, so `node status` says nothing new.
- A card is 88 high in a column and 56 in a lane, as v1's slot, its title cut: a card sized by its content made a column read as a ragged list. The foot of a column now says the drop lands below, which a taller card left to the last card crossed.
- A form that changes a list sends `=first` and the rest plain: the engine, as v1, refuses `=` with `+` in one change, so a second label or objective was never saved. A label made from the list is offered and ticked under the name `label::folded` gives it, the one it will have.
- The labels of a task form leave out those kept for objectives: the engine refuses them on a task, and the list offered one that no tick could save.
- The calendar's walk is `cairn_view::calendar`, v1's keys and grids in a table test. A list field takes the keyboard and opens on the key's release, so the key that opens it lands in nothing; ⌘⏎ in an open list saves, as on the form, rather than tick its first line.
- ⏎ in a list closes it on what is ticked, and with a word typed ticks the first line found first: it toggled the first line, so a tick made with space was undone by the key that should keep it. A list field opens on a release only after its own press: the ⏎ that closes a list is released on the field.
- ⌘N opens the whole form, as v1's, in place of the one-line title: the form adding a task makes it on **Save** alone, never on the window's timer, so a form left with no title makes nothing. The form is five sixths of the window high, as v1's, so it can be moved down; its heading holds the pointer, so dragging a text leaves the form where it is.
- A new task left unsaved is kept as a device setting, `window.draft`, one line of JSON, as `window.sizes` is: the node keeps it, and it outlives the window as v1's draft file did. ⌘N then asks **Pick it up** or **Start afresh**.
- A double-click between two cards opens the form of a new task placed after the upper card, unless its column is changed: the one-line adding in a column goes.
- The window's timer saves once the typing paused, and never the values refused last, as v1: a refusal is said once and not tried again until the form changes.
- The open form reads its task again at each look, and a field not changed in it takes what the node holds; the trace shows the last thing done first.
- ⇧X asks before archiving a column, as v1; the question's ⏎ answers it, and the bar says what ⏎ and esc do.
- The bdd suite reaches the node through a relay of its own, which refuses and counts what a scenario asks: v1's fake engine, without one in the window.
- A new task with a title left by a click outside asks Keep as a draft or Throw away, and Cancel drops the draft: v1 kept it on Throw away too, so v1's scenario stays in the gaps.
- A card's tooltip says only what the card does not, in short lines: no description, no steps left, no column, priority or labels, and tasks by their numbers; a long one covered the board.
- The Agents page reads `~/.claude/sessions`, where Claude Code and Claude Desktop both write each session running: one list for both, a Desktop session offering its resume command since no script brings it to the front.
- A question a session asks waits in v1's folder and format, `~/.cache/cairn/asks`: one plugin and one hook serve v1 and the Rust cairn. The node holds `agent.ask` open by asking itself again every 250 ms outside its lock, so a window answering is never held by the session waiting.
- **Start a Claude session…** is ⇧C and the palette until the board has a right-click menu of v1's; the card of a session answers by its buttons and the page's keys.
- `pages.agents` is on by default, as in v0.15.1, so ⇧⇥ from TASKS reaches AGENTS: v1 has no Agents page since, and its tab scenario stays in the gaps.
- `cairn fixtures` writes v1's six sessions and two asks beside the board, under the node's pid so they run while it does; `make fixtures` points the node's `CLAUDE_CONFIG_DIR` and `CAIRN_ASKS` there. The command line writes them, as v1's did: they are a demo's, not the board's.
- A session working inside a workspace's folder is in it, the workspace named or given by its path: a path is in no registry for the session's folder to be found by.
- The window saves a typed change to an occurrence's template fields only on Save, never on the timer, since it must first ask this one or the whole series; the question is in the form, which stays open behind it.
- The form of a series is the task form filled from its template, its column the one its tasks arrive in; saving sends `series.edit` with the fields it takes.
- ⌘⏎ saves from any field of the form: a line takes ⏎ for itself, so the form catches ⌘⏎ before it.
- The rule typed is read back by `cairn-view` from `cairn-core`'s rule, with no request: nothing is saved, and the node has no action that reads a rule alone.
- An argument given more than once comes as a list, whatever its kind: the engine reads a list where it joins the words, and its last value where it takes one.
- The Agents page counts as a page: with every page turned off but it, the window still draws it. v1's two scenarios that turn off every page stay in the gaps; window.feature turns off all four.
- With no page shown, the window says so and leads to the settings, and its menu bar holds only **Settings…**: every other line acts on a page.
- A double-click on a gutter makes its whole group even, columns or lanes; **Reset sizes** is a palette action with no key, as v1 offers it only in its menu.
- The window can be as small as one task: under its size the board keeps lanes of 160 px and scrolls, and follows the chosen card. A screen that said the size the board needs hid the board, which is still of use when small.
- On Linux, an entry somebody else wrote is replaced only once the person agrees; the window keeps what it replaced in `entry-kept`, so it never asks twice of the same entry.
- The window hands winit one icon: winit takes a single image, so v1's X11 icon at the sizes a bar asks for stays in the gaps.
- The rows of the settings stand under v1's sections, read off the key's first word in `cairn-view`; the store and the notes stand under **Files**, at the board level, outside the keys.
- The settings fill their rows in place when the keys are the same, so a slider or a field keeps the keyboard across a change; a refusal is said under its row, not at the foot.
- The theme chooser wears a scheme on the window while the keys walk it and writes only on ⏎, as the intro chooser does; esc wears again the scheme in force.
- **Set here** writes the value in force at the level shown; **Use the shared value** is `config.unset` there. v1's scenarios read its files, so they stay in the gaps; window.feature says the same of the levels.
- `workspace.notes` names a workspace's notes folder, none putting them back in its folder: cairn had no way but to forget and add the workspace again. `notes.move --leave` stops saying the notes are left behind, moving nothing, as v1's **Leave them**.
- A setting this cairn cannot read refuses every request but `config`, so the window keeps the board and the look it drew last and says why until the setting is set again: cairn has no file to read again, so v1's banner of what changed in it has no place.
- `whether a deleted task's time is still counted` stays a list of two words, `kept` and `taken`, as the key reads them: v1's switch scenario stays in the gaps.
- The filter menu is one list that opens a kind in place, not v1's Miller columns: its keys do what v1's do, and v1's scenarios that count columns read 1 for the kinds and 2 for a kind's values.
- The search stays in its box and stands as no pill: **Clear**, beside the pills, takes it away with the filters. v1's scenario of a search kept as a pill stays in the gaps.
- An objective's pill reads its number and title, and says it holds its sub-objectives when it has some, as v1's pill does.
- The filters narrow the Objectives page by label, priority and objective, read in `cairn-view`; the others are drawn faint there, as v1 draws them.
- The Time page keeps the rows of the tasks the board keeps, cut in `cairn-view` from the timesheet answer: the node's timesheet takes no filter.
- The window holds the view in force and the filters it held, so a filter on top is seen as a change; its pill stands for them, and the pills drawn are only those the view does not hold.
- `view new <name>` in the command bar keeps the filters in force: the palette reads it as a row of its own, not as a command line, as the palette runs no command.
- The bar that cuts the board to a part of an objective cuts the cards the node keeps for that objective in `cairn-view`, so choosing a part changes no filter and no view.
- The views panel deletes on ⌘⌫ with no question, as v1's does; the label manager asks first, as v1's does.
- The labels panel says its keys in its own foot, and the bar says the first of them while it is open, as v1's.
- The labels are a tab of the settings, not a panel of their own, and their rows scroll: forty labels drew a panel taller than the window. ⌘, opens the settings on the tab last open.
- A command typed whole in the command bar (`move to done`, `priority of #2 high`) is a row the palette reads, decided in `cairn-view`, not a command line: the task is the `#N` typed, else the card chosen.
- `m` and `p` open the command bar on the values, the card's own column left out; a letter that starts one value alone takes it at once. `/` typed first turns the command bar into the search, and esc there goes back to it.
- Under 800 px the bar's hints keep their key alone, so its line stays whole.
- The card's menu and the board's are lines read from `cairn-view`, each the key that does the same; the card's has no **Edit**, as **Open** opens the form that edits. v1's scenarios that read **Edit** stay in the gaps, window.feature reads the rest.
- **New linked task** in the card's menu asks the title in the command bar, as `o` does; v1's scenario that fills the form stays in the gaps.
- The file panel stays open after an import or an export and says what it did; esc closes it. The path is typed: no system dialog, which would be a dependency.
- `1`, `2` and `3` show a day, a week or a month on the Time page only, as its buttons say.
- Columns scroll with a thumb of 4 px drawn by cairn, not Slint's `ScrollView`, whose bar is too wide for a column.
- Text is edited with the keys of Slint's `TextInput`, which are the platform's: v1's scenarios that move the caret by Home and End stay in the gaps, as the testing backend moves no caret on macOS.
- A card shows two labels at most and a pill for the rest; its tip names every label. v1 counts the labels by the width left and opens a bubble on the pill: those scenarios stay in the gaps.
- The time of a deleted task reads "(deleted)" on the Time page, and a click on it says so and chooses nothing.
- The backups panel takes ⏎, ↑ and ↓ as v1's, and the bar says its keys while it is open; a restore asks first, then says which backup came back.
- A task's line in a day of the month opens it on a double-click and takes no single click, so the second click does not land on the week the first one opened.
- The Time page draws no board behind it, so v1's scenario that clicks a column there stays in the gaps: nothing can be chosen through it.
- The pointer's shape over a gutter is Slint's `col-resize`; the testing backend reads no pointer shape, so v1's scenario stays in the gaps.
- A workspace chosen or made opens in a window of its own, in the same process; the harness drives one window, so v1's scenarios that open a second one stay in the gaps and are tried by hand.
- Cards gathered and deleted are asked about once, as v1's: the question names what goes with each, read in `cairn-view`, and **Skip flagged** deletes the others. ⌫ and Delete delete the chosen card as ⌘⌫ does; with no card chosen, ⌫ still takes the last filter off.
- The Objectives page deletes the objective chosen and those gathered with ⌘-click in one `objective.delete` (`also`), and asks once what becomes of their parts; v1 left out an objective a task served, cairn asks the tasks' fate instead.
- On the Objectives page, tab walks the chosen objective's work before it turns the page; v1 reached it from the description, which the detail here does not edit in place.
- `make fixtures` empties its store first: `cairn fixtures` makes nothing on a store that holds tasks, so a store kept from another day showed its time on that day's week.
- The window's menu is named **Options**: on macOS the application's menu already reads cairn, and Slint's `MenuBar` cannot add to it.
- The month and the year at the head of the Time page and of the date picker are drawn as buttons, as ‹ and › are: text alone did not show it opens a grid.
- The command bar takes ↑, ↓ and esc before its field, which Slint's `TextInput` would keep. ↑ on the head of a lane of the band goes to the last card of the column above it.
- ↓ on the last card of todo, current or done goes to the head of the lane under it. The card chosen says where it is, and its lane scrolls to show it.
- The engine keeps the tasks and the trace entries it read, keyed by the version of their document, and reads them again only once it changed: on a 500-task board each request rebuilt them several times, 50–150 ms, and the window sends about 14 per refresh. Loro's version moves only on commit, so the key commits first. A table test counts the reads per request; a read must do none.
- The search is typed in the palette's place, not in a field of the header: ⌘F and / open it, ⌘K opens the commands, one key one act. The header field and a bar that looked like a field were two places for one act. What is typed narrows the board at once; the first line keeps the search as a pill, esc puts back the one from before. The search draws no veil and catches no click, so a card or an objective is chosen during a search, as in v1; it lists the cards seen when it opened, not the ones its own search keeps.
- A lane scrolls by the wheel and its thumb, not by a drag: Slint's Flickable took a card's drag out of a long column for its own, scrolled the lane and left the card where it was.
- A theme or an intro clicked is kept at once: it is already worn or played, and a button or a second click to keep it again was a step for nothing; the arrows only show, to walk the list freely. The row in force says so. The setting shows its value, not a field, since only the chooser writes it. A slider says the value under the pointer while it moves; it writes only where it is let go.
- The Series page lists every occurrence on one table, as v1, in place of three lists for the open one, the missed days and the past ones: the order of the days told what happened, and three lists broke it. Its actions show their keys, as v1's.
- The rule's picker opens under its field, inside the form, not over it: the keyboard stays in the field, so a rule is still typed; while the picker is open, the form takes the arrows, space, enter and esc first. Typing closes it.
- A task a series makes writes "made from series ↻n" in its trace, as v1: the first task, which begins the series, does not. A series still without its number writes nothing, not a wrong one.
- The window harness skips a v1 scenario tagged with the name of the scenario that says it in the new form, or `@v1-only`: text editing is Slint's (Home and End leave the caret on macOS, as a native field), a pointer's shape and a lit row are drawn, not read, Slint hands X11 the icon, settings have no file, and a second window is tried by hand. `gaps.txt` holds only what cairn lacks.
- The tip of a card that leaves labels out names them all: v1's bubble on the count, in the tip cairn already shows.
- A refusal of a change sent from the board stays said after the board is read again; a list of the form keeps its rows when one is ticked, so a double-click takes it.
- The node keeps the last ten folders opened by path in `recent.json` beside `device.toml`, and `workspace.list` answers them with `gone`; `workspace.show` refuses a folder by path that is not there (`not-there`). The switcher says what choosing a row does from the windows of this process. A typed folder is a whole path: `~` is not read, unlike v1.
- cairn ships one binary, `cairn`: the crate `cairn` starts the command line, `cairn node` or `cairn gui`, so the surfaces still never use the node. A surface starts the node as `<its own binary> node`. With no word and no terminal, as an application bundle or a desktop entry starts it, `cairn` opens the window.
- cairn is Rust alone from v0.16.0: the Go code, its hooks and CI, the parity tests and the v1 scenarios not run left the repository. The logo, fonts, schemes and fixtures in use moved to `assets`, the scenarios to `bdd/features`. With no v1 to match, `gaps.txt` went too: a red scenario fails the suite. v1 stays downloadable from its releases and the `cairn@X.Y` formulas; `cairn-v1` still reads a v1 store for the migration.
- `semgrep` runs `p/rust` and `p/secrets`. The node's lock is in the person's data folder, not the shared temporary one. Tests make their folders with `tempfile` (a dev-dependency): a folder of their own, made safely, removed when dropped. `// nosemgrep` marks only where cairn reads its own arguments or its own path: no privilege boundary is crossed, cairn is never setuid.
- `--from v1` alone names the v1 store of this workspace: the v1 workspace of the same name, `main` for the default or a folder by path. The window asks `migration.show --from v1` when it opens; when the board holds no task and the v1 store holds some, it offers Import or Not now. Not now asks again at the next opening. The command line adds no hint of its own: the refusal `v1-workspace` and the docs name the command.
- The tokens a task spent are read from the Claude Code transcripts of every session whose entry is in its notes, open or released, when `task.show` or `objective.show` is asked, and on the Agents page. The node keeps in memory where each transcript was last read, so a transcript is read whole once. Tokens in count the cache read and written; an answer written in several lines counts once. No other agent writes its tokens where cairn reads them.
- A new task's title is read for `#label`, `!priority` and `^deadline` by the engine, so every surface has them. A word not understood stays in the title; `#` before digits alone stays, as issue numbers are written so; `\` keeps a sign as text; a flag wins over a sign. `^` takes what `--deadline` takes, or an English weekday, today counted. An edit reads no sign.
- A label filter is a pill: a|b keeps one label or the other, -a the tasks without it, and pills are met together. Each pill stays one word, so a view stores it as before and a v1 view still reads; a query language was set aside, the pill being what the menu draws.
- Objectives nest at any depth: a plan has sub-plans, the objectives are a tree with no depth limit, and two devices could make a third level by sync that no list showed. A task counts in every objective above the one it serves, once; an objective never goes under one of its own.
- Undo plays an act backward with the board's own diff, not the trace: the trace keeps only what a person reads. An act is undone through the surface that did it, by the person who did it, on this device, while the node runs; the window gives the time it opened. What the act changed must not have changed since, anywhere, or it is refused: merging two wills is left to the person.
- A task given up is dropped, the objective's word: it goes to done, its steps untouched, and leaves each progress, unblocked listing and series count of done; delete lost it, and done said delivered. Its time still counts: it was spent. Done is kept as its column so the auto archive and the blockers need nothing new.
- Notes sit in `tasks/<n>` and `objectives/<n>`: an objective's decisions had no place, and a number alone could name either. The node moves the old `<n>` folders once when it opens the board, never one whose new place is taken; a v1 node on the same folder no longer finds them, as cairn replaces it.
- A project names its workspace in `.cairn.toml`, a name only: a link in device.toml does not reach a clone, another device or a teammate. A path would differ from one device to the next, so it is refused as an unknown name. Between a link and the file the nearer folder wins, and at the same folder the link, as the person on this device chose it.
- The recap finds a session tied in another workspace by reading the notes of every workspace, from the skill alone: one MCP server keeps one board, and no node action reads every board. A session only another trace names is still proposed.
- The objective filter lists one level at a time, as the filter kinds open their values: a tree of any depth named in one line does not fit the menu. A parent is chosen whole from the head of its level.
- A session working through a column reads it again before each task: a list read once goes stale while the person adds and moves tasks.
- The release goes on v1's line as v0.16.0, tags vX.Y.Z in place of cairn-vX.Y.Z pre-releases, the Rust cairn now replacing v1: brew upgrade and v1's cairn upgrade then reach it. The macOS and Linux archives are published twice, under the new names and under the names v1's cairn upgrade asks for; Windows gets no .zip, and v1 says it has no binary there. On macOS a cask carries the window and the binary; Homebrew does not move a formula to a cask, so the notes say the two commands.
- cairn keeps nothing of v1 but the paths of a person's data: the migration of a 0.15 board and the import of its export files. objective-too-deep, the parity tests with v1's catalogue and the words "as v1" left: cairn replaces v1, and no one reads v1's shape any more.

## Site

- The site is made by `cargo xtask site`, in Rust beside the catalog it reads, and published on GitHub Pages by the release, as v1's was: a product page first — what cairn does and how to install it — then the guides of `docs/`, the commands and the keys; how to contribute is one small band. pulldown-cmark reads the Markdown: Slint already brings it in, so no crate more. Its pictures are captures kept in the repository: the window drawn off screen in CI shows no node, so a capture of the real window is taken by hand.

## Docs

- `docs/`, the site and the help say only what this cairn does: v1's commands, files and terminal board are gone from them; the Go cairn's decisions stay at tag v0.15.1.
- `migration show` and `apply` without `--from` refuse `nothing-to-migrate`: cairn has one board format, so the only migration is from v1. `migration list` says the board's format and the one this build writes; `store-behind` names a backup, not a migration that does not exist.
- A file the node writes reaches the disk before it counts: written to a `.new` beside it, flushed, renamed, then its folder flushed. A `.new` left by a power cut is removed when the board opens, and the notes scan skips them. No test cuts the power: the sweep is tested, the flushes are not observable.
- A backup is made by itself when `backup.every` (1d) has passed since the last one, checked as a write reaches the node, and always before `migration apply` and `task import`; an automatic one goes when past the newest `backup.kept` (14) and older than `backup.age` (30d). The rule is in `cairn-core` (`model::backup`); the node only copies and removes. A periodic backup that fails does not stop the write; one before an import or a migration does. Periods read `d` and `w` here only: elsewhere a day of work is not 24 hours.
- A board or trace file that does not read is copied aside as `board.damaged-<stamp>.loro` and refused as `board-damaged`; it stays closed until a backup is restored or a device gives it back. Sync no longer writes over it: it treats it as missing, so a device that holds the board fills it. A sealed file the key does not open is damaged too (`store-unreadable`, no longer `store-unusable`). The check is `workspace check`, not a verb of its own, as every action is noun and verb.
- Backups go to one place, `backup.to`: a folder, S3 (path style, AWS Signature Version 4 written here over `ureq` and `sha2`, already used), WebDAV (`ureq`) or SFTP (the system's `sftp`, its keys, no secret, no new dependency). Each backup there is one archive sealed with the group key, its documents unsealed inside, so a device recovered with the 24 words opens it. The local copy stays: restore works offline. Numbers come after those at the place, so devices sharing it do not overwrite each other. The place is kept beside the backups as well, for a board that does not open.
- A deleted task goes to the trash: it stays in the board with `trashed` (its time) and the ids it was linked to, and `task_ids` leaves it out, so every listing, count and sync is as before. It goes for good 30 days later, checked when a task is deleted, or by `trash purge` or `trash empty`, which alone ask first; the node then removes its notes. Deleting no longer asks: the trash and ⌘Z are the way back. A task deleted with a series or an objective goes to the trash the same way.
- Convergence is proved by a property test in `cairn-core` (`engine::tests`): three copies of a board take random acts and random merges, then every copy reads the same, no task made is lost and none deleted comes back. The seed is fixed in `.cargo/config.toml` for the hook and CI; a nightly workflow draws one and runs 1024 cases.
- An occurrence has the id `<series id>/<day>`, so two devices apart that both make it write one task. The series trace, a list both append to, reads a `made`, `missed` or `skipped` of the same task and day once.
- A conflict is a rule two merged changes broke together: a blocking cycle, a task serving an objective and one under it, a task waiting on one in the trash, or serving an objective deleted. It is read from the board at each ask, never kept, so it goes as soon as one way out is taken. Each names its ways out as requests; the surface offers them and chooses none. Two open occurrences of one series is not one: 350 makes them one task.
- The Devices sheet opens on the list of devices; the link is made only on **Add a device…**, so opening the sheet spends no ticket. The recovery words can be copied: the person asked for it, and the words are shown once.
- A text note (`.md`, `.markdown`, `.txt`) is held in the board as Loro text, so two devices that edit it apart merge both edits; any other file is still held by its hash, the other version kept beside it. An edit made here is put in the board from a fork at the stand this device last wrote the note from (`notes-bases.json`), so it merges as an edit made apart, not as a rewrite of what came since.
- `device remove` takes the device out of the person document, so no device meets it, and makes a new group key dated now. A meeting gives the welcomer's key and its date; a device takes it only when it is not older than its own, so the new key spreads from the device that made it and an old one never comes back. Recovery takes the server's key with date 0.
- Live updates use no gossip: a change already wakes a round that dials each other device at once, about 300 ms on one machine, and the round each minute catches what was missed. A node test, release build only as under coverage it runs slower, fails over one second, and fails when the change does not wake the round; CI runs it. iroh-gossip would add a dependency for no gain at a few devices per person.
- The window shows the devices here, not what each focuses: the focus belongs to the person, the same on each device. A device is here when met in the last two rounds, 150 s.
- Reminders count back from the deadline, several per task, kept as seconds; a deadline with no hour counts from 09:00. The node reminds, every 30 s, with the notification of the system, so a window need not be open; the window shows none of its own, so one reminder is shown once. The notification moved to cairn-ipc, used by both.
- Fuzzing runs by hand on nightly, in `fuzz/`, a crate outside the workspace, so the stable checks and `cargo deny` stay as they are; its targets go through the public API of cairn-core only. The first run, 3 min a target, found nothing.
- On Linux the node's socket is a file in /tmp/cairn-<uid>, 0700 and owned by the user, not an abstract name, which has no rights. The place depends only on the uid, read from /proc/self, so a node and its surfaces meet whatever HOME each has.
- `make release` computes the version with git-cliff and tags locally; the push stays the person's. cliff.toml reads every path, since main holds only Rust.
- Each archive and installer carries LICENSE and THIRD_PARTY_NOTICES, made by cargo-about from the licences cargo deny accepts: the licences of the dependencies ask it of every copy. Slint's royalty-free text is pinned by its checksum in about.toml.
- The checks run on macOS and Linux only: on Windows a test that lets the command line start the node never ends, and no Windows machine can run the tests before a push. The release still builds the Windows archive and installer.
- A workspace that comes from another device moves the notes it finds in its folder to `notes.orphan-<stamp>` rather than taking them: they were never on its board and sync would send them to every device. They are kept, not deleted, and `workspace check` names them with the files put aside.
- The recap skill gives way to today, daily and weekly: daily and weekly read the handoff each session writes at its end in its session entry, not the other Claude Code sessions. The hook reminds of the open steps once after each commit, by a Stop that blocks once (stop_hook_active ends it), not at every turn: a turn without a commit has delivered nothing to tick.
- A task in backlog moves to todo on its deadline day when the board setting time.todo is on. The engine does it at each request, as series make their occurrences, not the node at the day's start: the window asks at least once a minute, and the engine stays the one that decides. A move back by hand that day wins: a task is moved only when it has not changed column that day, or never since it was made.
- agent.list lists every running session and marks each tied or not; the default workspace no longer takes the sessions of folders no workspace links, which put every session in the default and none in the others. The window shows the ones not tied apart, with a button that links their folder.
- The node looks at the notes folders every 2 s, by size and time only, and starts a sync round once a change stays one look: no watcher dependency, and the writes of an editor are grouped.
- --debug is a process-wide switch in cairn-ipc that ask_line sends as CAIRN_DEBUG: one switch for the command line, the window in-process and cairn mcp serve, and no change of the environment, which needs unsafe. debug report with no log refuses no-debug, which says to run with --debug.
- An agent state is a fact of this machine, kept in the node memory, not in the board: agent.report, the last seq wins; a working session silent for agents.silent is unknown, never guessed; a session ended is done for 5 min. Claude Code gives its state through its session file, so its hooks do not report it again (one source for one fact). No CAIRN_SESSION: an agent gives its own session id.
- The Agents tab says idle/all, not the waiting count: 0 read as no agent when ten sessions ran. The red mark still says a session waits.
- Agents beyond Claude Code show through their hooks and cairn agent report - (the hook JSON on stdin names the session_id): Codex and Gemini CLI give it; cairn reads no session file of theirs (no stable format). OpenCode: its plugin events are not documented enough to ship a snippet.
- OpenCode 2 has no hooks: cairn writes its plugin in the folder of the Claude Code plugin, so one write and one version serve both. The plugin follows OpenCode's session events (found in its code, not documented) and reports them in the order they come; it says done for its sessions when OpenCode stops. It runs `cairn` from the PATH and fails silent without it.
- The OpenCode plugin also gives the skills, the MCP server (access write) and the session hook, so one line in opencode.json gives all of cairn. The skills are read from the Claude Code plugin's folder, not copied; the hook is the same script, fed the JSON of Claude Code's events, with CAIRN_AGENT=opencode for its author and resume line. Its answers come back as synthetic messages: in Code Mode a tool's result text may not reach the model. Set aside: MCP skills (no hook duties) and a copy in the person's configuration (goes stale).
- The window answers the permissions of Codex and OpenCode as those of Claude Code: their requests take Claude Code's shape (Codex's PermissionRequest hook is the same JSON; the OpenCode plugin makes it from its permission evaluate hook), and the asks of a session reported with agent report are kept, not swept as gone. With no rules to save, allow for good allows once.
- A reference (prefix:suffix, free prefix) is a set on the task, unique on the board, so a mirror (work tracker, calendar) finds the task it made and updates it rather than make it twice. The answer gives refs only when a task has some.
- --filter is expanded by the engine into the arguments a list already takes, so one parser serves every list and the window, views and the engine keep those arguments.
- The Raycast extension calls the cairn command with --json, as an agent would: cairn keeps no local API and no webhook, and the extension holds no logic of its own.
- A list offers --filter alone: its keys are engine arguments that no surface offers, so one way remains; a list with no key has no --filter.
- The header folds the filter pills that do not fit into one +N chip, from widths estimated by their words: Slint gives no width of a pill to the code, and the buttons at the right must stay in view.
- An occurrence takes the hour of its rule as its own hour, so a meeting carries the time it takes place and its card can say it.
- The menu bar item is `cairn tray`, a process of its own that the person's node starts and starts again: the window closes, the node stays. It uses Slint's `SystemTrayIcon`; its `system-tray` feature adds `ksni` (Unlicense) for Linux. A node on another socket, as in tests, starts none.
- A task's worktree is `<repository>/.worktrees/<branch>`, the branch named from the title alone: cairn reads git and git never names cairn. The tie lives in `worktree.md` in the task's notes, which the session hook reads; git support is off until `git.on`, and cairn never removes a worktree.
- The node adds a task's git state to `task.show` and `task.list` when its notes name a worktree and `git.on` is true, read from git at each answer: the engine does no I/O, and a cache would go stale between two commits. Commits ahead count against the branch of the repository's main worktree.
- A debug line says the time to the millisecond and how long the node took. The window measures a page turn from the turn to the next frame drawn, and gives the line to the node with its next request: the node writes the log, and the window keeps no path of its own.
- The About sheet keeps Slint's AboutSlint widget at its least height: the royalty-free licence asks for the widget in an About screen, not for its size. The repository link is the workspace's `repository`, named once in `Cargo.toml`.
- A window closed asks the node nothing until it shows again, then reads at once; a page turn still reads before it draws, as the scenarios see a page whole; one refresh reads `series.list` and `objective.list` once for every page. agent.list checks each session once, with a system call (`rustix`), not a `kill` process: 12 process starts took 25 ms of each refresh.
- On macOS a notification comes from `cairn Notifier.app`, a Swift helper inside cairn.app: macOS gives the click to the bundle that posted, osascript posted as Script Editor, and the UserNotifications API from Rust needs `unsafe`. The helper only runs the commands the note carries; `Later` posts the same note again in an hour, so no reminder state lives in the node. Without the helper (a cargo build) osascript stays. A question takes one button per option, since an answer is an option's label.
- A sheet scrolls under its title, its buttons with the rest: `Sheet` has one `@children` slot, so holding the buttons apart would change every sheet. The command bar scrolls the line its arrows choose into sight.
- `make notify` shows each notification on the fixtures board while `make fixtures` runs: `cairn fixtures --notify` makes three new sessions that wait, since the window tells only a session that starts to wait after it opened, and the reminder's deadline comes from `date`, since the command line has no zone. The sandbox had overridden `CLAUDE_CONFIG_DIR` and `CAIRN_ASKS`, so the Agents page of the fixtures was empty; `FIXTURES` names them again.
- `workspace sync --here` marks the workspace in the person document with the key of the device that keeps it: every device stops syncing it and keeps its copy, where `--here` at creation only keeps it off the person document. The mark leaves the workspace listed, so `--everywhere` finds it again on each device. `follow` no longer takes in a workspace this device keeps here, which it could when another device shared it.
- A workspace a device leaves out is kept in `device.toml` under `left`, by board id with its name and folder: the choice is this device's, so the person document does not hold it, and `follow` skips the id. `take` names it again in the folder it had, so the files kept are used again. `--delete` deletes only the workspace's folder, never a notes folder outside it, which a vault may share.
- The keys help cuts its groups into columns in reading order, so the tallest column is as short as it can be (`cairn_view::keys::spread`); groups dealt in turn put the two long ones in one column. Four columns from 1200 px wide, three below: four in a small window cut the text.
- An agent takes each task put in todo only when this device says so (agents.todo, level device): a board value would sync, and a command it names would run on every device. The node looks after each change it makes or reads from a sync, never on a schedule; a task in todo when it turns on is left. The agent is a command the person names, so no model or company is tied in. Its MCP reach is capped by CAIRN_ACCESS, which every agent passes on to its MCP server. One that cannot start puts its task in blocked with the reason.
- Nothing in the window goes past its side: rows that can hold more than fits wrap (FlexboxLayout), and the header puts its tools on a second line rather than hide or cut one. A window scenario checks every element of each page at three widths, so a new overflow fails a test, not a person.
- The window draws the command key as the system names it: ⌘ on macOS, ⌃ elsewhere, a symbol as on macOS so a key cap keeps its width. One function in cairn-text, keys(), changes every text the window shows; the key table and the scenarios keep writing ⌘. symbols.ttf has no ⌃, so off macOS it comes from the system font.
- A text field of the window takes the line keys of a terminal, ⌃A ⌃E ⌃K ⌃U, as every macOS field does; one function in cairn-view says what each does, and each field calls it before Slint, which leaves these keys out. On Linux and Windows Ctrl+A keeps its meaning there, select all.
- A board renames its columns and deletes those of the band; each keeps its meaning, so every rule that moves a task still names the meaning. backlog, todo, current and done stay: the engine puts tasks there by itself. A column is deleted only empty, so no task is lost or moved without the person.
- A task hidden until a day leaves only the listing, not the board: the engine still finds it by its number, by `--waiting`, and counts it per column, so it is never lost. A time before the deadline follows the deadline as it moves.
- The days to come are shown on the Time page, not on a calendar page of its own: one page reads a day whether it is past or to come. The engine answers them with the timesheet, as `coming`; an occurrence still to make has no task yet, so it opens nothing.
- The cairn skill proposes the tasks of a column that can run in parallel, and starts one agent per task only on the person's yes: tasks that block each other, share files or wait on the person stay in order. It qualifies a task against the labels the board already uses, not a fixed list: each board names its own kinds.
- A socket named by an absolute path is a file at that path, on every system: tests put theirs in their own temporary folder, so a node they kill leaves nothing in /tmp. The node's lock keeps the socket's file name only, in the data folder.
- A session's short id is the last 6 characters of its id: OpenCode and Codex ids start with a time, so their heads are the same for sessions started near each other; the tail of every id is random.
- The OpenCode plugin reports nothing once OpenCode stops it: a Stop reminder can start a run after the session is done, and the Agents page would read it working.
- To quit cairn stops the node and tells each window and the systray to quit, through the line they watch; ⌘W only hides the window. A command line or an MCP server starts the node again when it asks.
- A join link is its bytes in base64url, a default relay of iroh as one byte: about 100 characters against 200, and a smaller QR code. A link of the old form, also kept in device addresses and sync.server, is still read; an older cairn cannot read the new one, and is not served. data-encoding gives base64url: it was already in the tree, and it has no dependency.
- A window reads the board when it becomes active, and every 2 s while a read fails; the band then gives the hour of the last read. A window left open for days showed a board days old, and only a restart read it again.
