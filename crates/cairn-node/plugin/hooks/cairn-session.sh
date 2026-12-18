#!/usr/bin/env bash
# Ties this session to its task through a session entry in the task's notes, or the worktree it opens in; never blocks, always exits 0.

idle=${CAIRN_IDLE_SECONDS:-600}
input=$(cat)
field() { jq -r "$1 // empty" <<<"$input"; }
session=$(field .session_id)
cd "$(field .cwd)" 2>/dev/null || true
agent=${CAIRN_AGENT:-claude}
export CAIRN_AUTHOR="$agent session $session"
resume="claude --resume"
[ "$agent" != opencode ] || resume="opencode -s"
notes=$(cairn workspace show --json 2>/dev/null | jq -r '.notes // empty')
waits="${TMPDIR:-/tmp}/cairn-idle-$session"
heads="${TMPDIR:-/tmp}/cairn-head-$session"

open() { grep -L '^released' "$@" 2>/dev/null; }
entry=$(open "$notes"/tasks/*/*-session-"$session".md | head -1)
task=""
[ -z "$entry" ] || task=$(basename "$(dirname "$entry")")

close_link() { echo "released $(date -u +%FT%TZ)" >>"$entry"; }
let_go() {
  open "$notes/tasks/$task"/*-session-*.md | grep -qv -- "-session-$session.md" ||
    cairn task unfocus "$task" >/dev/null 2>&1
}

case $(field .hook_event_name) in
  PostToolUse)
    n=$(field .tool_input.number)
    case $(field .tool_name) in
      *task_focus)
        shown=$(cairn task show "$n" --json 2>/dev/null) || exit 0
        column=$(jq -r '.column // empty' <<<"$shown")
        [ "$column" = current ] || jq -n --arg c "cairn: cairn#$n is in $column, not current. Say so to the person, and ask before working on it." \
          '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: $c}}'
        git rev-parse HEAD >"$heads" 2>/dev/null || rm -f "$heads"
        [ "$n" != "$task" ] || exit 0
        [ -z "$entry" ] || { let_go; close_link; }
        dir=$(jq -r .notes <<<"$shown")
        mkdir -p "$dir"
        printf 'cd %s\n%s %s\n' "$(field .cwd)" "$resume" "$session" \
          >"$dir/$(date +%F)-session-$session.md" ;;
      *task_unfocus)
        [ -n "$n" ] && [ "$n" = "$task" ] && close_link ;;
    esac ;;
  UserPromptSubmit)
    rm -f "$waits".*
    [ -z "$task" ] || cairn task focus "$task" >/dev/null 2>&1 ;;
  Stop)
    [ -z "$task" ] || {
      wait=$(mktemp "$waits.XXXXXX")
      (sleep "$idle"; [ ! -e "$wait" ] || { let_go; rm -f "$wait"; }) </dev/null &>/dev/null &
      head=$(git rev-parse HEAD 2>/dev/null)
      [ -z "$head" ] || [ ! -f "$heads" ] || [ "$(cat "$heads")" = "$head" ] ||
        [ "$(field .stop_hook_active)" = true ] || {
        left=$(cairn task show "$task" --json 2>/dev/null |
          jq -r '[.steps[]? | select(.done | not) | .title] | join("; ")')
        [ -z "$left" ] || jq -n --arg r "cairn: a commit was made on cairn#$task. Tick each step its work finished (step_edit with done); say which stay open, and why: $left" \
          '{decision: "block", reason: $r}'
      }
      [ -z "$head" ] || [ ! -f "$heads" ] || echo "$head" >"$heads"
    } ;;
  SessionStart)
    top=$(git rev-parse --show-toplevel 2>/dev/null)
    tie=$(grep -lFx "path: $top" "$notes"/tasks/*/worktree.md 2>/dev/null | head -1)
    [ -z "$top" ] || [ -n "$entry" ] || [ -z "$tie" ] || {
      n=$(basename "$(dirname "$tie")")
      cairn task focus "$n" >/dev/null 2>&1 &&
        printf 'cd %s\n%s %s\n' "$(field .cwd)" "$resume" "$session" \
          >"$notes/tasks/$n/$(date +%F)-session-$session.md"
    }
    cairn workspace show --json 2>/dev/null | jq -r 'select(.why)
      | "cairn: the cairn MCP server of this session answers from the workspace \(.workspace // .folder) (\(.folder)), because of the \(.why). "
      + "It keeps it while the session lasts; workspace_show says it again. "
      + "Switching is for the person: another workspace is another server."'
    plugin=$(jq -r '.version // empty' "$(dirname "$0")/../.claude-plugin/plugin.json" 2>/dev/null)
    binary=$(cairn --version 2>/dev/null | sed -n '1s/^cairn //p')
    [ -z "$plugin" ] || [ -z "$binary" ] || [ "$plugin" = "$binary" ] ||
      echo "cairn: the plugin of this session is $plugin, and cairn $binary: cairn plugin write writes the plugin of its version." ;;
  SessionEnd)
    rm -f "$heads"
    [ -z "$task" ] || { let_go; close_link; } ;;
esac
exit 0
