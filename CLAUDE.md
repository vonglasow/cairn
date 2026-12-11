# cairn

A personal objective and task manager: a command line, an MCP server and a
board in a window — three surfaces over one engine.

A Cargo workspace: the engine `cairn-core`, the node, the surfaces, one binary
`cairn`.

## Language

- **English** everywhere: code, commits, scenarios, docs.
- When using English, talk in ASD-STE100 Simplified Technical English. Use the
  ubiquitous language of the project: the glossary in `docs/`.

## Crates

- **A crate uses only the crates its `Cargo.toml` names.** The table in
  ARCHITECTURE.md is the law; `cargo deny` bans hold it.
- **`cairn-core` makes every decision and does no I/O**: no file, socket,
  clock or random. `Clock` and `IdSource` come in through `Context`.
- **`cairn-node` does the I/O.** Surfaces reach it through `cairn-ipc`, or
  in-process for `cairn-ffi`. A surface never uses `cairn-node`, `-net` or
  `-crypto`.
- **An action is declared once**, in `cairn-core/src/catalog/`. CLI, MCP,
  menus, forms and the reference are made from it.
- **A refusal is a `Refusal`** with a `Reason`. A reason never changes its
  string. `thiserror` in libraries; no `anyhow`.
- **Text a person reads is a Fluent id** in `cairn-text/locales/`. No user
  string in another crate.
- A crate is created by the task that needs it, not before.

## Code

- **No comment that says again what the code says.** A comment is one
  laconic line at most. A one-line `///` on each `pub` item. The reasons
  live in the commits and the decision register.
- **Every change of state goes through the engine, `cairn-core`.** A surface parses,
  calls `Ask`, and prints what the engine answers. It decides nothing.
- **Nothing exists twice.** Look for it before writing it.
- **The least code.** Write only what the task asks. Add nothing unasked.
- No dependency without a written reason.
- Edition 2024, the toolchain in `rust-toolchain.toml`, lints in the
  workspace `Cargo.toml`.
- No `unwrap`, `expect` or `panic!` outside tests. No `unsafe`.
- `pub` only what another crate uses.

## Tests

- **A change of behaviour starts as a failing test**, failing for the right
  reason. Then the least code that turns it green.
- **A refactoring changes no test's verdict**: the suite is green before and
  after.
- **Behaviour is tested once**, in `#[test]` tables in `cairn-core` or
  `cairn-view`. Each surface has one contract test, over a node in a
  temporary `CAIRN_WORKSPACE`.
- A scenario in `bdd/features/*.feature`, run by `cucumber` in `bdd/`, says
  what a person sees; it may be rewritten, what a person sees stays.
- Screens and text: `insta` snapshots. Convergence: `proptest`, a fixed seed
  in the hook.
- **No test waits on time.** Clocks and processes are injected.
- Coverage stays at or above its floors. No threshold is lowered to pass.

## Docs

- **`docs/` is for the person using cairn**: guides by task, a glossary, and
  a reference generated from the engine. Never why cairn is built so.
- **`docs/` and the site are written in ASD-STE100**: short sentences, one
  instruction each, lists and tables before paragraphs. Say what a feature
  does and how to use it; cut the rest.
- **The developer reads `ARCHITECTURE.md` and `DECISIONS.md`**, the register,
  one line per decision.
- A behaviour that changes changes both.
- **A feature added is documented on the site**, which is made from
  `docs/`: its guide or its section there, and a place on the home page when
  it is a reason to use cairn.

## Checks

`prek` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D
warnings`, `cargo deny check`, `cargo test --workspace`, `cargo llvm-cov`
(**90 % in all, 85 % per crate**) and `cargo xtask schemas`. CI runs the
same on macOS, Linux and Windows.

## Process

- **A task cairn worked on is held.** Put the task `current` and in focus
  before working on it. When committed, unfocus it and put it `done`. The
  cairn plugin has the rest.
- **One commit per task**, once it is done. Its message says why.
- **`prek` runs at every commit**; what it reports is fixed. Never
  `git commit --no-verify` or `-n`, never uninstall the hooks.
- **Merging into `main`, tagging and pushing are the user's.**

## Done

A box that cannot be ticked is said, with why, and the user is asked before
the commit.

- [ ] **Agreed** — what is built was agreed, and looked for first.
- [ ] **Tested** — a test was seen failing first, or, for a refactoring, the
      suite was green before and after.
- [ ] **Green** — `prek` and every suite pass; coverage is at its floors.
- [ ] **Exercised** — run against the built binary, refusals included.
- [ ] **Documented** — `docs/` says what cairn does, the site shows it, the
      developer docs say why.
