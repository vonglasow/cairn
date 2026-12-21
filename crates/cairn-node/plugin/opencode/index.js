// The OpenCode plugin of cairn: its skills, its MCP server, its session hook, and each session's state on the Agents page.
import { spawn } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

const ON = {
  "session.execution.started": ["working"],
  "permission.replied": ["working"],
  "form.replied": ["working"],
  "form.cancelled": ["working"],
  "permission.asked": ["waiting"],
  "form.created": ["waiting"],
  "session.execution.succeeded": ["idle", "Stop"],
  "session.execution.failed": ["idle"],
  "session.execution.interrupted": ["idle"],
  "session.deleted": ["done", "SessionEnd"],
  "session.inbox.enqueued": [undefined, "UserPromptSubmit"],
};

const run = (command, args, input) =>
  new Promise((done) => {
    let out = "";
    const child = spawn(command, args, { env: { ...process.env, CAIRN_AGENT: "opencode" } });
    child.on("error", () => done("")).on("close", () => done(out));
    child.stdout.on("data", (d) => (out += d));
    child.stdin.on("error", () => {});
    child.stdin.end(input && JSON.stringify(input));
  });

const answer = (out) => {
  try {
    return JSON.parse(out);
  } catch {
    return {};
  }
};

export default {
  id: "cairn",
  async setup(api) {
    await api.skill.transform((draft) => {
      for (const name of readdirSync(`${root}skills`)) {
        const path = `${root}skills/${name}/SKILL.md`;
        const [, head, content] = readFileSync(path, "utf8").match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/);
        draft.add({ id: name, name, description: head.match(/^description: (.*)$/m)[1], path, content });
      }
    });
    await api.mcp.transform((draft) =>
      draft.set("cairn", { type: "local", command: ["cairn", "mcp", "serve", "--access", "write"] }),
    );
    const seen = new Set();
    let over = false;
    let last = Promise.resolve();
    const then = (work) => (last = last.then(work).catch(() => {}));
    const report = (session, state) => then(() => run("cairn", ["agent", "report", session, state, "--agent", "opencode"]));
    const hook = (event, session, more) =>
      then(() =>
        run("bash", [`${root}hooks/cairn-session.sh`], {
          hook_event_name: event,
          session_id: session,
          cwd: api.location.directory,
          ...more,
        }),
      ).then((out) => {
        const told = answer(out);
        const text = told.reason ?? told.hookSpecificOutput?.additionalContext;
        if (text) return api.session.synthetic({ sessionID: session, text });
      });
    await api.tool.hook("execute.after", (call) => {
      if (/task_(un)?focus$/.test(call.tool))
        return hook("PostToolUse", call.sessionID, { tool_name: call.tool, tool_input: call.input });
    });
    await api.permission.hook("evaluate", async (asked) => {
      if (asked.effect !== "ask") return;
      const session = asked.sessionID;
      seen.add(session);
      report(session, "waiting");
      const request = {
        session_id: session,
        cwd: api.location.directory,
        hook_event_name: "PermissionRequest",
        tool_name: asked.action,
        tool_input: { resources: asked.resources.join(" ") },
      };
      const told = answer(await run("cairn", ["agent", "ask", "--request", "-"], request));
      const behavior = told.hookSpecificOutput?.decision?.behavior;
      if (!behavior) return;
      asked.effect = behavior;
      report(session, "working");
    });
    (async () => {
      for await (const event of api.event.subscribe({ types: Object.keys(ON) })) {
        if (over) break;
        const session = event.data?.sessionID ?? event.data?.form?.sessionID;
        if (!session || (event.data.item && event.data.item.type !== "user")) continue;
        const [state, said] = ON[event.type];
        if (event.type === "session.deleted") seen.delete(session);
        else seen.add(session);
        if (state) report(session, state);
        if (said) hook(said, session);
      }
    })().catch(() => {});
    return () => {
      over = true;
      seen.forEach((session) => {
        report(session, "done");
        hook("SessionEnd", session);
      });
      seen.clear();
      return last;
    };
  },
};
