# Plug in an agent

With Claude Code, install the plugin; it declares the MCP server for you:

```sh
cairn plugin show     # how to install the plugin of this version
cairn plugin write    # write it where Claude Code reads it
```

With any other MCP client, declare the server yourself:

```json
{
  "cairn": {
    "command": "cairn",
    "args": ["mcp", "serve", "--access", "write"],
    "env": { "CAIRN_WORKSPACE": "work" }
  }
}
```

`--access` says how far the agent reaches: `read`, the default, only looks;
`write` also adds and changes; `full` also deletes and restores. A tool past
that level is not offered. The variable `CAIRN_ACCESS` caps it:
`CAIRN_ACCESS=write` keeps a server started with `--access full` at `write`.

The agent then has one tool per command, under the same name: `task_new`,
`task_list`, `objective_show`. It answers from one workspace, the one the
server started on.

Ask it, in your own words:

- "let's work on cairn#12" — it focuses the task and reads its notes;
- "what should I work on?" — it weighs the board and proposes;
- "where do things stand?" — it reads back the work in focus and done.

What it did is in each task's trace, said as its own.

## An agent for each task put in todo

This device can start an agent on each task that enters todo. It is off by
default. Set the keys at the level `device`, in the window: Settings, This
device, section Agent.

| Key | Says | Default |
|---|---|---|
| `agents.todo` | Turn it on. | `false` |
| `agents.todo_folder` | The git repository. Each task gets a worktree in it. | |
| `agents.todo_agent` | The command that starts the agent: `claude`, `codex`, `opencode --prompt`. | `claude` |
| `agents.todo_terminal` | The terminal the agent runs in. Empty: the first one installed. | |
| `agents.todo_label` | Take only the tasks with this label. Empty: every task. | |
| `agents.todo_at_once` | How many agents run at once. | `1` |
| `agents.todo_access` | The access of its cairn MCP: `write` or `full`. | `write` |

```sh
cairn config set git.on true
cairn config set agents.todo_folder ~/code/project --level device
cairn config set agents.todo true --level device
```

Then, for each task that enters todo, the node:

1. makes the worktree of the task, as `cairn agent start --worktree` does;
2. starts `<agent> "let's work on cairn#<n>"` in the terminal, with
   `CAIRN_ACCESS` set to `agents.todo_access`;
3. starts the next task when fewer than `agents.todo_at_once` of the tasks it
   started are still in todo or current.

- A task in todo when you turn it on is not taken.
- Nothing is pushed: the agent works in its worktree.
- When the agent cannot start, the task goes to blocked. Its reason says why:
  `the agent did not start: git-off`.
- The session shows on the Agents page. Stop it from its terminal.

## Its state on the Agents page

An agent other than Claude Code shows on the Agents page when its hooks say
its state. Each hook runs `cairn agent report - <state> --agent <name>`. The
`-` reads the JSON the hook gets on standard input and takes its
`session_id`.

| Agent | working | waiting | idle | done |
|---|---|---|---|---|
| Codex | `UserPromptSubmit`, `PostToolUse` | `PermissionRequest` | `SessionStart`, `Stop` | `SessionEnd` |
| Gemini CLI | `BeforeAgent` | `Notification` | `SessionStart`, `AfterAgent` | `SessionEnd` |

Codex, in `~/.codex/hooks.json`. Trust the hooks with `/hooks`:

```json
{"hooks": {
  "UserPromptSubmit": [{"hooks": [{"type": "command", "command": "cairn agent report - working --agent codex"}]}],
  "PostToolUse": [{"hooks": [{"type": "command", "command": "cairn agent report - working --agent codex"}]}],
  "PermissionRequest": [{"hooks": [
    {"type": "command", "command": "cairn agent report - waiting --agent codex"},
    {"type": "command", "command": "cairn agent ask --request -", "timeout": 86400}
  ]}],
  "Stop": [{"hooks": [{"type": "command", "command": "cairn agent report - idle --agent codex"}]}],
  "SessionEnd": [{"hooks": [{"type": "command", "command": "cairn agent report - done --agent codex"}]}]
}}
```

With `agents.permissions = true` and a window open, `cairn agent ask`
puts each permission of Codex on its card: **Allow** or **Deny**. Allow for
good allows once. With no window open, Codex asks in its terminal.

Gemini CLI, in `~/.gemini/settings.json`:

```json
{"hooks": {
  "BeforeAgent": [{"hooks": [{"type": "command", "command": "cairn agent report - working --agent gemini"}]}],
  "Notification": [{"hooks": [{"type": "command", "command": "cairn agent report - waiting --agent gemini"}]}],
  "AfterAgent": [{"hooks": [{"type": "command", "command": "cairn agent report - idle --agent gemini"}]}],
  "SessionEnd": [{"hooks": [{"type": "command", "command": "cairn agent report - done --agent gemini"}]}]
}}
```

## OpenCode

cairn writes a plugin for OpenCode 2. It gives OpenCode what the Claude Code
plugin gives Claude Code:

- the cairn skills;
- the cairn MCP server, with the access `write`;
- the session hook: the session entry in the task's notes, the focus held
  and let go, the open steps after a commit;
- the state of each OpenCode session on the Agents page.

1. Write the plugin:

   ```sh
   cairn plugin write
   ```

2. Find its folder: the `plugin` line of `cairn plugin show`, then
   `cairn/opencode`.
3. Add the folder to `~/.config/opencode/opencode.json`:

   ```json
   {"plugins": ["<plugin>/cairn/opencode"]}
   ```

4. Start OpenCode again.

Do not also add the cairn MCP server with `opencode mcp add`: the plugin
declares it.

| OpenCode event | State | Session hook |
|---|---|---|
| `session.execution.started`, a permission or a question answered | working | |
| `permission.asked`, `form.created` | waiting | |
| a message of the person | | `UserPromptSubmit` |
| `task_focus` or `task_unfocus` done | | `PostToolUse` |
| `session.execution.succeeded` | idle | `Stop` |
| `session.execution.failed`, `interrupted` | idle | |
| `session.deleted`, OpenCode stops | done | `SessionEnd` |

What the hook says comes into the session as a message. The session entry
names the session `opencode session <id>`, and continues it with
`opencode -s <id>`.

`cairn`, `bash` and `jq` must be on the `PATH` of OpenCode. Without
`cairn`, the plugin says nothing, the skills stay, and OpenCode works as
before.

With `agents.permissions = true` and a window open, each permission OpenCode
would ask comes on the session's card: **Allow** or **Deny**. Allow for good
allows once. With no window open, OpenCode asks in its terminal.

## Another agent

Another agent: run the same command from its hooks or plugins, with its own
session id in place of `-`. The window does not answer the permissions of
these agents: the agent asks in its terminal.

See [the MCP server](mcp.md) and [Claude Code](claude-code.md).
