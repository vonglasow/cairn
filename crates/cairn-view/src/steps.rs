//! A task's steps as its form holds them, one line each, `[x] ` or `[ ] ` before the title.

/// Whether a line is done, and its title.
pub fn read(line: &str) -> (bool, &str) {
    match line.split_at_checked(4) {
        Some(("[x] ", t)) => (true, t),
        Some(("[ ] ", t)) => (false, t),
        _ => (false, line),
    }
}

fn write(done: bool, title: &str) -> String {
    format!("[{}] {title}", if done { "x" } else { " " })
}

/// Ticks the steps taken; when every one of them is done already, unticks them.
pub fn ticked(lines: &[String], taken: &[usize]) -> Vec<String> {
    let all = taken
        .iter()
        .all(|t| lines.get(*t).is_some_and(|l| read(l).0));
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| match taken.contains(&i) {
            true => write(!all, read(l).1),
            false => l.clone(),
        })
        .collect()
}

/// The steps without those taken.
pub fn without(lines: &[String], taken: &[usize]) -> Vec<String> {
    lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !taken.contains(i))
        .map(|(_, l)| l.clone())
        .collect()
}

/// The steps taken moved together, in their order, before or after the step `onto`.
pub fn carried(lines: &[String], taken: &[usize], onto: usize, above: bool) -> Vec<String> {
    if taken.contains(&onto) {
        return lines.to_vec();
    }
    let mut moved: Vec<usize> = taken.to_vec();
    moved.sort_unstable();
    let group: Vec<String> = moved
        .iter()
        .filter_map(|i| lines.get(*i).cloned())
        .collect();
    let mut out = without(lines, &moved);
    let at = onto - moved.iter().filter(|i| **i < onto).count() + usize::from(!above);
    let at = at.min(out.len());
    out.splice(at..at, group);
    out
}

/// The step at `at` renamed, its tick kept; an empty title leaves it as it was.
pub fn renamed(lines: &[String], at: usize, title: &str) -> Vec<String> {
    let mut out = lines.to_vec();
    if let (Some(l), false) = (out.get_mut(at), title.trim().is_empty()) {
        *l = write(read(l).0, title.trim());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(said: &[&str]) -> Vec<String> {
        said.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn steps_taken_are_ticked_moved_renamed_and_taken_out_together() {
        let v = lines(&["[ ] Draft", "[x] Keep", "[ ] Review", "[ ] Ship"]);
        let cases: [(&str, Vec<String>, &[&str]); 9] = [
            (
                "ticks",
                ticked(&v, &[0, 1, 2]),
                &["[x] Draft", "[x] Keep", "[x] Review", "[ ] Ship"],
            ),
            (
                "unticks",
                ticked(&ticked(&v, &[0, 2]), &[0, 2]),
                &["[ ] Draft", "[x] Keep", "[ ] Review", "[ ] Ship"],
            ),
            (
                "takes out",
                without(&v, &[1, 3]),
                &["[ ] Draft", "[ ] Review"],
            ),
            (
                "below",
                carried(&v, &[0, 1], 3, false),
                &["[ ] Review", "[ ] Ship", "[ ] Draft", "[x] Keep"],
            ),
            (
                "above",
                carried(&v, &[3], 0, true),
                &["[ ] Ship", "[ ] Draft", "[x] Keep", "[ ] Review"],
            ),
            (
                "out of order",
                carried(&v, &[2, 0], 3, true),
                &["[x] Keep", "[ ] Draft", "[ ] Review", "[ ] Ship"],
            ),
            (
                "onto itself",
                carried(&v, &[1], 1, true),
                &["[ ] Draft", "[x] Keep", "[ ] Review", "[ ] Ship"],
            ),
            (
                "renamed",
                renamed(&v, 1, " Kept "),
                &["[ ] Draft", "[x] Kept", "[ ] Review", "[ ] Ship"],
            ),
            (
                "renamed empty",
                renamed(&v, 1, " "),
                &["[ ] Draft", "[x] Keep", "[ ] Review", "[ ] Ship"],
            ),
        ];
        for (what, got, want) in cases {
            assert_eq!(got, lines(want), "{what}");
        }
    }
}
