<p align="center"><img src="assets/logo/cairn-128.png" alt="cairn" width="96"></p>

<h1 align="center">cairn</h1>

<p align="center">Your tasks, the objectives they serve and the time they took, on a board of your own.</p>

<p align="center">
<a href="https://github.com/vonglasow/cairn/actions/workflows/check.yml"><img src="https://github.com/vonglasow/cairn/actions/workflows/check.yml/badge.svg" alt="check"></a>
<a href="https://github.com/vonglasow/cairn/releases/latest"><img src="https://img.shields.io/github/v/release/vonglasow/cairn" alt="latest release"></a>
<a href="https://vonglasow.github.io/cairn/"><img src="https://img.shields.io/badge/docs-vonglasow.github.io%2Fcairn-7b93ff" alt="documentation"></a>
<img src="https://img.shields.io/badge/written_in-Rust-555" alt="Rust">
<img src="https://img.shields.io/badge/runs_on-macOS_%7C_Linux_%7C_Windows-555" alt="macOS, Linux and Windows">
<a href="https://vonglasow.github.io/cairn/commands.html"><img src="https://img.shields.io/badge/MCP-server-7b93ff" alt="MCP server"></a>
</p>

cairn is a personal task manager for people who work at a terminal and with AI
agents. One binary reaches one board three ways: the command line, a desktop
window, and an MCP server for agents. Each surface
calls the same engine, so each one behaves the same way.

**[Read the documentation](https://vonglasow.github.io/cairn/)** — the guide,
every command, every MCP tool and every configuration key.

- **Tasks on a board**, with priorities, labels, steps, links, deadlines and
  estimates.
- **Objectives** that add up the progress and time of the tasks serving them.
- **Views**: the filters of a listing kept under a name.
- **Series**: a task that comes back, every weekday or three days after it
  was done.
- **Time from focus**: the task in focus counts its time; `timesheet` reads it
  back.
- **Built for agents**: an MCP server and a Claude Code plugin.
- **Local and yours**: a board in a folder and a folder of notes; no account,
  no server, no telemetry.

## Install

```sh
brew install vonglasow/tap/cairn
```

On Windows, or without Homebrew, take the archive for your system from the
[latest release](https://github.com/vonglasow/cairn/releases/latest) and put
`cairn` on your `PATH`.
[Installing](docs/download.md) covers each system, and [INSTALL.md](INSTALL.md)
building from source. The v1 releases, written in Go, stay downloadable from
the releases and as `brew install vonglasow/tap/cairn@0.15`.

## Quick start

```sh
cairn task new "Write the spec"      # task 1, in the backlog
cairn task edit 1 --column todo       # move it
cairn task focus 1                   # work on it: its time is counted
cairn task list                      # the board, column by column
cairn timesheet show                 # how long today's work took
```

Then open the same board wherever you prefer:

| Command | Opens |
|---|---|
| `cairn gui` | the board in a window |
| `cairn mcp serve` | the board for an agent, over MCP |

`cairn node` runs the node every surface talks to; nobody needs to start it,
each surface does when none runs. `cairn --help` lists every command, and `cairn <thing> <verb> --help` shows
examples.

## Documentation

- [Using cairn](docs/usage.md): tasks, objectives, focus and time, labels,
  backups
- [The window](docs/gui.md) and [MCP](docs/mcp.md)
- [Configuration](docs/config.md): nothing needs configuring, and workspaces
  keep several boards apart
- [With Claude Code](docs/claude-code.md): `cairn plugin show` prints the two
  commands that install the plugin
- Upgrading: `brew upgrade cairn`, or `cairn upgrade` for a release archive;
  a board a new version reshapes waits for `cairn migration apply`, which
  saves a backup first

## Reporting a bug

Run cairn again with `CAIRN_DEBUG=1` in front of the command, do the one
thing that goes wrong, then `cairn debug report`, and attach the archive it writes to an
[issue](https://github.com/vonglasow/cairn/issues). None of the text you typed
is in it.

## Contributing

cairn is written scenario first, then test, then code, and every commit passes
the checks. Whoever develops cairn reads
[ARCHITECTURE.md](ARCHITECTURE.md), the decisions in
[DECISIONS.md](DECISIONS.md) and the rules in [CLAUDE.md](CLAUDE.md).

## License

cairn is under the MIT license: see [LICENSE](LICENSE). `cargo deny check
licenses` lists the licenses of what cairn is built from.
