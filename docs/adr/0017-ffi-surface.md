# 0017. What crosses the FFI, and how

Status: accepted, 2026-12-02

## Context
`crates/ffi` exports `api::Backend` to Swift with UniFFI 0.33 (proc-macros, no UDL). The API's types come from core and ai, carry serde derives, id newtypes, `serde_json::Value`s, a tuple and `usize`s, none of which UniFFI exports as they are. UniFFI can export another crate's type (`#[uniffi::remote]`) only by restating it, and not with those fields.

## Decision
- ffi mirrors every type the API takes or returns as a UniFFI record or enum, with `From` conversions only: no logic. Ids cross as their strings; `usize` as `u64`; `(provider, choices)` as the record `ModelChoiceGroup`. Three notification types are renamed for Swift's flat namespace: `NotificationAction`, `NotificationCategory`, `NotificationResponse`.
- Open-ended JSON crosses as a JSON `String`: settings values, the MCP config and a server's entry, tool schemas and arguments, stored message data, a saved model's other fields, a provider's settings fields.
- Every `api::Backend` method is exported on the Swift class `Backend`, async where the API's is. `Backend::start` is its async constructor; the Apple frameworks (ADR 0002) are its optional arguments, foreign traits (`#[uniffi::export(foreign)]`) that thin adapters turn into the Rust traits.
- Failures cross as one UniFFI error, `ApiError.failed(code, message)`. The traits Swift implements throw `PlatformError`, `AppleModelError` or `AppleSpeechError`.
- `ChatStream` and `EventStream` are objects with `async next() -> T?` and `cancel()`.
- Async calls run on UniFFI's tokio support (`async_runtime = "tokio"`, the `tokio` feature), whose fallback runtime (async-compat) is made multi-threaded with its `multi-thread` feature, as the backend expects; sync methods enter the runtime the backend started on.
- Names that reach Swift don't carry the app's name: the UniFFI namespace is `backend`, the C module `BackendFFI`, the generated file `Bindings.swift`. UniFFI derives two things from the Cargo package name (an identity field) that can't be renamed: the C symbols' prefix and the generated Swift function `uniffiEnsure…Initialized`.

## Consequences
- A change to an API type needs its mirror changed too; the compiler catches a missing field or variant.
- Swift parses the JSON strings it needs; Rust never sees them as anything but text until the API does.
- `scripts/build-xcframework.sh` builds the XCFramework and regenerates the Swift from the built library.
