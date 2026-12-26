# 0001. Vendored C engines live inside crates/core

Status: accepted, 2026-12-02

## Context
The old app builds three C/C++ code bases: llama.cpp (chat, embeddings, voices), transcribe.cpp (speech-to-text, Silero VAD) and GraphQLite (Cypher on SQLite, used by knowledge and memories). The conventions name no folder for them, and only core uses them.

## Decision
- `crates/core/vendor/` holds `llama.cpp/`, `transcribe.cpp/`, `patches/`, `graphqlite/` and `llama-sys/`.
- `llama-sys` is a path dependency of core, renamed from `roci-llama-sys` to `llama-shim-sys` (the app name is only for the five listed packages). It is excluded from the workspace with the rest of `vendor/`: vendored code, not a sixth crate of ours.
- The transcribe.cpp `[patch.crates-io]` moves to the root `Cargo.toml`.
- GraphQLite is compiled by `crates/core/build.rs` against the SQLite header of `libsqlite3-sys`. Upgrading rusqlite means moving `libsqlite3-sys` with it.
- Silero VAD (`silero-vad-v6.2-F32.gguf`) moves to `crates/core/resources/`; the Mac app bundles it and passes its path in `Paths`.
- `scripts/build-llama-server.sh` builds the `llama-server` binary from `crates/core/vendor/llama.cpp`.

- llama.cpp and transcribe.cpp share one ggml, transcribe.cpp's, so they are updated together (2026-12-26). llama.cpp sets its version; each folder's `VENDOR.md` says what it holds.

## Consequences
The top-level layout stays as the conventions list it. Core's build is heavier; the other crates build only what core exports.
