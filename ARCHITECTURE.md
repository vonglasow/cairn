# Architecture

Read this before you add a crate. The reason for each choice is one line in
[DECISIONS.md](DECISIONS.md). The rules of work are in [CLAUDE.md](CLAUDE.md).

## Layers

```
binary     cairn                                             starts a surface or the node
surfaces   cairn-cli  cairn-mcp  cairn-desktop  cairn-ffi    parse, show
shown      cairn-text  cairn-view                            words, view models
node       cairn-node  cairn-ipc                             I/O, one per person
below      cairn-net  cairn-crypto  cairn-v1                 network, keys, v1 store
engine     cairn-core                                        every decision, no I/O
```

A crate uses only the crates its `Cargo.toml` names. A crate is created by
the task that needs it.

| crate | may use |
|---|---|
| `cairn-core` | loro, serde, serde_json, ulid, thiserror, jiff (time zone rules, no I/O) |
| `cairn-crypto` | openmls, ed25519-dalek, curve25519-dalek (the recovery seal), chacha20poly1305, argon2 (the password), sha2, bip39, keyring (and keyring-core, its mock store to test), getrandom, thiserror; tempfile to test |
| `cairn-net` | crypto, iroh, iroh-gossip, iroh-blobs, tokio, thiserror, data-encoding (the short link) |
| `cairn-ipc` | core (types), interprocess, serde_json, tokio |
| `cairn-text` | core (types), fluent-bundle, anstyle, serde_json; insta to test |
| `cairn-view` | core (types), text, serde, serde-saphyr, thiserror |
| `cairn-v1` | core (types), rusqlite (bundled), serde_json, toml |
| `cairn-node` | core, crypto, net, ipc, text, v1, serde_json, toml_edit, notify, directories, tracing, jiff (the system time zone), ureq, flate2, tar, sha2 (the upgrade, the notes), rustix (is a process alive, on Unix), tokio (the runtime of `cairn-net`) |
| `cairn-cli` | ipc, text, mcp, clap, clap_complete, rpassword (a secret asked at the terminal) |
| `cairn` | cli, node, desktop — the one binary `cairn`: `cairn node` runs the node, `cairn gui` the window, the rest is the command line |
| `cairn-mcp` | core, ipc, text, serde_json |
| `cairn-desktop` | core (types), ipc, view, text, serde_json, slint, jiff (the system time zone), qrcode (the pairing ticket); png to test |
| `cairn-ffi` | node (in-process), view, text, uniffi |
| `cairn-server` | net, crypto, axum, sqlx, webauthn-rs, iroh-relay |
| `xtask` | core, mcp, text, serde_json, pulldown-cmark — `cargo xtask schemas` pins every MCP tool's schema in `schemas/mcp-tools.json`; `cargo xtask site` makes the site; tempfile to test |
| `cairn-bdd` | to test only: core, desktop, ipc, text, slint, i-slint-backend-testing, cucumber, serde_json — runs `bdd/features/*.feature` on the window |

Never: `cairn-server` → `cairn-core`; a surface → `cairn-node`, `-net` or
`-crypto` (the `cairn` crate only starts them, it is no surface); `cairn-core` → another cairn crate.

## Checks

`prek` runs `cargo fmt`, `clippy -D warnings`, `cargo deny`,
`cargo xtask schemas --check` (the MCP tools' schemas pinned in
`schemas/mcp-tools.json`; `cargo xtask schemas` writes them again, and a
change that breaks an agent says `BREAKING CHANGE`) and
`scripts/cover.sh` (the tests, then 90 % of lines in all and 85 % per crate)
for the Rust files. `.github/workflows/check.yml` runs the same on macOS,
Linux and Windows.

## Threat model

What cairn keeps safe: the boards, their notes and trace, the keys. Who may
want them: a thief of a device or of a backup, the network between devices,
a relay or a server, another user of the same machine, a file or a peer that
sends bytes made to break a parser.

