# Download cairn

One binary for macOS, Linux and Windows, nothing else to install.

| system | how |
|---|---|
| macOS | `brew install --cask vonglasow/tap/cairn`: the window as `cairn.app`, and `cairn` on the `PATH`; or the archive for Apple silicon (`macos-aarch64`) or Intel (`macos-x86_64`) |
| Linux | `brew install vonglasow/tap/cairn`, or the archive for x86-64 (`linux-x86_64`) or ARM64 (`linux-aarch64`) |
| Windows | the installer, or the archive holding `cairn.exe` (`windows-x86_64`): put it in a folder on your `PATH` |

Every version is on GitHub, in the
[latest release](https://github.com/vonglasow/cairn/releases/latest), with
what changed. Each archive comes with `SHA256SUMS`.

## From an archive

Unpack it and put `cairn` on your `PATH`:

```sh
install -m 755 cairn ~/.local/bin/cairn     # or /usr/local/bin, with sudo
cairn --help
```

A release is tagged `vX.Y.Z`: one archive for each system,
`cairn-<os>-<arch>.tar.gz`, such as `cairn-macos-aarch64.tar.gz`. Each holds
one binary, `cairn`: the command
line, the node as `cairn node` and the window as `cairn gui`. Nobody starts the
node by hand: the command line, MCP and the window start it when none runs.

## Upgrade

With Homebrew, `brew upgrade cairn`; a Mac that had the formula of 0.15 runs
`brew uninstall cairn` then `brew install --cask vonglasow/tap/cairn` once.
From an archive, `cairn upgrade` fetches the newest release for your system,
checks it against `SHA256SUMS`, puts it in place of the one you ran, then
stops the node, which the next command starts again. A cairn in
`/usr/local/bin` is upgraded with `sudo cairn upgrade`. Over MCP it is
refused: an upgrade is a person's. Your work stays where it is: `cairn
migration list` says the format of the board and the one this cairn writes.

## Open it like an application

The window comes as an installer for each system, beside the archives:
`cairn-desktop-macos-<arch>.dmg`, `cairn-desktop-windows-<arch>.exe`,
`cairn-desktop-linux-<arch>.deb` and `cairn-desktop-linux-<arch>.AppImage`.
Each holds `cairn`, which opens the window when it starts with no word and no
terminal. On a Mac, drag `cairn` to Applications: it opens from Launchpad. On
Windows, the installer adds cairn to the Start menu. On Debian and Ubuntu,
the `.deb` adds it to the applications menu, in GNOME, KDE and the others.
The AppImage, or the window run from an archive, adds itself to that menu the
first time it opens, under `~/.local/share`. When an entry somebody else
wrote is there, it asks first whether to put its own in place of that one,
and keeps what it replaced. The window starts the node when none answers.

The window shows its logo: on Linux, `cairn gui` writes the menu entry and
icons the first time it opens, and again when a newer cairn brings a new
logo, so the desktop reads it past its icon cache; a desktop that holds its
icons in memory, as GNOME does, shows it from the next session. macOS shows
the logo in the Dock, and `cairn.exe` carries it.

## Where your work is kept

In cairn's data folder: `~/Library/Application Support/cairn` on macOS,
`~/.local/share/cairn` on Linux, `%APPDATA%\cairn` on Windows. Each workspace
is a folder there, under `workspaces/`, unless you name another: its board,
and one folder per task for its notes. `cairn workspace show` says where.

Then: [the first five minutes](usage.md), and
[plug in your agent](plug-in-an-agent.md).
