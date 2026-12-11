//! `cargo xtask schemas`: the pinned schemas are what the catalog declares.

use std::process::Command;

#[test]
fn the_pinned_schemas_are_the_catalogs_and_a_stale_file_is_refused() {
    let xtask = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .output()
            .unwrap()
    };
    assert!(xtask(&["schemas", "--check"]).status.success());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tools.json");
    std::fs::write(&file, "[]").unwrap();
    let file = file.to_str().unwrap();
    let stale = xtask(&["schemas", "--check", "--file", file]);
    assert_eq!(stale.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&stale.stderr).contains("cargo xtask schemas"));
    assert!(xtask(&["schemas", "--file", file]).status.success());
    assert!(
        xtask(&["schemas", "--check", "--file", file])
            .status
            .success()
    );
    assert_eq!(xtask(&["nothing"]).status.code(), Some(2));
}
