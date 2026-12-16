//! The one filter syntax every list reads: key:value, -key:value, a|b, flags, words.

use crate::catalog::{self, ArgKind};
use crate::engine::{Request, Value};
use crate::refusal::{Reason, Refusal};

/// Arguments a filter never names: they shape the answer, not what it keeps.
const SHAPES: [&str; 6] = ["filter", "fields", "count", "limit", "offset", "view"];

/// Keys a filter says in place of the argument names.
const ALIASES: [(&str, &str); 2] = [("due", "deadline-before"), ("blocked-by", "blocker")];

/// The keys a filter of this action takes, as a person says them, each with whether it is a flag.
pub fn keys(action: &str) -> Vec<(&'static str, bool)> {
    let Some(a) = catalog::find(action) else {
        return vec![];
    };
    a.args
        .iter()
        .filter(|a| !SHAPES.contains(&a.name) && !a.positional)
        .filter(|a| {
            !a.name.starts_with("no-")
                && !matches!(a.name, "with-archived" | "itself" | "search" | "number")
        })
        .map(|a| {
            let said = ALIASES
                .iter()
                .find(|(_, n)| *n == a.name)
                .map_or(a.name, |(k, _)| *k);
            (said, a.kind == ArgKind::Bool)
        })
        .collect()
}

/// The pieces of an expression: each with whether it was quoted.
fn pieces(expr: &str) -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut it = expr.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() => {}
            '"' => out.push((it.by_ref().take_while(|c| *c != '"').collect(), true)),
            c => {
                let mut w = c.to_string();
                while let Some(n) = it.next_if(|n| !n.is_whitespace()) {
                    w.push(n);
                }
                out.push((w, false));
            }
        }
    }
    out
}

/// The request a filter names, its expression turned into the arguments of its list.
pub fn expand(r: &Request) -> Result<Request, Refusal> {
    let Some(Value::Text(expr)) = r.args.get("filter") else {
        return Ok(r.clone());
    };
    let action = catalog::find(&r.action)
        .ok_or_else(|| Refusal::new(Reason::FilterNotUnderstood, r.action.clone()))?;
    let known: Vec<&catalog::Arg> = action
        .args
        .iter()
        .filter(|a| !SHAPES.contains(&a.name) && !a.positional)
        .collect();
    let keys = keys(&r.action)
        .iter()
        .map(|(k, _)| *k)
        .collect::<Vec<_>>()
        .join(", ");
    let wrong = |said: &str| {
        Refusal::new(
            Reason::FilterNotUnderstood,
            format!("{said}; this list knows: {keys}"),
        )
    };
    let arg = |name: &str| {
        let name = ALIASES
            .iter()
            .find(|(k, _)| *k == name)
            .map_or(name, |(_, a)| *a);
        known.iter().find(|a| a.name == name).copied()
    };
    let mut out = r.clone();
    out.args.remove("filter");
    let mut words = vec![];
    let push = |out: &mut Request, name: &str, v: String| {
        if let Some(Value::List(l)) = out.args.get_mut(name) {
            l.push(v);
        } else {
            out.args.insert(name.into(), Value::List(vec![v]));
        }
    };
    for (piece, quoted) in pieces(expr) {
        if quoted {
            words.push(piece);
            continue;
        }
        let (not, body) = match piece.strip_prefix('-') {
            Some(b) if !b.is_empty() => (true, b),
            _ => (false, piece.as_str()),
        };
        if let Some(n) = body.strip_prefix('#').filter(|n| n.parse::<u64>().is_ok()) {
            if not || arg("number").is_none() {
                return Err(wrong(&piece));
            }
            push(&mut out, "number", n.to_string());
            continue;
        }
        match body.split_once(':') {
            Some((k, v)) => {
                let a = arg(k).ok_or_else(|| wrong(&piece))?;
                match (a.kind, not) {
                    (ArgKind::List, _) => {
                        let v = match v.strip_prefix('=') {
                            Some(itself) if a.name == "objective" && arg("itself").is_some() => {
                                out.args.insert("itself".into(), Value::Bool(true));
                                itself
                            }
                            _ => v,
                        };
                        push(
                            &mut out,
                            a.name,
                            if not { format!("-{v}") } else { v.into() },
                        );
                    }
                    (ArgKind::Bool, _) | (_, true) => return Err(wrong(&piece)),
                    _ => {
                        out.args.insert(a.name.into(), Value::Text(v.into()));
                    }
                }
            }
            None => match (arg(body), not) {
                (Some(a), false) if a.kind == ArgKind::Bool => {
                    out.args.insert(a.name.into(), Value::Bool(true));
                }
                (_, true) => match arg(&format!("no-{body}")) {
                    Some(a) if a.kind == ArgKind::Bool => {
                        out.args.insert(a.name.into(), Value::Bool(true));
                    }
                    _ => return Err(wrong(&piece)),
                },
                _ => words.push(piece.clone()),
            },
        }
    }
    if !words.is_empty() {
        let a = arg("search").ok_or_else(|| wrong(&words.join(" ")))?;
        let v = match a.kind {
            ArgKind::List => Value::List(words),
            _ => Value::Text(words.join(" ")),
        };
        out.args.insert(a.name.into(), v);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Request, Value};
    use crate::refusal::Reason;

    fn args(action: &str, expr: &str) -> Result<Vec<(String, Value)>, Reason> {
        expand(&Request::new(action).text("filter", expr))
            .map(|r| r.args.into_iter().collect())
            .map_err(|r| r.reason)
    }

    fn list(v: &[&str]) -> Value {
        Value::List(v.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn a_filter_becomes_the_arguments_its_list_takes() {
        let text = |s: &str| Value::Text(s.into());
        type Case<'a> = (&'a str, &'a str, Vec<(&'a str, Value)>);
        let cases: [Case; 8] = [
            ("task.list", "column:todo", vec![("column", text("todo"))]),
            (
                "task.list",
                "label:core -label:wip label:a|b",
                vec![("label", list(&["core", "-wip", "a|b"]))],
            ),
            (
                "task.list",
                "objective:=9 due:2026-12-18",
                vec![
                    ("deadline-before", text("2026-12-18")),
                    ("itself", Value::Bool(true)),
                    ("objective", list(&["9"])),
                ],
            ),
            (
                "task.list",
                "focus archived",
                vec![
                    ("archived", Value::Bool(true)),
                    ("focus", Value::Bool(true)),
                ],
            ),
            ("task.list", "-focus", vec![("no-focus", Value::Bool(true))]),
            (
                "task.list",
                r#"protocol "sync tests" #12 ref:ado:"#,
                vec![
                    ("number", list(&["12"])),
                    ("ref", text("ado:")),
                    ("search", list(&["protocol", "sync tests"])),
                ],
            ),
            (
                "objective.list",
                "state:open",
                vec![("state", text("open"))],
            ),
            ("task.list", "", vec![]),
        ];
        for (action, expr, want) in cases {
            let want: Vec<(String, Value)> =
                want.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            assert_eq!(args(action, expr), Ok(want), "{action} {expr}");
        }
        for (action, expr) in [
            ("task.list", "colour:red"),
            ("task.list", "-column:todo"),
            ("objective.list", "focus"),
            ("objective.list", "words"),
        ] {
            assert_eq!(
                args(action, expr),
                Err(Reason::FilterNotUnderstood),
                "{action} {expr}"
            );
        }
    }
}
