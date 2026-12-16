//! cairn, one binary: the command line, the node as `cairn node` and the window as `cairn gui`.

fn main() -> std::process::ExitCode {
    cairn_cli::run(&cairn_cli::Parts {
        gui: cairn_desktop::run,
        node: cairn_node::run::run,
        tray: cairn_desktop::tray::run,
        anchor: cairn_node::anchor::run,
    })
}
