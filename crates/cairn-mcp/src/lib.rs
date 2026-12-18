//! The MCP server of cairn: JSON-RPC lines on standard input and output, each action a tool.

use cairn_core::catalog::{ACTIONS, Access, Action, Again, ArgKind};
use cairn_core::engine::{Request, Value};
use cairn_core::refusal::{Reason, Refusal};
use cairn_ipc::{Line, answer_of, ask_line};
use cairn_text::{Style, message, refusal, render};
use serde_json::{Value as J, json};
use std::io::{BufRead, Write};

/// What the server needs: how far the agent reaches, the board it serves, and the line to the node.
pub struct Server {
    /// How far the agent may reach.
    pub access: Access,
    /// The workspace named at start; none for the one the folder and environment say.
    pub workspace: Option<String>,
    /// Gives the line to the node.
    pub reach: Box<dyn Fn() -> Result<Line, Refusal>>,
}

/// The access a word names: read, write or full.
pub fn access(word: &str) -> Option<Access> {
    match word {
        "read" => Some(Access::Read),
        "write" => Some(Access::Write),
        "full" => Some(Access::Full),
        _ => None,
    }
}

/// The access asked, no further than the cap a word names, when it names one.
pub fn within(asked: Access, cap: Option<&str>) -> Access {
    cap.and_then(access).map_or(asked, |c| asked.min(c))
}

fn words(id: &str) -> String {
    message(id, &[]).unwrap_or_default()
}

fn offered(s: &Server, a: &Action) -> bool {
    a.access <= s.access && !a.person_only
}

/// The tool an action is: its name, what it does, what it takes, and what it costs.
pub fn tool(a: &Action) -> J {
    let id = a.name.replace('.', "-");
    let mut properties = serde_json::Map::new();
    for arg in a.offered() {
        let kind = match (arg.kind, arg.repeats) {
            (ArgKind::List, _) | (_, true) => json!({"type": "array", "items": {"type": "string"}}),
            (ArgKind::Bool, _) => json!({"type": "boolean"}),
            (ArgKind::Number, _) => json!({"type": "integer"}),
            _ => json!({"type": "string"}),
        };
        let mut p = kind;
        if let Some(o) = p.as_object_mut() {
            o.insert(
                "description".into(),
                json!(words(&format!("{id}--{}", arg.name))),
            );
            if !arg.one_of.is_empty() {
                o.insert("enum".into(), json!(arg.one_of));
            }
        }
        properties.insert(arg.name.into(), p);
    }
    let required: Vec<&str> = a.offered().filter(|x| x.required).map(|x| x.name).collect();
    json!({
        "name": a.tool(),
        "title": words(&format!("{id}-short")),
        "description": words(&format!("{id}-does")),
        "inputSchema": {"type": "object", "properties": properties, "required": required},
        "annotations": {
            "readOnlyHint": a.access == Access::Read,
            "destructiveHint": a.access == Access::Full,
            "idempotentHint": a.again == Again::NothingMore,
            "openWorldHint": false,
        },
    })
}

fn request(a: &Action, args: &J) -> Request {
    let mut r = Request::new(a.name);
    for (k, v) in args.as_object().into_iter().flatten() {
        let text = |v: &J| match v {
            J::String(s) => s.clone(),
            v => v.to_string(),
        };
        let value = match v {
            J::Bool(b) => Value::Bool(*b),
            J::Array(xs) => Value::List(xs.iter().map(text).collect()),
            J::Null => continue,
            v => Value::Text(text(v)),
        };
        r.args.insert(k.clone(), value);
    }
    r.confirmed = true;
    r
}

fn refused(r: &Refusal) -> J {
    json!({
        "isError": true,
        "content": [{"type": "text", "text": refusal(r, &Style::default())}],
        "_meta": {"cairn/refusal": {"reason": r.reason.as_str(), "kind": r.reason.kind().as_str(), "detail": r.detail}},
    })
}

fn call(s: &Server, params: &J) -> J {
    let name = params["name"].as_str().unwrap_or_default();
    let Some(a) = ACTIONS.iter().find(|a| a.tool() == name && offered(s, a)) else {
        return refused(&Refusal::new(Reason::NotUnderstood, name));
    };
    let asked = (s.reach)().and_then(|mut line| {
        let sent = ask_line(
            &request(a, &params["arguments"]),
            s.workspace.as_deref(),
            "agent",
        );
        let lost = |e: std::io::Error| Refusal::new(Reason::NodeUnreachable, e.to_string());
        answer_of(&line.ask(&sent).map_err(lost)?).map(|(_, body)| body)
    });
    match asked {
        Ok(body) => {
            let structured = if body.is_object() {
                body.clone()
            } else {
                json!({ "answer": body })
            };
            json!({"content": [{"type": "text", "text": render(&body, &Style::default())}], "structuredContent": structured})
        }
        Err(r) => refused(&r),
    }
}

/// The answer to one JSON-RPC message; none for a notification.
pub fn answer(s: &Server, msg: &J) -> Option<J> {
    let id = msg.get("id")?.clone();
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "cairn", "version": cairn_core::VERSION},
            "instructions": words("mcp-instructions"),
        }),
        "ping" => json!({}),
        "tools/list" => {
            json!({"tools": ACTIONS.iter().filter(|a| offered(s, a)).map(tool).collect::<Vec<_>>()})
        }
        "tools/call" => call(s, &msg["params"]),
        m => {
            return Some(
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {m}")}}),
            );
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Answers each line read until the input ends.
pub fn serve(s: &Server, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let said = match serde_json::from_str::<J>(&line) {
            Ok(msg) => answer(s, &msg),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}),
            ),
        };
        if let Some(said) = said {
            writeln!(output, "{said}")?;
            output.flush()?;
        }
    }
    Ok(())
}
