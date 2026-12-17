cairn 0.17 adds to 0.16. It does not change the boards of 0.16.

**Installing.** On macOS: `brew upgrade --cask cairn`. On Linux:
`brew upgrade cairn`. On Windows, take the installer from the release.

**Notifications on macOS.** cairn sends its notifications itself now. A
click on one opens the task or the agent session. macOS asks once to let
cairn send notifications: allow it. If you said no, change it in System
Settings › Notifications › cairn.

**Backups on Windows.** A backup failed with "Access is denied". It works
now, and so does `cairn migration apply --from v1`.

**Workspaces and devices.** You can choose where a workspace syncs:

- `cairn workspace sync <name> --here` stops the sync of a workspace on
  every device; `--everywhere` starts it again.
- `cairn workspace leave <name> --yes` keeps a workspace off this device
  only. Add `--delete` to delete its files on this device.
  `cairn workspace take <name>` takes it back.
