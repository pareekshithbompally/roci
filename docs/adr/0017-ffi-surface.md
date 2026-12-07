# 0017. What crosses the FFI, and how

Status: accepted, 2026-12-02. Amended 2026-12-05 (typed settings and provider data, below).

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

## Amended 2026-12-05
JSON text for settings and provider data let Swift decode a value into its own struct and write the whole JSON back,
dropping fields it didn't know and holding defaults Rust should own (`docs/investigations/settings-logic-boundary.md`).
Plan `docs/plans/settings-rebuild.md` (P4) replaces it:

- Settings values and provider data cross as typed UniFFI records and enums: each setting's typed value, provider rows
  for the screen, saved models and their overrides, the connection check, notification and integration settings.
- Changes cross as one typed change enum per area, sent to one call per area (`update_providers(ProviderChange)`,
  `update_general(GeneralChange)`, …). Actions that do more than change a field keep calls of their own
  (`test_provider`, `add_local_server`, `delete_all`, `clear_cache`, `restart_engine`).
- JSON text crosses only for: JSON the user writes (the MCP JSON sheets), tool schemas and arguments, and stored
  message data.
- `set_setting` (raw JSON) stays for the CLI only.

This replaces the second bullet of the Decision for settings values, a saved model's other fields and a provider's
settings fields; the Consequence "Swift parses the JSON strings it needs" now applies only to the three cases above.

## Amended 2026-12-08
A chat's messages cross typed, not as their stored JSON (`docs/plans/chat-flow.md`, Tranche 1). `roci_api::chat_parts`
is the one reader of the stored AI SDK parts (ADR 0015 storage unchanged): `get_chat` returns a `ChatThread` of
`ChatMessageView`s with typed `MessagePart`s, tool calls in their `ToolState`, and a typed `ToolResultMeta`. A reply's
stream sends the same shapes: `ToolCall` for a call starting or returning, and `Finished`, `Stopped` or `Failed` sent
only after the reply is saved, carrying the reply as `get_chat` will return it. `ChatStream` gives the question's and
the reply's ids up front. Stored message data no longer crosses as JSON text; tool arguments still do
(`ToolCallPart.input_json`).
