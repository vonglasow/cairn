//! The workspaces of this device: their names, folders, notes and projects.

use crate::places::Env;
use cairn_core::model::colour;
use cairn_core::refusal::{Reason, Refusal};
use std::fmt;
use std::path::{Path, PathBuf};
use toml_edit::{Array, DocumentMut, Item, Table, value};

/// The default name when the device names none.
pub const HOME: &str = "home";

const V1_STORE: &str = "cairn.db";

/// Why a workspace was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// `--workspace` named it.
    Flag,
    /// `CAIRN_WORKSPACE` named it.
    Environment,
    /// The current folder is in it or in a project linked to it.
    Project,
    /// A `.cairn.toml` in the current folder or above names it.
    File,
    /// The device names it the default.
    Default,
    /// Nothing named one.
    Home,
}

impl Why {
    /// The word a person reads.
    pub fn as_str(self) -> &'static str {
        match self {
            Why::Flag => "flag",
            Why::Environment => "environment",
            Why::Project => "project",
            Why::File => "project file",
            Why::Default => "default",
            Why::Home => "home",
        }
    }
}

/// A workspace this run uses: its folder, its notes, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Its name; none for a folder named by its path.
    pub name: Option<String>,
    /// The folder of its board.
    pub folder: PathBuf,
    /// The folder of its notes.
    pub notes: PathBuf,
    /// Why it was chosen.
    pub why: Why,
    /// The project file that named it.
    pub file: Option<PathBuf>,
    /// Kept on this device only: it does not sync.
    pub here: bool,
}

/// A workspace as a listing shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name.
    pub name: String,
    /// The folder of its board.
    pub folder: PathBuf,
    /// The folder of its notes.
    pub notes: PathBuf,
    /// Whether it is the default.
    pub default: bool,
    /// The colour it wears.
    pub colour: String,
    /// The project folders linked to it.
    pub projects: Vec<PathBuf>,
    /// Kept on this device only: it does not sync.
    pub here: bool,
}

/// The workspaces of this device, as `device.toml` keeps them.
#[derive(Debug, Clone)]
pub struct Registry {
    doc: DocumentMut,
}

fn refused(reason: Reason, detail: impl Into<String>) -> Refusal {
    Refusal::new(reason, detail)
}

impl fmt::Display for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.doc)
    }
}