| Threat | What holds it |
|---|---|
| A disk, a backup or a server read | each file sealed (XChaCha20-Poly1305) with the key of its workspace; the key in the keychain of the system, or under a password (Argon2) |
| The network, a relay | iroh: QUIC, each device named by its key; what devices send signed by the device and sealed with the group key |
| A stranger joins | a ticket carries a code used once; a device not in the person document is not met |
| A device lost | `device remove`: out of the person document, and a new group key, dated, that only newer keys replace |
| The server | sees sealed bytes, their names, sizes and times; a cap on devices, on bytes and on asks a minute |
| Every device lost | 24 recovery words give the person key; the workspace key is sealed for it |
| Bytes made to break a parser | sync updates, documents on the disk and `task import` are fuzzed (`fuzz/`: `cargo +nightly fuzz run sync`, `load`, or `import corpus/import seeds/import`) |
| Another user of the machine | the node's socket: a file in `/tmp/cairn-<uid>`, a folder only its user reads, on Linux; a file in `/tmp` on macOS and a named pipe on Windows, which refuse another user's writes |
| An agent | the access it is given, Read, Write or Full, checked by the engine for each action |

Accepted: a process of the same user reaches the node and the keychain; the
server learns when and how much each device writes; a device removed keeps
what it held, and its room on the server until the server forgets it; who
has the server's link may take one of its rooms, but reads nothing.

## The board document

`cairn-core/src/doc` holds the Loro layout. Ids are ULIDs, never numbers. A
set is a map of `true`, so an add and a remove made at the same time both
hold. A container inside another is mergeable: made at the same time on two
devices, it is one container, and nothing written in either is lost.

| container | Loro type | holds |
|---|---|---|
| `meta` | map | format, board id, name, colour |
| `tasks/<id>` | map | number, title, description (text), column, rank, priority, reason, deadline, estimate, archived, series, day, created, column_since |
| `tasks/<id>/labels`, `blockers`, `objectives`, `assignees` | map → true | the sets of a task |
| `tasks/<id>/steps` | movable list of maps | title, done |
| `links/<idA:idB>` | map → true | one key per pair, the smaller id first |
| `objectives` | movable tree | order and parent; node data: number, title, description, state, priority, labels, deadline, estimate, waits_on |
| `labels/<label>` | map | colour, scope |
| `series/<id>` | map | number, title, priority, estimate, arrives, rule, start, stopped, steps, deleted; labels and objectives (sets); acts (movable list) |
| `views` | movable list | name, column, priority, due_before, focus, search, labels, objectives, itself, archived, with_archived, unblocked |
| `settings` | map | the board level of each key |
| `focus/<person>/<task>` | map | since, renewed |
| `numbers/<device>` | map | blocks given, next free |

The person document, `person.loro` in the data folder, follows the person to
each of their devices and no other: a device not in its `devices` is refused
it (`not-your-device`).

| container | Loro type | holds |
|---|---|---|
| `settings/people/<person>` | map | the person level of each key |
| `devices/<key>` | map | name, and `at`: where the device listened last, as a link with no code |
| `workspaces/<board id>` | map | name |

The order of a task in its column is a fractional `rank` (`doc/rank.rs`), not
a place in a list: a move is one field, and two moves made at once never
duplicate a task. Conflicts are never stored: they are computed from the
board after each merge.

## The engine

`cairn-core/src/engine` is the one door: `Engine::ask(&Request, &mut
Context) -> Result<Answer, Refusal>`. It checks the request against the
catalogue, runs the action, records each change in the trace, and answers a
shape name and its JSON. `Context` brings who asks, the surface, the wall
clock and the source of ids: the engine reads no clock and makes no id
itself.

The engine keeps the tasks and the trace entries it last read, with the
version of the document they came from, and reads them again only when that
version moves. A test counts these reads: a request that changes nothing
reads nothing again.

## Release

A version is a tag `vX.Y.Z` on `main`, after `v0.15.1` of v1. The workspace
stays at `0.0.0`: a build from source is no version, and the workflow
stamps the tag's version.

1. `NOTES.md` says what a person must know about the version;
   `make next-version` says the tag `make release` would make.
2. `make release`, on `main` with a clean tree (`scripts/release.sh`):
   - git-cliff reads the next version off the commits since the last tag;
     before 1.0, a break takes the minor number;
   - it refuses a version that is not `vX.Y.Z`, a tag already there, or
     nothing since the last tag;
   - `prek run --all-files`, then the changelog of the version;
   - the annotated tag, here only.
