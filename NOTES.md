cairn 0.16 is written again from the start, and takes the place of the
`cairn` of 0.15. It does not change the boards of 0.15.

**The board in the terminal ends.** cairn has no `tui`. Its surfaces are the
command line, the MCP server and the window. cairn 0.15 stays in Homebrew as
`cairn@0.15`, and its `cairn tui` keeps working on its boards.

`cairn migration apply --from v1:<workspace>` copies a 0.15 workspace into a
board of 0.16. The 0.15 board does not change.

**Installing.** On macOS, cairn is now a cask: the window as `cairn.app`, and
`cairn` on the `PATH`. A Mac with the formula of 0.15 moves once:

```sh
brew uninstall cairn
brew install --cask vonglasow/tap/cairn
```

On Linux, `brew upgrade cairn` takes 0.16. `cairn upgrade` of 0.15 takes it
too, on macOS and Linux; on Windows it says the release has no binary for
the system: take the installer from the release.
