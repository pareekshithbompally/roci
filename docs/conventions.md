# Conventions

Binding for all code. If code disagrees with this file, the code is wrong.
Changes only via an ADR in docs/adr/.

## Layout
crates/        Rust
  core/        storage, search, knowledge, meetings, recording, models
  ai/          LLM layer (Rig): providers, agent, tools, MCP
  api/         the one API the apps call (combines core + ai)
  ffi/         UniFFI exports of api. No logic.
  link/        a paired device's connection: keys, pairing, frames, host and client (ADR 0044)
  wire/        the types that cross to an app, in process or paired; `host` adds their conversions
  remote/      a paired device's typed calls, exported by UniFFI
  cli/         developer CLI over api
app/           Swift package: shared client, UI and features
  Sources/
    FFI/       binary target FFI: BackendFFI.xcframework (C module BackendFFI), built from crates/ffi (Mac) and
               crates/remote (iPhone) by scripts/build-xcframework.sh. Package.swift: .binaryTarget(name: "FFI",
               path: "Sources/FFI/BackendFFI.xcframework").
    Bindings/  target Bindings: UniFFI-generated: WireBindings.swift (the types, both systems), Bindings.swift
               (Mac), RemoteBindings.swift (iPhone). Never edited.
    Client/    BackendClient protocol, domain models, MockClient. macOS and iOS.
    BackendClients/ BackendClient over Bindings (ADR 0044). Mapping/: the types, shared.
               Callbacks/: Apple's speech model for the backend, shared.
               Local/: LocalClient, Mac only. Remote/: RemoteClient, iPhone only.
    UI/        theme and components. Imports nothing else from this repo.
    Features/  Chat/, Meetings/, Knowledge/, Library/, Memories/, Models/,
               Settings/, Onboarding/, Agenda/, People/, Shell/, Search/, Todos/, Calendar/, Dictations/ (ADR 0023)
  Tests/
macos/         Mac app shell (XcodeGen project.yml)
  App/         app entry, delegate, menu commands
  Platform/    MenuBar/, Shortcuts/, Notifications/, Calendar/, Notes/,
               Spotlight/, AppIntents/, AppleIntelligence/, Permissions/, Updates/
  Resources/   Info.plist, assets
ios/           iPhone app shell (XcodeGen project.yml): App/, Keyboard/, Widgets/, Shared/ (ADR 0030, 0046)
scripts/       build scripts, named verb-noun.sh
docs/          conventions.md, architecture.md, migration.md, parity.md, adr/

## The app name
Appears ONLY in identity fields:
- Cargo package names: roci-core, roci-ai, roci-api, roci-ffi, roci-cli
  (Rust imports therefore read roci_core::…, like OpenCode's @opencode/core)
- Bundle ID and display name: written once, in the root Cargo.toml [workspace.metadata.identity].
  scripts/build-macos.sh passes them to macos/project.yml as ${BUNDLE_ID} and ${DISPLAY_NAME}; the app
  reads them from its bundle at run time (ADR 0019).
Never in folders, Swift targets, types, functions, files or comments.
One exception: a chat tool's name string (`roci_knowledge`), which a model reads beside other apps' tools (ADR 0033).

## Tool names (ADR 0033)
1. A tool is named for the thing it works on: `roci_<thing>` for the app's own, `apple_<thing>` for Apple's apps.
2. The verb is the `action` argument, from one list: `find`, `read`, `create`, `update`, `delete`. A job none of them names has its own: `combine` (two cards into one), `run` (a routine, now).
3. A tool with one job has no `action`.
4. Approval is said in the description, never in the name.
5. `roci_knowledge` finds and reads across everything the user has in the app; the other tools change one kind.
6. `tool_search` is the one exception: it is about the tools themselves.
7. Only the name string carries the app's name. A tool's file and type are named for the thing alone.

## Dependency direction (enforced)
Rust:  cli, ffi → api → ai → core.  ffi → (link, wire);  remote → (link, wire, core).  link depends on none of
       ours, wire on core with `speech` and on core, ai and api with `host`. remote uses core for the device's own
       dictating alone (ADR 0046), never ai or api. Only ffi, wire and remote depend on uniffi.
Swift: macos → Features → (UI, Client);  macos → BackendClients;  BackendClients → (Client, Bindings → FFI).
       ios → Features → (UI, Client);  ios → BackendClients, whose Local/ builds for the Mac only.
Views use BackendClient only, never Bindings or FFI. macos never imports Bindings: it implements
Client's platform protocols, which BackendClients adapts (ADR 0020).

## Boundary names (fixed)
- Rust api::Backend: the API object. UniFFI exports it as Swift class Backend.
- Swift protocol BackendClient (in Client): what features use.
- Swift LocalClient: BackendClient, which wraps Backend in-process.
- Swift RemoteClient: BackendClient, over the paired computer (ADR 0044).

## crates/core modules (these names only)
store, search, knowledge, memories, sessions, meetings, recording,
transcription, speech, models, library, skills, routines, secrets, settings, integrations,
events, fetched, error

## crates/ai modules
providers (one file each: openai, anthropic, gemini, mistral, groq,
openai_compatible, llama_server, llama_local, apple_on_device; beside them
listing, media_client, media and audio),
agent (loop, step_guard, context_fit, citations, extras),
tools (one file each), mcp, structured, prompts

## Rust rules
- Edition 2024, rustfmt, clippy -D warnings, workspace [lints].
- foo.rs + foo/ (no mod.rs).
- Functions verb_noun: list_meetings, get_meeting, create_session,
  search_knowledge, start_recording, stream_chat.
  Banned: handle_, do_, process_, helper, util, manager, impl.
- IDs are newtypes (MeetingId, SessionId, …). Time is i64 Unix ms in *_at fields.
- One thiserror Error per crate. The API boundary uses ApiError { code, message }
  with stable snake_case codes.
- One Event enum in core::events, with past-tense variants (MeetingUpdated, IndexProgressed).
- serde rename_all = "snake_case". tokio only. No unwrap/expect outside tests.
- Unit tests in the same file; integration tests in crates/<name>/tests/.

## Platform
- Minimum macOS 26.0 (ADR 0022), written once in .cargo/config.toml [env]
  (MACOSX_DEPLOYMENT_TARGET); app/Package.swift says .macOS(.v26) and scripts/build-macos.sh
  checks it. Use macOS 26 APIs directly: no #available / @available for earlier systems.

## Swift rules
- Swift 6 strict concurrency, swift-format (committed config).
- One primary type per file; file name = type name.
- Suffixes: *View, *ViewModel (@Observable @MainActor), *Client. Domain types
  have no suffix (Meeting, Memory). Banned: Manager, Helper, Utils, Handler, Impl.
- Feature folder: <Feature>View.swift, <Feature>ViewModel.swift, Components/.
- No web views, but for the kit's one `SandboxedWebView`, which shows an artifact's page and nothing else (ADR 0035), and
  the iPhone keyboard's hidden microphone page (ADR 0047). No third-party UI frameworks.

## Comments
- One line. A doc comment says what a thing is or why it exists, in a single line (Rust `///` and `//`, Swift `///` and `//`).
- Needing more than a line means the name or the code should say it, or it belongs in docs/ (a plan, an ADR).
- Every comment in our code follows this; only vendored code keeps its own.

## Git
Branches: rebuild/phase-1-rust, rebuild/phase-2-macos. Conventional Commits.
