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
that level is not offered.

The agent then has one tool per command, under the same name: `task_new`,
`task_list`, `objective_show`. It answers from one workspace, the one the
server started on.

Ask it, in your own words:

- "let's work on cairn#12" — it focuses the task and reads its notes;
- "what should I work on?" — it weighs the board and proposes;
- "where do things stand?" — it reads back the work in focus and done.

What it did is in each task's trace, said as its own.

## Its state on the Agents page

An agent other than Claude Code shows on the Agents page when its hooks say
its state. Each hook runs `cairn agent report - <state> --agent <name>`. The
`-` reads the JSON the hook gets on standard input and takes its
`session_id`.

| Agent | working | waiting | idle | done |
|---|---|---|---|---|
| Codex | `UserPromptSubmit` | `PermissionRequest` | `SessionStart`, `Stop` | `SessionEnd` |
| Gemini CLI | `BeforeAgent` | `Notification` | `SessionStart`, `AfterAgent` | `SessionEnd` |

Codex, in `~/.codex/hooks.json`. Trust the hooks with `/hooks`:

```json
{"hooks": {
  "UserPromptSubmit": [{"hooks": [{"type": "command", "command": "cairn agent report - working --agent codex"}]}],
  "PermissionRequest": [{"hooks": [{"type": "command", "command": "cairn agent report - waiting --agent codex"}]}],
  "Stop": [{"hooks": [{"type": "command", "command": "cairn agent report - idle --agent codex"}]}],
  "SessionEnd": [{"hooks": [{"type": "command", "command": "cairn agent report - done --agent codex"}]}]
}}
```

Gemini CLI, in `~/.gemini/settings.json`:

```json
{"hooks": {
  "BeforeAgent": [{"hooks": [{"type": "command", "command": "cairn agent report - working --agent gemini"}]}],
  "Notification": [{"hooks": [{"type": "command", "command": "cairn agent report - waiting --agent gemini"}]}],
  "AfterAgent": [{"hooks": [{"type": "command", "command": "cairn agent report - idle --agent gemini"}]}],
  "SessionEnd": [{"hooks": [{"type": "command", "command": "cairn agent report - done --agent gemini"}]}]
}}
```

Another agent: run the same command from its hooks or plugins, with its own
session id in place of `-`. The window does not answer the permissions of
these agents: the agent asks in its terminal.

See [the MCP server](mcp.md) and [Claude Code](claude-code.md).
