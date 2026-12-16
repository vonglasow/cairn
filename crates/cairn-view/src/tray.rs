//! The item in the menu bar: the task in focus, for how long, and the current tasks to choose.

use serde_json::Value as J;

/// A task as the menu lists it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// How long it has been in focus; empty when not in focus or under a minute.
    pub up: String,
}

/// What the item shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tray {
    /// The tasks in focus.
    pub focused: Vec<Line>,
    /// When the first one was put in focus, as the node says it.
    pub since: String,
    /// The current tasks not in focus.
    pub current: Vec<Line>,
}

/// The item from what the node answers: the focus, the tasks in focus and the current tasks.
pub fn tray(focus: &J, focused: &J, current: &J) -> Tray {
    let sessions = focus["sessions"].as_array().cloned().unwrap_or_default();
    let up = |n: u64| {
        sessions
            .iter()
            .find(|s| s["task"].as_u64() == Some(n))
            .and_then(|s| s["up"].as_str())
            .unwrap_or_default()
            .to_string()
    };
    let lines = |j: &J| -> Vec<Line> {
        j["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| {
                let number = t["number"].as_u64()?;
                Some(Line {
                    number,
                    title: t["title"].as_str().unwrap_or_default().to_string(),
                    up: up(number),
                })
            })
            .collect()
    };
    let focused = lines(focused);
    let current = lines(current)
        .into_iter()
        .filter(|l| !focused.iter().any(|f| f.number == l.number))
        .collect();
    Tray {
        since: sessions
            .first()
            .and_then(|s| s["since"].as_str())
            .unwrap_or_default()
            .to_string(),
        focused,
        current,
    }
}

impl Tray {
    /// The words beside the icon: the first task in focus and its time; empty when none is.
    pub fn title(&self) -> String {
        match self.focused.first() {
            Some(l) if l.up.is_empty() => format!("#{}", l.number),
            Some(l) => format!("#{} · {}", l.number, l.up),
            None => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_item_says_the_task_in_focus_and_lists_the_current_ones() {
        let focus = json!({"in_focus": [480], "sessions": [{"task": 480, "since": "2026-12-15T20:29:00Z", "up": "1h12m"}]});
        let focused = json!({"tasks": [{"number": 480, "title": "Sync the notes"}]});
        let current = json!({"tasks": [
            {"number": 480, "title": "Sync the notes"},
            {"number": 588, "title": "Read the notes once"}
        ]});
        let t = tray(&focus, &focused, &current);
        assert_eq!(t.title(), "#480 · 1h12m");
        assert_eq!(t.since, "2026-12-15T20:29:00Z");
        assert_eq!(t.focused[0].title, "Sync the notes");
        assert_eq!(
            t.current.iter().map(|l| l.number).collect::<Vec<_>>(),
            [588]
        );
        let none = tray(
            &json!({"in_focus": [], "sessions": []}),
            &json!({"tasks": []}),
            &current,
        );
        assert_eq!(none.title(), "");
        assert_eq!(none.current.len(), 2);
        let fresh = json!({"in_focus": [480], "sessions": [{"task": 480, "since": "x", "up": ""}]});
        assert_eq!(tray(&fresh, &focused, &current).title(), "#480");
    }
}
