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

It also has `dictate`, `eval` and `retrieval`. It keeps its own data folder, beside the app's; `--data <folder>` picks another.

The CLI prints the answer on stdout and tool calls on stderr; its logs go to `<data>/logs/cli.log`. `LLAMA_LOG=debug`
lets llama.cpp's and transcribe.cpp's own messages into that log; `--base-url` points `--model` at any OpenAI-compatible
server.

## Helpers

- `scripts/build-llama-server.sh` builds the `llama-server` binary the Mac app ships.
- `scripts/build-xcframework.sh` builds the backend as an XCFramework into `app/Sources/FFI` and writes its Swift
  bindings into `app/Sources/Bindings`. `--ios` builds the paired iPhone's side (`crates/remote`) for the phone and its
  simulator. The framework holds both while they were built from the same types; build both after changing `crates/wire`.
- `scripts/build-ios.sh` builds the iPhone app for the simulator into `target/ios`. Xcode 27 shows simulators in Device Hub.
  A Debug build takes `--mock` (sample data, no Mac needed); `--mock-away` with it is a Mac out of reach, `--mock-consent` asks about the AI companies,
  `--mock-tailscale` works away from home. Its UI tests (`ios/UITests`, scheme Phone) tap through every
  screen on that data and keep a picture of each. On an iPhone the app and its keyboard share an
  App Group, `group.<bundle id>`. Xcode doesn't register it: create it once on Apple's developer site, under Identifiers,
  and turn it on for the app's and the keyboard's App IDs.
- `scripts/check-bindings.sh` starts the backend through the Swift bindings and lists meetings: a quick check of the two together.
- `scripts/audit-design.sh` checks the design rules: `lint`, `previews`, `a11y`, or all three.
- `scripts/open-gallery.sh` opens every component preview.
- `scripts/check-voices.py` compares the OpenAI voices in the app with those OpenAI publishes, before a release.
- `scripts/write-notices.sh` writes `THIRD_PARTY_NOTICES.md` from the list About shows.
- `scripts/security-scan.sh` runs gitleaks and Semgrep (`brew install gitleaks semgrep`). The pre-commit hook calls it; turn
  the hook on once with `git config core.hooksPath .githooks`.

## The artifact runtime files

`crates/core/src/library/artifacts/runtime/` holds the files an artifact's page can load, built into the backend with
`include_bytes!`: `roci.css`, the app's own stylesheet (ours to edit; its accent follows `UI/Theme/Palette.swift`, and every colour
keeps 4.5:1 for text and 3:1 for lines and chart series in light and dark), and
three pinned libraries. `runtime.rs` beside them lists each with what it tells the model.

| File | From the npm package | File in the package |
|---|---|---|
| `react.js` | `react` 18.3.1 | `umd/react.production.min.js` |
| `react-dom.js` | `react-dom` 18.3.1 | `umd/react-dom.production.min.js` |
| `babel.js` | `@babel/standalone` 7.29.21 | `babel.min.js` |

To update one: download the package's tarball from the npm registry, check it against the registry's `dist.integrity`
hash, copy the file over the old one, and change its version in `runtime.rs`, here, and in ADR 0034.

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

A Debug app can run away from your own data:

```sh
APP=target/xcode/Build/Products/Debug/Roci.app/Contents/MacOS/Roci
$APP --mock                     # sample data, no backend
$APP --backend-temp /tmp/roci   # the real backend on a test folder
$APP --data /tmp/roci           # the app on another data folder
```

Release builds ignore these. What to test, and where, is in `docs/testing.md`.
