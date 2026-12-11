//! The tasks of the cairn workspace: `cargo xtask schemas [--check] [--file <path>]`,
//! `cargo xtask site --out <dir> --version <tag>`.

mod site;

use std::path::PathBuf;
use std::process::ExitCode;

#[allow(clippy::print_stderr)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect(); // nosemgrep: rust.lang.security.args.args
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    match args.first().map(String::as_str) {
        Some("schemas") => {}
        Some("site") => {
            let (Some(out), Some(version)) = (after("--out"), after("--version")) else {
                eprintln!("usage: cargo xtask site --out <dir> --version <tag>");
                return ExitCode::from(2);
            };
            return match site::make(&PathBuf::from(out), version) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("the site could not be made in {out}: {e}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {
            eprintln!(
                "usage: cargo xtask schemas [--check] [--file <path>] | site --out <dir> --version <tag>"
            );
            return ExitCode::from(2);
        }
    }
    let file = after("--file").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas/mcp-tools.json"),
        PathBuf::from,
    );
    let tools: Vec<_> = cairn_core::catalog::ACTIONS
        .iter()
        .map(cairn_mcp::tool)
        .collect();
    let pinned = serde_json::to_string_pretty(&tools).unwrap_or_default() + "\n";
    let done = match args.iter().any(|a| a == "--check") {
        true => std::fs::read_to_string(&file).is_ok_and(|s| s == pinned),
        false => std::fs::write(&file, &pinned).is_ok(),
    };
    if !done {
        eprintln!(
            "{} is not what the catalog declares: cargo xtask schemas writes it, and a change that breaks an agent says BREAKING CHANGE",
            file.display()
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
