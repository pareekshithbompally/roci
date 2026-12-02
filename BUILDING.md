# Building

## What to install

- macOS 26 or later on Apple silicon.
- Xcode 27 (selected with `xcode-select`): the Swift runtime and the Apple frameworks the backend links.
- Rust through rustup. The repo pins its toolchain in `rust-toolchain.toml`; rustup installs it on the first build.
- CMake (`brew install cmake`): llama.cpp and transcribe.cpp build with it.

## The Rust backend

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
```

The first build compiles llama.cpp, transcribe.cpp and GraphQLite from `crates/core/vendor` and takes a few minutes.

Try it from the terminal with the developer CLI:

```sh
OPENAI_API_KEY=… cargo run -p roci-cli -- chat "What did we decide about the launch?"
cargo run -p roci-cli -- search "launch date"
cargo run -p roci-cli -- meetings list
```

The CLI prints the answer on stdout and tool calls on stderr; its logs go to `<data>/logs/cli.log`. `LLAMA_LOG=debug`
lets llama.cpp's and transcribe.cpp's own messages into that log; `--base-url` points `--model` at any OpenAI-compatible
server.

## Helpers

- `scripts/build-llama-server.sh` builds the `llama-server` binary the Mac app ships.
- `scripts/build-xcframework.sh` builds the backend as an XCFramework into `app/Sources/FFI` and writes its Swift
  bindings into `app/Sources/Bindings`.
- `scripts/security-scan.sh` runs gitleaks and Semgrep; the pre-commit hook in `.githooks` calls it.

## The Mac app

Phase 2. The previous app's Swift and web sources are in `legacy/` for reference only; they are not built.
