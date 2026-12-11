//! `cargo xtask site`: the site a person reads, made from `docs/` and the catalog.

use std::process::Command;

#[test]
fn the_site_holds_the_home_every_guide_and_every_command() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().to_str().unwrap();
    let made = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["site", "--out", out, "--version", "v0.16.0"])
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    let home = read("index.html");
    assert!(home.contains("cairn 0.16.0"));
    assert!(home.contains("plan-a-week.html"));
    for shot in [
        "tasks.png",
        "objectives.png",
        "agents.png",
        "logo.svg",
        "site.css",
    ] {
        assert!(dir.path().join(shot).exists(), "{shot}");
    }
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    for guide in std::fs::read_dir(docs).unwrap() {
        let name = guide.unwrap().file_name().into_string().unwrap();
        let page = name.replace(".md", ".html");
        assert!(dir.path().join(&page).exists(), "{page}");
    }
    let usage = read("usage.html");
    assert!(usage.contains("<h1"));
    assert!(!usage.contains(".md\""), "a link still names a .md file");
    let commands = read("commands.html");
    assert!(commands.contains("cairn task new"));
    assert!(commands.contains("--deadline"));
    assert!(commands.contains("task_new"));
    assert!(read("keys.html").contains("window.theme"));
}
