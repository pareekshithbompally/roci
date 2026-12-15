# Building

## What to install

- macOS 26 or later on Apple silicon.
- Xcode 27 (selected with `xcode-select`): the Swift runtime and the Apple frameworks the backend links.
- Rust through rustup. The repo pins its toolchain in `rust-toolchain.toml`; rustup installs it on the first build.
- CMake (`brew install cmake`): llama.cpp and transcribe.cpp build with it.
- XcodeGen and SwiftLint (`brew install xcodegen swiftlint`): the Mac app's project and its design checks.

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

```sh
scripts/build-macos.sh            # Debug app on the backend's debug build
scripts/build-macos.sh --release  # Release app on the backend's release build
open target/xcode/Build/Products/Debug/Roci.app
```

It builds the backend's XCFramework and bindings and llama-server, checks the design rules, generates
`macos/Mac.xcodeproj` from `macos/project.yml` and builds the app. With a Developer ID certificate in
the keychain it is signed with it, so it shares the installed app's macOS permissions; otherwise it is signed to run
locally and macOS asks again after each build. Releases: `docs/release.md`.