impl Registry {
    /// The registry a file holds.
    pub fn parse(text: &str) -> Result<Registry, Refusal> {
        let doc: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| refused(Reason::ConfigNotToml, e.to_string()))?;
        Ok(Registry { doc })
    }

    fn ensure(&mut self) {
        if !self.doc.contains_key("workspaces") {
            self.doc["workspaces"] = Item::Table(Table::new());
        }
    }

    fn entries(&self) -> Vec<(String, &dyn toml_edit::TableLike)> {
        let Some(t) = self.doc.get("workspaces").and_then(Item::as_table_like) else {
            return vec![];
        };
        let mut out: Vec<(String, &dyn toml_edit::TableLike)> = t
            .iter()
            .filter_map(|(k, v)| Some((k.to_string(), v.as_table_like()?)))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn entry(&self, name: &str) -> Option<&dyn toml_edit::TableLike> {
        self.doc
            .get("workspaces")?
            .as_table_like()?
            .get(name)?
            .as_table_like()
    }

    fn default_name(&self) -> Option<String> {
        self.doc
            .get("workspaces")?
            .as_table_like()?
            .get("default")?
            .as_str()
            .map(String::from)
    }

    fn names(&self) -> String {
        let names: Vec<String> = self.entries().into_iter().map(|(n, _)| n).collect();
        names.join(", ")
    }

    pub(crate) fn folder_of(&self, name: &str, env: &Env) -> PathBuf {
        self.entry(name)
            .and_then(|t| t.get("folder")?.as_str())
            .map_or_else(
                || env.data.join("cairn").join("workspaces").join(name),
                PathBuf::from,
            )
    }

    fn notes_of(&self, name: &str, folder: &Path) -> PathBuf {
        self.entry(name)
            .and_then(|t| t.get("notes")?.as_str())
            .map_or_else(|| folder.join("notes"), PathBuf::from)
    }

    fn projects_of(&self, name: &str) -> Vec<PathBuf> {
        self.entry(name)
            .and_then(|t| t.get("projects")?.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn known(&self, name: &str) -> Result<(), Refusal> {
        match self.entry(name) {
            Some(_) => Ok(()),
            None => Err(refused(
                Reason::NoSuchWorkspace,
                format!("{name}; there are {}", self.names()),
            )),
        }
    }

    /// Adds a workspace; its folder is under the data folder unless named,
    /// its colour read off its name unless said.
    pub fn add(
        &mut self,
        name: &str,
        folder: Option<&str>,
        notes: Option<&str>,
        colour: Option<&str>,
    ) -> Result<(), Refusal> {
        let plain = !name.is_empty()
            && name != "default"
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !plain {
            return Err(refused(Reason::NotAWorkspaceName, name));
        }
        if self.entry(name).is_some() {
            return Err(refused(Reason::WorkspaceKnown, name));
        }
        let mut t = Table::new();
        if let Some(f) = folder {
            t["folder"] = value(f);
        }
        if let Some(n) = notes {
            t["notes"] = value(n);
        }
        if let Some(c) = colour {
            t["colour"] = value(colour::parse(c).ok_or_else(|| refused(Reason::NoSuchColour, c))?);
        }
        self.ensure();
        self.doc["workspaces"][name] = Item::Table(t);
        Ok(())
    }

    /// Keeps a workspace on this device only, or lets it sync again.
    pub fn keep_here(&mut self, name: &str, here: bool) {
        match (here, self.doc["workspaces"][name].as_table_like_mut()) {
            (true, _) => self.doc["workspaces"][name]["here"] = value(true),
            (false, Some(t)) => {
                t.remove("here");
            }
            (false, None) => {}
        }
    }

    fn here_of(&self, name: &str) -> bool {
        self.entry(name)
            .and_then(|t| t.get("here"))
            .and_then(Item::as_bool)
            .unwrap_or(false)
    }

    /// Names the folder a workspace keeps its notes in; none keeps them in its folder.
    pub fn notes(&mut self, name: &str, notes: Option<&str>) -> Result<(), Refusal> {
        self.known(name)?;
        let t = &mut self.doc["workspaces"][name];
        match (notes, t.as_table_like_mut()) {
            (Some(n), _) => t["notes"] = value(n),
            (None, Some(t)) => {
                t.remove("notes");
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// Makes a workspace the default.
    pub fn use_(&mut self, name: &str) -> Result<(), Refusal> {
        self.known(name)?;
        self.doc["workspaces"]["default"] = value(name);
        Ok(())
    }

    /// Links a project folder to a workspace.
    pub fn link(&mut self, name: &str, project: &str) -> Result<(), Refusal> {
        self.known(name)?;
        let item = &mut self.doc["workspaces"][name]["projects"];
        if item.is_none() {
            *item = value(Array::new());
        }
        if let Some(a) = item.as_array_mut()
            && !a.iter().any(|v| v.as_str() == Some(project))
        {
            a.push(project);
        }
        Ok(())
    }

    /// Leaves a workspace out of this device: never made again from the person document.
    pub fn leave(&mut self, id: &str, name: &str, folder: &Path) {
        self.doc["left"][id]["name"] = value(name);
        self.doc["left"][id]["folder"] = value(folder.display().to_string());
    }

    /// The workspaces this device leaves out: board id, name and folder.
    pub fn left(&self) -> Vec<(String, String, PathBuf)> {
        let Some(t) = self.doc.get("left").and_then(Item::as_table_like) else {
            return vec![];
        };
        t.iter()
            .map(|(id, e)| {
                let s = |k: &str| {
                    e.get(k)
                        .and_then(Item::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                (id.to_string(), s("name"), PathBuf::from(s("folder")))
            })
            .collect()
    }

    /// Takes back a workspace left out, by name: its board id and folder.
    pub fn take(&mut self, name: &str) -> Option<(String, PathBuf)> {
        let (id, _, folder) = self.left().into_iter().find(|l| l.1 == name)?;
        if let Some(t) = self.doc["left"].as_table_like_mut() {
            t.remove(&id);
        }
        Some((id, folder))
    }

    /// Forgets a workspace; its folder and notes stay as they are.
    pub fn forget(&mut self, name: &str) -> Result<(), Refusal> {
        self.known(name)?;
        if self.default_name().as_deref() == Some(name) {
            return Err(refused(Reason::RemovingTheDefault, name));
        }
        if let Some(t) = self.doc["workspaces"].as_table_like_mut() {
            t.remove(name);
        }
        Ok(())
    }

    /// Gives a workspace another name; its folder, notes and links stay, and so does the default.
    pub fn rename(&mut self, from: &str, to: &str, env: &Env) -> Result<(), Refusal> {
        let folder = self.folder_of(from, env).display().to_string();
        self.add(to, Some(&folder), None, None)?;
        let kept: Vec<(String, Item)> = self.doc["workspaces"][from]
            .as_table_like()
            .map(|t| {
                t.iter()
                    .filter(|(k, _)| *k != "folder")
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        for (k, v) in kept {
            self.doc["workspaces"][to][&k] = v;
        }
        if self.default_name().as_deref() == Some(from) {
            self.doc["workspaces"]["default"] = value(to);
        }
        self.remove(from);
        Ok(())
    }

    /// Takes a name out of the device file, the default included; its folder stays.
    pub fn remove(&mut self, name: &str) {
        if let Some(t) = self
            .doc
            .get_mut("workspaces")
            .and_then(Item::as_table_like_mut)
        {
            t.remove(name);
        }
    }

    /// The name this device gives the workspace in a folder, if any.
    pub fn name_of(&self, folder: &Path, env: &Env) -> Option<String> {
        self.list(env)
            .into_iter()
            .find(|l| l.folder == folder)
            .map(|l| l.name)
    }

    /// Every workspace, by name.
    pub fn list(&self, env: &Env) -> Vec<Listed> {
        let default = self.default_name();
        self.entries()
            .into_iter()
            .map(|(name, t)| {
                let folder = self.folder_of(&name, env);
                Listed {
                    notes: self.notes_of(&name, &folder),
                    default: default.as_deref() == Some(name.as_str()),
                    colour: t
                        .get("colour")
                        .and_then(Item::as_str)
                        .and_then(colour::parse)
                        .unwrap_or_else(|| colour::of(&name))
                        .to_string(),
                    projects: self.projects_of(&name),
                    here: self.here_of(&name),
                    folder,
                    name,
                }
            })
            .collect()
    }

    fn project(&self, cwd: &Path, env: &Env) -> Option<(usize, String)> {
        self.list(env)
            .into_iter()
            .filter_map(|w| {
                let depth = std::iter::once(&w.folder)
                    .chain(&w.projects)
                    .filter(|p| cwd.starts_with(p))
                    .map(|p| p.components().count())
                    .max()?;
                Some((depth, w.name))
            })
            .max()
    }

    /// The workspace this run uses: `--workspace`, then `CAIRN_WORKSPACE`,
    /// then the nearest of a linked project and a project file, then the default, then home.
    pub fn resolve(
        &self,
        flag: Option<&str>,
        env: &Env,
        cwd: &Path,
        exists: &dyn Fn(&Path) -> bool,
    ) -> Result<Workspace, Refusal> {
        let said = env.vars.get("CAIRN_WORKSPACE").filter(|e| !e.is_empty());
        let filed = match (flag, said) {
            (None, None) => project_file(cwd)?,
            _ => None,
        };
        let (said, why) = match (flag, said) {
            (Some(f), _) => (f.to_string(), Why::Flag),
            (None, Some(e)) => (e.clone(), Why::Environment),
            _ => match (self.project(cwd, env), &filed, self.default_name()) {
                (Some((d, p)), f, _) if f.as_ref().is_none_or(|f| d >= f.0) => (p, Why::Project),
                (_, Some((_, n, _)), _) => (n.clone(), Why::File),
                (_, None, Some(d)) => (d, Why::Default),
                (_, None, None) => (HOME.to_string(), Why::Home),
            },
        };
        let file = filed.filter(|_| why == Why::File).map(|f| f.2);
        let (name, folder) = if Path::new(&said).is_absolute() && why != Why::File {
            (None, PathBuf::from(&said))
        } else {
            if said != HOME || self.entry(HOME).is_some() {
                self.known(&said)?;
            }
            (Some(said.clone()), self.folder_of(&said, env))
        };
        if exists(&folder.join(V1_STORE)) {
            return Err(refused(Reason::V1Workspace, folder.display().to_string()));
        }
        let notes = match env.vars.get("CAIRN_NOTES").filter(|n| !n.is_empty()) {
            Some(n) => PathBuf::from(n),
            None => match &name {
                Some(n) => self.notes_of(n, &folder),
                None => folder.join("notes"),
            },
        };
        let here = name.as_deref().is_some_and(|n| self.here_of(n));
        Ok(Workspace {
            name,
            folder,
            notes,
            why,
            file,
            here,
        })
    }
}

/// The nearest `.cairn.toml` from `cwd` up that names a workspace: its depth, the name and the file.
fn project_file(cwd: &Path) -> Result<Option<(usize, String, PathBuf)>, Refusal> {
    for dir in cwd.ancestors() {
        let file = dir.join(".cairn.toml");
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| {
            refused(Reason::ConfigNotToml, format!("{}: {e}", file.display()))
        })?;
        if let Some(name) = doc.get("workspace").and_then(Item::as_str) {
            return Ok(Some((dir.components().count(), name.to_string(), file)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::Env;
    use cairn_core::refusal::Reason;
    use std::path::PathBuf;

    fn env(vars: &[(&str, &str)]) -> Env {
        Env {
            vars: vars
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            data: PathBuf::from("/data"),
        }
    }

    fn two() -> Registry {
        let mut r = Registry::parse("").unwrap();
        r.add("work", Some("/cairn/work"), None, None).unwrap();
        r.add("home", Some("/cairn/home"), Some("/vault"), None)
            .unwrap();
        r.use_("work").unwrap();
        r
    }

    fn pick(r: &Registry, flag: Option<&str>, vars: &[(&str, &str)], cwd: &str) -> (PathBuf, Why) {
        let w = r
            .resolve(flag, &env(vars), Path::new(cwd), &|_| false)
            .unwrap();
        (w.folder, w.why)
    }

    #[test]
    fn the_workspace_is_chosen_in_this_order() {
        let mut r = two();
        r.link("home", "/code/cairn").unwrap();
        let cases = [
            (None, vec![], "/", "/cairn/work", Why::Default),
            (None, vec![], "/code/cairn/src", "/cairn/home", Why::Project),
            (
                None,
                vec![],
                "/cairn/home/notes",
                "/cairn/home",
                Why::Project,
            ),
            (
                None,
                vec![("CAIRN_WORKSPACE", "work")],
                "/code/cairn",
                "/cairn/work",
                Why::Environment,
            ),
            (
                Some("home"),
                vec![("CAIRN_WORKSPACE", "work")],
                "/",
                "/cairn/home",
                Why::Flag,
            ),
            (Some("/loose"), vec![], "/", "/loose", Why::Flag),
        ];
        for (flag, vars, cwd, folder, why) in cases {
            assert_eq!(
                pick(&r, flag, &vars, cwd),
                (PathBuf::from(folder), why),
                "{flag:?} {vars:?} {cwd}"
            );
        }
        let empty = Registry::parse("").unwrap();
        assert_eq!(
            pick(&empty, None, &[], "/"),
            (PathBuf::from("/data/cairn/workspaces/home"), Why::Home)
        );
    }

    #[test]
    fn a_project_file_names_the_workspace_the_nearest_winning() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("proj");
        std::fs::create_dir_all(proj.join("src")).unwrap();
        let file = proj.join(".cairn.toml");
        std::fs::write(&file, "workspace = \"home\"\n").unwrap();
        let src = proj.join("src");
        let at = |r: &Registry| r.resolve(None, &env(&[]), &src, &|_| false);
        let w = at(&two()).unwrap();
        assert_eq!((w.folder, w.why), (PathBuf::from("/cairn/home"), Why::File));
        assert_eq!(w.file, Some(file.clone()));
        let mut r = two();
        r.link("work", &proj.display().to_string()).unwrap();
        assert_eq!(at(&r).unwrap().why, Why::Project);
        let mut r = two();
        r.link("work", &dir.path().display().to_string()).unwrap();
        assert_eq!(at(&r).unwrap().why, Why::File);
        let w = two()
            .resolve(Some("work"), &env(&[]), &src, &|_| false)
            .unwrap();
        assert_eq!((w.why, w.file), (Why::Flag, None));
        for (said, reason) in [
            ("workspace = \"play\"", Reason::NoSuchWorkspace),
            ("workspace = \"/cairn/work\"", Reason::NoSuchWorkspace),
            ("workspace = ", Reason::ConfigNotToml),
        ] {
            std::fs::write(&file, said).unwrap();
            assert_eq!(at(&two()).unwrap_err().reason, reason, "{said}");
        }
    }

    #[test]
    fn a_name_nobody_added_is_refused_with_the_names_there_are() {
        let r = two();
        let e = r
            .resolve(Some("play"), &env(&[]), Path::new("/"), &|_| false)
            .unwrap_err();
        assert_eq!(e.reason, Reason::NoSuchWorkspace);
        assert_eq!(e.detail, "play; there are home, work");
        assert!(
            r.resolve(Some("home"), &env(&[]), Path::new("/"), &|_| false)
                .is_ok()
        );
    }

    #[test]
    fn notes_follow_the_entry_then_the_environment() {
        let r = two();
        let w = r
            .resolve(Some("home"), &env(&[]), Path::new("/"), &|_| false)
            .unwrap();
        assert_eq!(w.notes, PathBuf::from("/vault"));
        let w = r
            .resolve(None, &env(&[]), Path::new("/"), &|_| false)
            .unwrap();
        assert_eq!(w.notes, PathBuf::from("/cairn/work/notes"));
        let w = r
            .resolve(
                None,
                &env(&[("CAIRN_NOTES", "/n")]),
                Path::new("/"),
                &|_| false,
            )
            .unwrap();
        assert_eq!(w.notes, PathBuf::from("/n"));
    }

    #[test]
    fn workspaces_are_added_listed_and_forgotten() {
        let mut r = two();
        let listed: Vec<(String, String, bool, String)> = r
            .list(&env(&[]))
            .into_iter()
            .map(|w| (w.name, w.folder.display().to_string(), w.default, w.colour))
            .collect();
        assert_eq!(
            listed,
            [
                ("home".into(), "/cairn/home".into(), false, "pink".into()),
                ("work".into(), "/cairn/work".into(), true, "green".into()),
            ]
        );
        assert_eq!(
            r.forget("work").unwrap_err().reason,
            Reason::RemovingTheDefault
        );
        r.forget("home").unwrap();
        assert_eq!(r.list(&env(&[])).len(), 1);
        assert_eq!(
            r.forget("home").unwrap_err().reason,
            Reason::NoSuchWorkspace
        );
        r.link("work", "/code/x").unwrap();
        r.link("work", "/code/x").unwrap();
        let text = r.to_string();
        assert!(text.contains("[workspaces.work]"), "{text}");
        let back = Registry::parse(&text).unwrap();
        assert_eq!(back.list(&env(&[])).len(), 1);
    }

    #[test]
    fn a_name_is_lowercase_and_given_once() {
        let mut r = two();
        let cases = [
            ("work", Reason::WorkspaceKnown),
            ("Play", Reason::NotAWorkspaceName),
            ("default", Reason::NotAWorkspaceName),
            ("a b", Reason::NotAWorkspaceName),
        ];
        for (name, reason) in cases {
            assert_eq!(
                r.add(name, None, None, None).unwrap_err().reason,
                reason,
                "{name}"
            );
        }
        assert_eq!(
            r.add("play", None, None, Some("grey")).unwrap_err().reason,
            Reason::NoSuchColour
        );
        r.add("play", None, None, Some("Teal")).unwrap();
        assert_eq!(r.list(&env(&[]))[1].colour, "teal");
        let w = r
            .resolve(Some("play"), &env(&[]), Path::new("/"), &|_| false)
            .unwrap();
        assert_eq!(w.folder, PathBuf::from("/data/cairn/workspaces/play"));
        assert_eq!(r.use_("none").unwrap_err().reason, Reason::NoSuchWorkspace);
        assert_eq!(
            r.link("none", "/x").unwrap_err().reason,
            Reason::NoSuchWorkspace
        );
        assert!(Registry::parse("[[").is_err());
    }

    #[test]
    fn a_folder_holding_a_v1_store_is_refused() {
        let r = two();
        let v1 = |p: &Path| p == Path::new("/project/.cairn/cairn.db");
        let e = r
            .resolve(Some("/project/.cairn"), &env(&[]), Path::new("/"), &v1)
            .unwrap_err();
        assert_eq!(e.reason, Reason::V1Workspace);
    }
}
