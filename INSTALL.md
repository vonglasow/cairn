# Installing cairn

Building cairn from a clone, on macOS, on Linux or on Windows. To install a
version, with Homebrew or from a release, read
[docs/download.md](docs/download.md).

## What it needs

- **Rust**, by [rustup](https://rustup.rs): `rust-toolchain.toml` names the
  toolchain, and rustup fetches it the first time.
- **On Linux, the libraries the window is built against.** On Debian or
  Ubuntu:

  ```sh
  sudo apt install libfontconfig1-dev libxkbcommon-dev
  ```

## Building it

```sh
git clone git@github.com:vonglasow/cairn.git
cd cairn
cargo build --release
target/release/cairn --version
```

Put `target/release/cairn` on your `PATH`. It is the one binary: the command
line, `cairn gui` and `cairn node`. A cairn built from source is no version:
`cairn upgrade` leaves it to being built again, and `cairn plugin write` gives
Claude Code the plugin it carries ([docs/claude-code.md](docs/claude-code.md)).

## Trying the window from the source

```sh
make run
```

`make run` builds cairn and opens the window on a board of its own, under
`target/dev`. It uses its own socket and keychain: the cairn you installed and
its board are not touched. `make clean` removes it.
