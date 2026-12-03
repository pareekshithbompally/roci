# Rewrite — Phase 2: the native Mac app

The rules are in `docs/conventions.md` and `docs/handoff/phase-2.md`; they win any disagreement with this plan.
Branch: `rebuild/phase-2-macos`, cut from `main` at `83cb3a06`. Conventional Commits, one commit per step or more.
`legacy/web` says WHAT the app does, never HOW. `docs/parity.md` is the checklist for the whole phase. Nothing for iOS.

## Decisions (made at the start)

- **Identity values:** one source, `Cargo.toml` `[workspace.metadata.identity]`. `scripts/build-macos.sh` reads them
  and passes them to XcodeGen as `BUNDLE_ID` and `DISPLAY_NAME`; `macos/project.yml` names neither. At run time the
  app reads them from its own bundle (`CFBundleIdentifier`, `CFBundleDisplayName`). ADR 0019; conventions updated.
- **Platform seams:** Client declares Swift-native protocols for the Apple frameworks (`OnDeviceModel`,
  `SpeechRecognizer`, `PDFReader`, `CalendarStore`, `NotificationCenter…`); `macos/Platform` implements them and
  LocalClient adapts them to the Bindings callback interfaces. So `macos` never imports Bindings. ADR 0020.
- **Domain types:** hand-written in `Client/Models`, Swift-native (`Date` for `*_at`, enums for string codes),
  mapped from Bindings in `Client/Local`. Views see only these.
- **Logging:** the ffi exports `startLogging(logs:fileName:)` (api installs the tracing subscriber, as the cli does).
- **Errors:** `ClientError` carries the code as an enum (`ErrorCode`), the user-facing sentence and a `Recovery`
  (open a Settings pane, retry, none). Every sentence lives in Client, keyed on the code.
- **Minimum macOS:** 26.0, written once in `.cargo/config.toml` (ADR 0022). macOS 26 APIs (FoundationModels,
  SpeechAnalyzer, Liquid Glass) are used directly, with no availability checks.
- **UI tests:** the app launched with `--mock` runs on MockClient, so UI tests are deterministic.
- **Signing:** ad-hoc ("Sign to Run Locally") until Step 7.

## Step 1 — Plan
- [x] This file.
- [x] `docs/parity.md`: every screen, feature and setting of `legacy/web` (and `legacy/swift`) as rows
      `old feature | new location | status`.

## Step 2 — Skeleton
- [x] `app/Package.swift`: FFI (binary), Bindings, Client, UI, Features; test targets ClientTests, FeaturesTests.
- [x] `macos/project.yml` (XcodeGen, macOS 26+), app target + UI test target; `.xcodeproj` gitignored.
- [x] `macos/App`: entry, delegate, menu commands; the `mcp` argument calls `runMcpRelay` and nothing else.
- [x] ffi: `startLogging`; the app logs to `<appData>/logs/app.log`.
- [x] `scripts/build-xcframework.sh`: debug by default (incremental, shares `target/debug`), `--release` for shipping.
- [x] `scripts/build-macos.sh`: XCFramework, project, app. One command from a clean checkout.
- [x] swift-format config committed; `swift format lint -r app macos` clean.
- [x] ADR 0019 (identity), ADR 0020 (platform seams), ADR 0021 (iOS rows), ADR 0022 (macOS 26); conventions updated.

## Step 3 — Client
- [x] Domain types for every Bindings record the features read.
- [x] `protocol BackendClient`: every Backend method, async throws; `streamChat` → `AsyncThrowingStream<ChatEvent>`,
      `events()` → `AsyncStream<AppEvent>`.
- [x] `LocalClient`: wraps Backend, maps types and errors; `ClientError` with code, text and recovery.
- [x] `MockClient`: in-memory, scripted chat streams and events, for tests and previews.
- [x] Callback threading: adapters assert off main; `LocalClient` never calls the backend on the caller's thread
      (`CallbackThreadTests`, real backend).
- [ ] Tests: error mapping, type mapping, MockClient behavior.

## Step 4 — Platform (`macos/Platform/`)
- [ ] AppleIntelligence (FoundationModels), speech (SpeechAnalyzer), PDFKit reader, Calendar (EventKit),
      Notifications (UserNotifications), AppLauncher.
- [ ] MenuBar, Shortcuts, Spotlight, Notes, Permissions (mic, System Audio Recording, screen, calendar, speech,
      notifications), network monitor (`noteNetworkRestored`), App Intents and `roci://`-style links (scheme from
      identity), audio conversion to WAV. Port from `legacy/swift`.

## Step 5 — UI
- [ ] Theme (color, type, spacing, radius, motion) and components. Imports nothing else from this repo.

## Step 6 — Features (each `<Feature>View`, `<Feature>ViewModel`, `Components/`, tested on MockClient)
- [ ] Onboarding, Settings (general, providers and keys, models per job, MCP servers, coding agents, transcription,
      notifications, storage, usage).
- [ ] Chat: streaming, reasoning, tool calls, sources, model picker, attachments, title, follow-ups, approvals,
      MCP tool approval.
- [ ] Meetings and recording: list, detail, transcript, summary, notes, to-dos, reminders, live view, import,
      dictation, call offers, Hex.
- [ ] Knowledge, Library, Memories, Models.
- [ ] A feature shows only when `capabilities()` allows it. Tick `docs/parity.md` as rows land.

## Step 7 — Release and cleanup
- [ ] Signing (Team ID from the user), notarization, DMG, Sparkle updates, release CI.
- [ ] Delete `legacy/`. Dependabot alerts outside `legacy/` addressed.

## Done when
- [ ] `scripts/build-macos.sh` builds the app from a clean checkout.
- [ ] An existing user's database and settings open with no data loss.
- [ ] Every `docs/parity.md` row is done, or deferred with an ADR.
- [ ] Every ViewModel is tested against MockClient. UI tests cover sending a chat, recording a meeting, a search.
- [ ] `swift format lint` passes; no name breaks the conventions.
- [ ] Smooth at 120 Hz. No WKWebView anywhere (`grep -r WKWebView app macos` is empty).
- [ ] `docs/architecture.md` describes the Swift side.