3. The person pushes the tag: `git push origin vX.Y.Z`. Nothing else
   pushes.
4. `.github/workflows/cairn-release.yml` runs on the tag:
   - the checks again on the tagged commit;
   - on macOS, Linux and Windows, `cairn-<os>-<arch>.tar.gz` holding the one
     binary, `LICENSE` and `THIRD_PARTY_NOTICES` (cargo-about, `about.toml`;
     the installers carry both too), and the installers `cairn-desktop-<os>-<arch>.<ext>`;
     `cairn.app` carries `cairn Notifier.app`, built from `assets/macos/notifier`
     by `scripts/notifier.sh` with `swiftc`;
   - the macOS and Linux archives again as `cairn-vX.Y.Z-<goos>-<goarch>.tar.gz`,
     the names v1's `cairn upgrade` looks for, so it installs this version;
   - `SHA256SUMS`, the changelog, and the GitHub release, its notes
     `NOTES.md` then the changelog;
   - `scripts/tap.sh` writes the cask `Casks/cairn.rb` (macOS: `cairn.app`
     from the `.dmg`, `cairn` on the `PATH`, the quarantine cleared) and the
     formula `Formula/cairn.rb` (Linux); the `tap` job pushes them to
     `vonglasow/homebrew-tap` with the `GH_TOKEN` secret. v1 stays there as
     `cairn@0.15`;
   - `cargo xtask site` makes the site from the tagged commit, and the
     `pages` job puts it on GitHub Pages, whose source is set to "GitHub
     Actions" once, by hand.

The site is the home page `crates/xtask/site/home.html`, one page per
`docs/*.md`, the commands and tools from the catalog and their Fluent text,
and the configuration keys from `settings::KEYS`. Its pictures are
`assets/site/*.png`, captures of the window: a window that changes much
takes new ones. `make site` makes it in `target/site` and serves it at
http://localhost:8000; `VERSION=v0.16.0` names the version it shows.

Run by hand (`workflow_dispatch`), the workflow builds the archives and
stops.

## From v1

`cairn-v1` reads a v1 store in its last shape; an older store is brought up
by v1's `migration apply` first. Every v1 table has a home here:

| v1 | cairn |
|---|---|
| `tasks` number, title, description, priority, deadline, estimate, because, archived | `tasks/<id>`: same fields; `because` → `reason`; a new ULID, the number kept |
| `tasks.state` | `column`; `column_since` from the last `moved`/`created` of the trace |
| `tasks.position` | `rank`, made from the order in each column |
| `labels`, `objective_labels`, `series_labels` | the `labels` set of the task, objective or series |
| `labels_kept`, `label_colours`, `label_scopes` | `labels/<label>`: kept, colour, scope |
| `blockers` | `tasks/<id>/blockers` |
| `links` low, high | `links/<idA:idB>` |
| `steps` | `tasks/<id>/steps`, in `place` order |
| `task_objectives` | `tasks/<id>/objectives` |
| `objectives`, `parent`, `position` | a node of the `objectives` tree, in `position` order |
| `objective_waits` | the objective's `waits_on` |
| `focused` | `focus/<person>/<task>`, the person who migrates |
| `views`, `view_labels`, `view_objectives` | the `views` list, in `place` order; `state` → `column` |
| `series`, `series_objectives` | `series/<id>`; `steps` split on new lines |
| `series_acts` | the series' `acts`; `task_number` → the task's id, `author` → `by` |
| `trace` | the trace: one entry per row, `did` mapped to the action, `author` → person, `through` → surface, `at` → the clock |
| `migrations`, `sqlite_sequence` | nothing: `meta.format` and its number blocks replace them |
| `settings.toml` beside the store | the board level of the settings |
| `~/.config/cairn/config.toml`: workspaces, places | `device.toml`: the workspaces; other keys the device or person level |
| `<notes>/<number>/` | the same folder: cairn keeps the number in the path |
| `cairn.db.notes.json` | the workspace's notes folder in `device.toml` |
| `backups/`, `debug/` | not carried: v1 keeps them; cairn makes its own |

The trace is the source of time spent in both: `focus taken`, `focus
released` and `time added` (`was` the day, `became` the length) become
`task.focus`, `task.unfocus` and `timesheet.add` entries.
