//! The menus and the palette: the actions offered, grouped by what they act on.

use cairn_core::catalog::{ACTIONS, Access, Action, offered};
pub use cairn_text::Lang;

/// The actions on one thing.
#[derive(Debug, Clone)]
pub struct Group {
    /// The thing: `task`, `objective`.
    pub thing: &'static str,
    /// What the group holds, in the person's language.
    pub title: String,
    /// Its actions, in the catalogue's order.
    pub actions: Vec<&'static Action>,
}

fn thing(a: &Action) -> &'static str {
    a.name.split_once('.').map_or(a.name, |(g, _)| g)
}

/// Every action offered, grouped by thing in the catalogue's order.
pub fn menu(shown: &[&str], series: bool, lang: Lang) -> Vec<Group> {
    let mut groups: Vec<Group> = vec![];
    for a in ACTIONS.iter().filter(|a| offered(a, shown, series)) {
        match groups.iter_mut().find(|g| g.thing == thing(a)) {
            Some(g) => g.actions.push(a),
            None => groups.push(Group {
                thing: thing(a),
                title: cairn_text::message_in(lang, &format!("group-{}", thing(a)), &[])
                    .unwrap_or_default(),
                actions: vec![a],
            }),
        }
    }
    groups
}

/// The actions on one thing that name it by its number, what loses work last.
pub fn menu_of(of: &str, shown: &[&str], series: bool) -> Vec<&'static Action> {
    let mut out: Vec<&'static Action> = ACTIONS
        .iter()
        .filter(|a| thing(a) == of && offered(a, shown, series))
        .filter(|a| a.args.iter().any(|x| x.name == "number" && x.positional))
        .collect();
    out.sort_by_key(|a| (a.access == Access::Full, a.name.ends_with(".delete")));
    out
}

/// The actions offered whose name or words hold every word asked, those named so first.
pub fn palette(query: &str, shown: &[&str], series: bool, lang: Lang) -> Vec<&'static Action> {
    let asked: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<(bool, &'static Action)> = ACTIONS
        .iter()
        .filter(|a| offered(a, shown, series))
        .filter_map(|a| {
            let name = a.name.replace('.', " ");
            let words =
                cairn_text::message_in(lang, &format!("{}-short", a.name.replace('.', "-")), &[])
                    .unwrap_or_default()
                    .to_lowercase();
            let all = |t: &str| asked.iter().all(|w| t.contains(w.as_str()));
            all(&format!("{name} {words}")).then_some((!all(&name), a))
        })
        .collect();
    found.sort_by_key(|(later, _)| *later);
    found.into_iter().map(|(_, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 3] = ["tasks", "objectives", "time"];

    #[test]
    fn the_menu_groups_what_is_offered_in_the_catalogue_s_order() {
        let groups = menu(&ALL, false, Lang::En);
        assert_eq!(groups[0].thing, "task");
        assert!(!groups[0].title.is_empty());
        assert!(groups.iter().all(|g| g.thing != "series"));
        assert!(
            menu(&["objectives"], false, Lang::En)
                .iter()
                .all(|g| g.thing != "task" && g.thing != "timesheet")
        );
        assert!(
            menu(&ALL, true, Lang::En)
                .iter()
                .any(|g| g.thing == "series")
        );
    }

    #[test]
    fn a_card_s_menu_names_one_task_and_puts_what_loses_work_last() {
        let names: Vec<&str> = menu_of("task", &ALL, false)
            .iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(names.first(), Some(&"task.show"));
        assert_eq!(names.last(), Some(&"task.delete"));
        assert!(!names.contains(&"task.new") && !names.contains(&"task.skip"));
    }

    #[test]
    fn the_palette_finds_an_action_by_its_words() {
        let found: Vec<&str> = palette("new task", &ALL, false, Lang::En)
            .iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(found.first(), Some(&"task.new"));
        assert!(palette("NOTHING AT ALL", &ALL, false, Lang::En).is_empty());
        assert!(palette("timesheet", &["tasks"], false, Lang::En).is_empty());
    }
}
