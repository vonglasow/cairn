//! The board document.

use crate::refusal::Refusal;
use loro::{
    ExportMode, Frontiers, LoroDoc, LoroMap, LoroMovableList, LoroTree, LoroValue, TreeID,
    ValueOrContainer,
};

/// The document a board's members share: tasks, links, objectives, labels,
/// series, views, settings, focus and numbers. A clone shares the document.
#[derive(Clone)]
pub struct Board {
    doc: LoroDoc,
}

type Result<T> = std::result::Result<T, Refusal>;

super::replica!(Board);

impl Board {
    /// An empty board, written by this peer.
    pub fn new(peer: u64) -> Result<Board> {
        let doc = LoroDoc::new();
        doc.set_peer_id(peer)?;
        doc.get_tree("objectives").enable_fractional_index(0);
        Ok(Board { doc })
    }

    /// The board as bytes, to keep.
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        Ok(self.doc.export(ExportMode::Snapshot)?)
    }

    /// A board kept as bytes, written on by this peer.
    pub fn load(bytes: &[u8], peer: u64) -> Result<Board> {
        let board = Board::new(peer)?;
        board.doc.import(bytes)?;
        Ok(board)
    }

    /// Where the board stands after every change made so far.
    pub fn stand(&self) -> Frontiers {
        self.doc.commit();
        self.doc.state_frontiers()
    }

    /// Plays the change from `from` to `to` backward, unless what it touched changed since; whether it was played.
    pub fn play_back(&self, from: &Frontiers, to: &Frontiers) -> Result<bool> {
        let now = self.stand();
        let back = self.doc.diff(to, from)?;
        let since = self.doc.diff(to, &now)?;
        let touched: Vec<_> = back.iter().map(|(c, _)| c.clone()).collect();
        if since.iter().any(|(c, _)| touched.contains(c)) {
            return Ok(false);
        }
        self.doc.apply_diff(back)?;
        self.doc.commit();
        Ok(true)
    }

    /// A copy to try changes on, apart from this board.
    pub fn fork(&self) -> Board {
        Board {
            doc: self.doc.fork(),
        }
    }

    /// Name, colour, format and id.
    pub fn meta(&self) -> LoroMap {
        self.doc.get_map("meta")
    }

    /// The id that names this board on every device, given once.
    pub fn id(&self, given: impl FnOnce() -> String) -> Result<String> {
        if let Some(id) = Board::str(&self.meta(), "id") {
            return Ok(id);
        }
        let id = given();
        self.meta().insert("id", id.as_str())?;
        Ok(id)
    }

    /// The task with this id, made when missing; made at once on two
    /// devices, it is one task.
    pub fn task(&self, id: &str) -> Result<LoroMap> {
        Ok(self.doc.get_map("tasks").ensure_mergeable_map(id)?)
    }

    /// The task with this id.
    pub fn find_task(&self, id: &str) -> Option<LoroMap> {
        match self.doc.get_map("tasks").get(id)? {
            ValueOrContainer::Container(loro::Container::Map(m)) => Some(m),
            _ => None,
        }
    }

    /// The ids of every task out of the trash.
    pub fn task_ids(&self) -> Vec<String> {
        self.ids_where(false)
    }

    /// The ids of the tasks in the trash.
    pub fn trashed_ids(&self) -> Vec<String> {
        self.ids_where(true)
    }

    fn ids_where(&self, trashed: bool) -> Vec<String> {
        self.doc
            .get_map("tasks")
            .keys()
            .map(|k| k.to_string())
            .filter(|id| {
                self.find_task(id)
                    .is_some_and(|m| (Board::int(&m, "trashed") > 0) == trashed)
            })
            .collect()
    }

    /// A text field of a map, as one string.
    pub fn text(&self, map: &LoroMap, key: &str) -> String {
        match map.get(key) {
            Some(ValueOrContainer::Container(loro::Container::Text(t))) => t.to_string(),
            _ => String::new(),
        }
    }

    /// Writes a text field so edits made at once merge.
    pub fn set_text(&self, map: &LoroMap, key: &str, value: &str) -> Result<()> {
        let t = map.ensure_mergeable_text(key)?;
        t.update(value, Default::default())
            .map_err(|e| Refusal::new(crate::refusal::Reason::StoreUnreadable, format!("{e:?}")))?;
        Ok(())
    }

    /// A string field.
    pub fn str(map: &LoroMap, key: &str) -> Option<String> {
        match map.get(key)? {
            ValueOrContainer::Value(LoroValue::String(s)) => Some(s.to_string()),
            _ => None,
        }
    }

    /// A whole-number field; missing is 0.
    pub fn int(map: &LoroMap, key: &str) -> i64 {
        match map.get(key) {
            Some(ValueOrContainer::Value(LoroValue::I64(n))) => n,
            _ => 0,
        }
    }

    /// Takes a task out of the board.
    pub fn drop_task(&self, id: &str) -> Result<()> {
        self.doc.get_map("tasks").delete(id)?;
        Ok(())
    }

    /// A true or false field; missing is false.
    pub fn bool(map: &LoroMap, key: &str) -> bool {
        matches!(
            map.get(key),
            Some(ValueOrContainer::Value(LoroValue::Bool(true)))
        )
    }

    fn set(map: &LoroMap, key: &str) -> Result<LoroMap> {
        Ok(map.ensure_mergeable_map(key)?)
    }

    /// Puts a member in a set of a map.
    pub fn add(map: &LoroMap, set: &str, member: &str) -> Result<()> {
        Board::set(map, set)?.insert(member, true)?;
        Ok(())
    }

    /// Takes a member out of a set of a map.
    pub fn remove(map: &LoroMap, set: &str, member: &str) -> Result<()> {
        Board::set(map, set)?.delete(member)?;
        Ok(())
    }

    /// The members of a set of a map, in order.
    pub fn members(map: &LoroMap, set: &str) -> Vec<String> {
        let Some(ValueOrContainer::Container(loro::Container::Map(m))) = map.get(set) else {
            return vec![];
        };
        let mut out: Vec<String> = m.keys().map(|k| k.to_string()).collect();
        out.sort();
        out
    }

    /// The steps of a task, in their order.
    pub fn steps(task: &LoroMap) -> Result<LoroMovableList> {
        Ok(task.ensure_mergeable_movable_list("steps")?)
    }

    /// Adds a step at the end of a task.
    pub fn push_step(task: &LoroMap, title: &str) -> Result<LoroMap> {
        let steps = Board::steps(task)?;
        let s = steps.insert_container(steps.len(), LoroMap::new())?;
        s.insert("title", title)?;
        s.insert("done", false)?;
        Ok(s)
    }

    /// The step at a place in a task.
    pub fn step(task: &LoroMap, at: usize) -> Option<LoroMap> {
        match Board::steps(task).ok()?.get(at)? {
            ValueOrContainer::Container(loro::Container::Map(m)) => Some(m),
            _ => None,
        }
    }

    fn link_key(a: &str, b: &str) -> String {
        if a < b {
            format!("{a}:{b}")
        } else {
            format!("{b}:{a}")
        }
    }

    /// Links two tasks.
    pub fn link(&self, a: &str, b: &str) -> Result<()> {
        self.doc
            .get_map("links")
            .insert(&Board::link_key(a, b), true)?;
        Ok(())
    }

    /// Unlinks two tasks.
    pub fn unlink(&self, a: &str, b: &str) -> Result<()> {
        self.doc.get_map("links").delete(&Board::link_key(a, b))?;
        Ok(())
    }

    /// Whether two tasks are linked.
    pub fn linked(&self, a: &str, b: &str) -> bool {
        self.doc
            .get_map("links")
            .get(&Board::link_key(a, b))
            .is_some()
    }

    /// The tasks linked to a task, in order.
    pub fn links_of(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .doc
            .get_map("links")
            .keys()
            .filter_map(|k| {
                let (a, b) = k.split_once(':')?;
                match (a == id, b == id) {
                    (true, _) => Some(b.to_string()),
                    (_, true) => Some(a.to_string()),
                    _ => None,
                }
            })
            .collect();
        out.sort();
        out
    }

    /// The objectives: their order, their parents and their data.
    pub fn objectives(&self) -> LoroTree {
        self.doc.get_tree("objectives")
    }

    /// The data of an objective.
    pub fn objective(&self, id: TreeID) -> Result<LoroMap> {
        Ok(self.objectives().get_meta(id)?)
    }

    /// Each label and its colour and scope.
    pub fn labels(&self) -> LoroMap {
        self.doc.get_map("labels")
    }

    /// Each series by its id.
    pub fn series(&self) -> LoroMap {
        self.doc.get_map("series")
    }

    /// The shared views, in their order.
    pub fn views(&self) -> LoroMovableList {
        self.doc.get_movable_list("views")
    }

    /// The board-level settings.
    pub fn settings(&self) -> LoroMap {
        self.doc.get_map("settings")
    }

    /// The tasks each person focuses on.
    pub fn focus(&self) -> LoroMap {
        self.doc.get_map("focus")
    }

    /// The tasks a person focuses on: each task id, and since when in ms.
    pub fn focus_of(&self, person: &str) -> Result<LoroMap> {
        Ok(self.focus().ensure_mergeable_map(person)?)
    }

    /// Each person who focuses on a task.
    pub fn focusing(&self) -> Vec<String> {
        self.focus().keys().map(|k| k.to_string()).collect()
    }

    /// The numbers each device was given and used.
    pub fn numbers(&self) -> LoroMap {
        self.doc.get_map("numbers")
    }

    /// The notes of the board: the hash of what each holds, by its path in the notes folder.
    pub fn notes(&self) -> crate::sync::Hashes {
        let m = self.doc.get_map("notes");
        m.keys()
            .filter_map(|k| Some((k.to_string(), Board::str(&m, &k)?)))
            .collect()
    }

    /// Puts a note in the board, with the hash of what it holds.
    pub fn hold_note(&self, path: &str, hash: &str) -> Result<()> {
        self.doc.get_map("notes").insert(path, hash)?;
        Ok(())
    }

    /// Takes a note out of the board.
    pub fn drop_note(&self, path: &str) -> Result<()> {
        self.doc.get_map("notes").delete(path)?;
        Ok(())
    }

    /// The paths of the text notes the board holds.
    pub fn note_texts(&self) -> Vec<String> {
        self.doc
            .get_map("texts")
            .keys()
            .map(|k| k.to_string())
            .collect()
    }

    /// What a text note holds, when the board holds it.
    pub fn note_text(&self, path: &str) -> Option<String> {
        match self.doc.get_map("texts").get(path)? {
            ValueOrContainer::Container(loro::Container::Text(t)) => Some(t.to_string()),
            _ => None,
        }
    }

    /// Writes a text note as edited from the board at `since`, so edits made apart merge; the board's stand after it.
    pub fn write_note_text(&self, path: &str, since: Option<&[u8]>, now: &str) -> Result<Vec<u8>> {
        let at = since.and_then(|b| Frontiers::decode(b).ok());
        let from = at
            .as_ref()
            .and_then(|f| Some((f, self.doc.frontiers_to_vv(f)?)));
        let edited = |doc: &LoroDoc| -> Result<()> {
            let t = doc.get_map("texts").ensure_mergeable_text(path)?;
            t.update(now, Default::default())
                .map_err(|e| Refusal::new(crate::refusal::Reason::StoreUnusable, e.to_string()))?;
            doc.commit();
            Ok(())
        };
        match from {
            Some((f, vv)) => {
                let fork = self.doc.fork_at(f)?;
                edited(&fork)?;
                self.doc.import(&fork.export(ExportMode::updates(&vv))?)?;
            }
            None => edited(&self.doc)?,
        }
        Ok(self.stand().encode())
    }

    /// Takes a text note out of the board.
    pub fn drop_note_text(&self, path: &str) -> Result<()> {
        self.doc.get_map("texts").delete(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Board, Board) {
        let a = Board::new(1).unwrap();
        a.task("01T").unwrap();
        let b = Board::new(2).unwrap();
        b.merge(&a).unwrap();
        (a, b)
    }

    #[test]
    fn a_text_note_edited_on_two_boards_apart_keeps_both_edits() {
        let (a, b) = pair();
        let base = a
            .write_note_text("n.md", None, "one\ntwo\nthree\n")
            .unwrap();
        b.merge(&a).unwrap();
        a.write_note_text("n.md", Some(&base), "ONE\ntwo\nthree\n")
            .unwrap();
        b.write_note_text("n.md", Some(&base), "one\ntwo\nTHREE\n")
            .unwrap();
        a.merge(&b).unwrap();
        b.merge(&a).unwrap();
        for x in [&a, &b] {
            assert_eq!(x.note_text("n.md").as_deref(), Some("ONE\ntwo\nTHREE\n"));
        }
        a.drop_note_text("n.md").unwrap();
        assert_eq!(a.note_texts(), Vec::<String>::new());
        assert_eq!(b.note_texts(), ["n.md"]);
    }

    #[test]
    fn two_boards_meet_through_what_each_lacks() {
        let (a, b) = pair();
        a.set_text(&task(&a), "title", "from a").unwrap();
        b.task("02T").unwrap();
        let (va, vb) = (a.version(), b.version());
        let (to_b, to_a) = (a.missing(&vb).unwrap(), b.missing(&va).unwrap());
        a.apply(&to_a).unwrap();
        b.apply(&to_b).unwrap();
        assert_eq!(a.version(), b.version());
        assert_eq!(b.text(&task(&b), "title"), "from a");
        assert!(a.find_task("02T").is_some());
        assert!(a.missing(b"not a version").is_err());
        assert!(a.apply(b"not an update").is_err());
    }

    fn task(b: &Board) -> LoroMap {
        b.find_task("01T").unwrap()
    }

    #[test]
    fn a_task_keeps_its_fields() {
        let a = Board::new(1).unwrap();
        let t = a.task("01T").unwrap();
        t.insert("title", "Write the spec").unwrap();
        t.insert("column", "todo").unwrap();
        a.set_text(&t, "description", "line one").unwrap();
        assert_eq!(Board::str(&t, "title").as_deref(), Some("Write the spec"));
        assert_eq!(a.text(&t, "description"), "line one");
        assert_eq!(a.task_ids(), ["01T"]);
        assert!(a.find_task("01X").is_none());
    }

    #[test]
    fn a_board_kept_as_bytes_comes_back_and_writes_on() {
        let (a, _) = pair();
        let b = Board::load(&a.snapshot().unwrap(), 3).unwrap();
        assert_eq!(b.task_ids(), ["01T"]);
        b.task("01U").unwrap();
        a.merge(&b).unwrap();
        assert_eq!(a.task_ids(), ["01T", "01U"]);
        assert!(Board::load(b"not a board", 4).is_err());
    }

    #[test]
    fn a_task_made_at_once_on_two_devices_is_one_task() {
        let a = Board::new(1).unwrap();
        let b = Board::new(2).unwrap();
        a.task("01T").unwrap().insert("title", "A").unwrap();
        b.task("01T").unwrap().insert("column", "done").unwrap();
        a.merge(&b).unwrap();
        assert_eq!(Board::str(&task(&a), "title").as_deref(), Some("A"));
        assert_eq!(Board::str(&task(&a), "column").as_deref(), Some("done"));
    }

    #[test]
    fn two_fields_changed_at_once_both_hold() {
        let (a, b) = pair();
        task(&a).insert("title", "A").unwrap();
        task(&b).insert("column", "done").unwrap();
        a.merge(&b).unwrap();
        b.merge(&a).unwrap();
        for board in [&a, &b] {
            let t = board.find_task("01T").unwrap();
            assert_eq!(Board::str(&t, "title").as_deref(), Some("A"));
            assert_eq!(Board::str(&t, "column").as_deref(), Some("done"));
        }
    }

    #[test]
    fn a_set_keeps_an_add_and_a_remove_made_at_once() {
        let (a, b) = pair();
        Board::add(&task(&a), "labels", "spec").unwrap();
        b.merge(&a).unwrap();
        Board::remove(&task(&b), "labels", "spec").unwrap();
        Board::add(&task(&a), "labels", "docs").unwrap();
        a.merge(&b).unwrap();
        b.merge(&a).unwrap();
        for board in [&a, &b] {
            let t = board.find_task("01T").unwrap();
            assert_eq!(Board::members(&t, "labels"), ["docs"]);
        }
    }

    #[test]
    fn two_first_labels_given_at_once_both_hold() {
        let (a, b) = pair();
        Board::add(&task(&a), "labels", "spec").unwrap();
        Board::add(&task(&b), "labels", "docs").unwrap();
        a.merge(&b).unwrap();
        assert_eq!(Board::members(&task(&a), "labels"), ["docs", "spec"]);
    }

    #[test]
    fn steps_moved_and_ticked_at_once_keep_both() {
        let (a, b) = pair();
        Board::push_step(&task(&a), "one").unwrap();
        Board::push_step(&task(&a), "two").unwrap();
        b.merge(&a).unwrap();
        Board::steps(&task(&a)).unwrap().mov(1, 0).unwrap();
        let s = Board::step(&task(&b), 0).unwrap();
        s.insert("done", true).unwrap();
        a.merge(&b).unwrap();
        b.merge(&a).unwrap();
        for board in [&a, &b] {
            let t = board.find_task("01T").unwrap();
            let got: Vec<(String, bool)> = (0..2)
                .map(|i| {
                    let s = Board::step(&t, i).unwrap();
                    (Board::str(&s, "title").unwrap(), Board::bool(&s, "done"))
                })
                .collect();
            assert_eq!(got, [("two".into(), false), ("one".into(), true)]);
        }
    }

    #[test]
    fn a_link_is_one_key_seen_from_both_sides() {
        let a = Board::new(1).unwrap();
        a.link("01B", "01A").unwrap();
        assert!(a.linked("01A", "01B"));
        assert!(a.linked("01B", "01A"));
        assert_eq!(a.links_of("01A"), ["01B"]);
        a.unlink("01A", "01B").unwrap();
        assert!(!a.linked("01B", "01A"));
    }

    #[test]
    fn objectives_move_under_a_parent() {
        let (a, b) = pair();
        let parent = a.objectives().create(None).unwrap();
        let child = a.objectives().create(None).unwrap();
        b.merge(&a).unwrap();
        b.objectives().mov(child, parent).unwrap();
        a.merge(&b).unwrap();
        assert_eq!(a.objectives().children(parent).unwrap(), [child]);
    }

    #[test]
    fn a_description_edited_at_once_keeps_both_edits() {
        let (a, b) = pair();
        a.set_text(&task(&a), "description", "middle").unwrap();
        b.merge(&a).unwrap();
        a.set_text(&task(&a), "description", "start middle")
            .unwrap();
        b.set_text(&task(&b), "description", "middle end").unwrap();
        a.merge(&b).unwrap();
        assert_eq!(
            a.text(&a.find_task("01T").unwrap(), "description"),
            "start middle end"
        );
    }

    #[test]
    fn labels_views_and_settings_have_their_place() {
        let a = Board::new(1).unwrap();
        a.labels().insert("spec", "blue").unwrap();
        a.views().push("mine").unwrap();
        a.settings().insert("pages.series", true).unwrap();
        a.meta().insert("name", "home").unwrap();
        let b = Board::new(2).unwrap();
        b.merge(&a).unwrap();
        assert_eq!(b.labels().len(), 1);
        assert_eq!(b.views().len(), 1);
        assert_eq!(Board::str(&b.meta(), "name").as_deref(), Some("home"));
        assert!(Board::bool(&b.settings(), "pages.series"));
    }
}
