# Handoff: Phase 2, the native Mac app

Phase 1 left a Rust backend with one API, `Backend`, exported to Swift. Phase 2 builds the Mac app on it. Rules:
`docs/conventions.md`. How the backend works: `docs/architecture.md`. Decisions: `docs/adr/`.

## Build

| Step | Command | Result |
|---|---|---|
| Backend | `cargo build --workspace` | First build compiles llama.cpp, transcribe.cpp, GraphQLite (minutes). |
| XCFramework + bindings | `scripts/build-xcframework.sh` | `app/Sources/FFI/BackendFFI.xcframework` (aarch64-apple-darwin, `libBackendFFI.a`, C module `BackendFFI`) and `app/Sources/Bindings/Bindings.swift`. Both are generated and gitignored: run the script after any API change. |
| Smoke test | `scripts/check-bindings.sh` | Links the library into `app/Tests/BindingsSmoke` and starts `Backend` through the bindings. Its `swiftc` line lists the system frameworks the app target must link. |
| llama-server | `scripts/build-llama-server.sh` | The binary the app bundles; pass its path as `BackendConfig.llamaServer`. |

- Toolchain: Rust 1.100.1 (`rust-toolchain.toml`), full Xcode 27.2 selected.
- Swift runtime: ScreenCaptureKit's Swift bridge needs the OS's Swift runtime. The app gets it from the system. Any
  other binary needs the rpath `/usr/lib/swift`, which `.cargo/config.toml` sets for Rust binaries.
- Link with `-lc++` and the frameworks in `scripts/check-bindings.sh`.
- Logs: the backend logs through `tracing`; llama.cpp, ggml and transcribe.cpp are forwarded into it (targets `llama`,
  `transcribe`) at `warn` and above, `LLAMA_LOG=debug` for more. The app installs a subscriber writing to `paths.logs`, as
  the cli does; nothing goes to stderr.
- Bundle `crates/core/resources/silero-vad-v6.2-F32.gguf` and set `BackendConfig.resources` to its folder.

## Starting the backend

`Backend.start(config:appleOnDevice:appleSpeech:documentReader:calendar:notifier:)`, once per app run, then
`shutdown()` before quitting.

`BackendConfig` takes the identity values from `macos/project.yml` (ADR 0012). Existing users' data opens unchanged
only with exactly these:
- `appData`: `~/Library/Application Support/<bundle_id>`
- `database`: `<appData>/<display name lowercased>.db`
- `keychainService` / `keychainAccount`: `<display name> Safe Storage` / `<display name>`
- `appName`: the display name. The prompts and tool texts use it.
- `mcpCommand`: the app binary's path. Coding agents launch it with the argument `mcp`; when the app starts with `mcp`,
  call `runMcpRelay` and nothing else.
- `homeDir`, `hexDataDir` (`~/Library/Application Support`), `appVersion`, `logs`, `downloads`.

## The API as Swift sees it

Every method is on `Backend`, async where marked in Rust. Swift names are camelCase (`listItems`). All 124 methods are
exported; this is the map.

| Domain | Methods |
|---|---|
| Lifecycle | `start`, `shutdown`, `capabilities`, `subscribeEvents` |
| Chat | `streamChat` → `ChatStream` (`next`, `cancel`, `sessionId`), `answerApproval` |
| Sessions | `listItems`, `getItems`, `countItems`, `searchSessions`, `getChat`, `saveChat`, `renameChat`, `deleteChat` |
| Meetings | `getMeeting`, `listExistingMeetings`, `saveMeeting`, `renameMeeting`, `deleteMeeting`, `listCategories`, `listNotes`, `saveNote`, `deleteNote`, `listTodos`, `listMeetingTodos`, `getTodos`, `saveTodo`, `setTodoCompleted`, `deleteTodo`, `saveReminder`, `setReminderStatus`, `listDueReminders`, `runMeeting`, `summarizeMeeting`, `cancelMeeting` |
| Recording | `startRecording`, `stopRecording`, `pauseRecording`, `resumeRecording`, `getRecorderState`, `getLiveDraft`, `recoverMeetings`, `getPermissionState` |
| Transcription | `transcribeMeeting`, `startDictation`, `stopDictation`, `cancelDictation`, `listDictations`, `deleteDictation`, `listSpeechModels`, `getAppleSpeechStatus`, `requestAppleSpeechAccess` |
| Search | `searchMeetings`, `searchChats`, `searchDocuments`, `listRelatedSources`, `getIndexStats`, `listIndexStates`, `rebuildIndex` |
| Knowledge, memories | `findEntities`, `getEntity`, `getKnowledgeGraph`; `getMemoryGraph`, `saveMemory`, `deleteMemory`, `deleteAllMemories` |
| Library | `listAssets`, `countAssets`, `hasAsset`, `createAsset`, `keepAsset`, `deleteAsset`, `getDocumentPages` |
| Local models, usage, voices | `listLocalModels`, `startModelDownload`, `cancelModelDownload`, `deleteModel`, `getModelMemory`, `getFreeSpace`, `setModelDirectory`, `summarizeUsage`, `listSessionUsage`, `priceUnpricedUsage`, `listVoices`, `speakReply`, `renderSpeech`, `stopSpeech` |
| Providers, keys | `listProviders`, `saveProvider`, `deleteProvider`, `listProviderModels`, `listLocalServers`, `listModelChoices`, `getApiKey`, `setApiKey` |
| MCP | `readMcpConfig`, `saveMcpConfig`, `startMcpServer`, `stopMcpServer`, `listMcpServers`, `listMcpTools`, `trustMcpServer`, `cancelMcpToolCall`, `answerMcpApproval`, `noteNetworkRestored`, `getMcpHostStatus`, `listCodingAgents`, `registerCodingAgent`, `unregisterCodingAgent`; free function `runMcpRelay` |
| Settings, system | `listSettings`, `getSetting`, `setSetting` (values are JSON text), `getStorageUsage`, `purgeStorage`, `getNotificationStatus`, `requestNotificationPermission`, `answerNotification`, `listCalendarEvents`, `reportCalendarChanged`, `snoozeCalendarCall`, `setCallDetectionMuted`, `getHexStatus`, `listHexMeetings`, `getHexMeeting`, `setHexWatch` |

### ChatEvent (from `ChatStream.next()`, in order)

`textDelta(text)`, `reasoningDelta(text)`, `toolCallStarted(callId, toolName, inputJson)`,
`toolCallFinished(callId, toolName, content, isError, resultJson)`, `sourcesFound(sources)`, then exactly one of
`finished(sessionId, messageId, text, usage)` or `failed(error)`. `nil` after that.

### Events (from `subscribeEvents()`)

`ApiEvent` is `core(event)`, `lagged(missed)` (re-read what is on screen), `approvalRequested(request)` (show the
to-do or memory card, answer with `answerApproval`), `mcpApprovalRequested(request)` (the call waits for
`answerMcpApproval`: allow, allow always, deny) or `calendarChanged`.

Core events, each meaning "re-read this": `storeOpened`, `meetingUpdated`, `meetingDeleted`, `callDetected`,
`callOfferWithdrawn`, `chatSaved`, `chatDeleted`, `fileAdded`, `indexProgressed`, `sourceIndexed`, `indexRebuilt`,
`modelDownloadProgressed`, `modelDownloadFinished`, `modelLoadStarted`, `modelLoadChanged`, `modelFactsUpdated`,
`recordingStarted`, `recordingStopped`, `recordingPauseChanged`, `levelMeasured`, `levelFrameMeasured`,
`inputDeviceChanged`, `liveTextUpdated`, `transcriptionProgressed`, `speechChunkStarted`, `speechFinished`,
`hexMeetingFinished`, `hexWatchChanged`, `notificationAnswered`, `settingChanged`, `permissionsChanged`,
`mcpServerUpdated`, `mcpHostChanged`.

### ApiError codes (`ApiError.failed(code, message)`)

`message` is for logs. The UI keys its text and action on `code`; the app owns every sentence the user reads.

| Code | Meaning | What the UI does |
|---|---|---|
| `setup_required` | The user must set something up: choose a model, add an API key. | Say what's missing and link to the Settings pane. Not an error state. |
| `unauthorized` | The provider rejected the key. | Ask for a new key in Settings › Providers. |
| `network` | No connection or the provider is unreachable. | Offer Retry. |
| `provider` | The provider failed or refused (rate limit, bad request). | Show briefly, offer Retry. |
| `context_too_long` | The request didn't fit the model's window, earlier turns already dropped. | Suggest sending less or a bigger model. |
| `invalid_output` | The model's output didn't match its schema. | Offer Retry. |
| `tool_failed` | A tool failed. | Shown inside the tool's card; the reply goes on. |
| `mcp` | An MCP server failed or refused. | Show on the server's row in Settings › MCP. |
| `unavailable` | The feature can't run here (no Apple trait, no binary, wrong platform). | Hide or disable the feature; check `capabilities()` first. |
| `not_found` | The row is gone. | Remove it from the view. |
| `conflict`, `constraint`, `invalid_input` | The request was wrong. | A bug: log it, show a generic failure. |
| `checksum_mismatch` | A downloaded model was corrupt and was deleted. | Offer to download again. |
| `keychain` | The Keychain item couldn't be read or saved. | Ask the user to allow Keychain access, then retry. |
| `database`, `io`, `internal` | Something broke. | Generic failure, logged. |
| `cancelled` | The user stopped it. | Nothing. |

## Callback interfaces the app implements

Pass them to `Backend.start`; `nil` makes the feature report itself off in `capabilities()`.

| Swift protocol | Framework | What it does |
|---|---|---|
| `AppleOnDeviceModel` | FoundationModels | Availability, context size, generate (text or JSON schema), stream through a sink, cancel by request id. |
| `AppleSpeech` | SpeechAnalyzer | Status, access, language model download, file transcription, live start / feed (16 kHz mono f32) / finish / cancel. |
| `DocumentReader` | PDFKit | Text of each PDF page, for search. |
| `CalendarSource` | EventKit | Events in a range, for reminders and call detection; call `reportCalendarChanged` when EventKit changes. |
| `Notifier` | UserNotifications | Post, schedule and remove notifications; answers come back through `answerNotification`. |
| `AppLauncher` | AppKit | Opens the app when the MCP relay finds its socket down (for `runMcpRelay`). |

They throw `PlatformError`, `AppleModelError` or `AppleSpeechError`.

## Work the Mac app owns

From `docs/migration.md` (sources in `legacy/swift/`, kept for reference):

| Old | What to build |
|---|---|
| `plugins/*/swift/*.swift` | The callback interfaces above: LanguageModelBridge, SpeechBridge, DocumentReader, CalendarBridge, EventStore, RemindersBridge, NotificationsBridge. |
| `status-menu/StatusMenu.swift`, `menubar/` | The menu bar, from `getRecorderState`, events and `getMcpHostStatus`. |
| `core-spotlight/CoreSpotlightBridge.swift`, `meeting_spotlight/` | Spotlight indexing on `meetingUpdated` / `meetingDeleted` (ADR 0011). |
| `apple-notes/NotesBridge.swift` | Apple Notes export. |
| `meeting_reminders/mod.rs` | Reminder notifications from EventKit. |
| `native/RociIntents.swift`, `app_intents.rs`, `url_actions.rs` | App Intents and `roci://` links. |
| `shortcuts.rs` | Global shortcuts. |
| `updates.rs` | Update checks. |
| `network.rs` | Network monitor; call `noteNetworkRestored`. |
| `permissions/commands.rs`, `guide.rs`, `native/permission_guide.m` | The permission checklist and guide. |
| `native/alert.m`, `choice_menu.m`, `native_alert.rs`, `choice_menu.rs` | Native alerts and menus. |
| `app_icon.rs`, `screenshot.rs`, `open_native.rs`, `system_format.rs` | App icons, screenshots, opening panes and apps, locale formats. |
| `extensions/usage/format.ts` | Token and cost formatting. |
| `app/icons/`, `entitlements.plist`, `Info.plist` | Bundle resources and usage strings. |

Also the app's:
- **Permission prompts:** microphone, System Audio Recording, Screen Recording, calendar, speech, notifications. Core
  only reads permission state (`getPermissionState`).
- **Audio formats:** convert imported audio that isn't WAV to WAV before import; core decodes WAV
  only.
- **MCP tool approval:** a prompt on `mcpApprovalRequested`, answered with allow, allow always or deny.
- **Coding agents:** a Settings pane calling `registerCodingAgent` / `unregisterCodingAgent` only when the user asks.
  Show the returned backups and commands, and offer replace for an outdated entry.
- **Display text:** every sentence the user reads, keyed on error codes and event kinds; the backend sends codes, not
  sentences.
- **Call offers:** the "Record / Not now" notification on `callDetected`; `setCallDetectionMuted` from the
  Notifications setting.

## Known limits and deferred items

- **MCP Apps:** screens are deferred (ADR 0005); they need a sandboxed web view and their own ADR.
- **Release CI:** none. The Tauri workflow is in `legacy/ci/release.yml`; signing, notarization and DMG are Phase 2's.
- **Linking:** the bindings are linked and run by `scripts/check-bindings.sh`. They are not yet inside an Xcode app
  target or signed.
- **App name in the bindings:** the C symbol prefix and `uniffiEnsure…Initialized` carry the package name (ADR 0017).
- **Downloads:** stop when the app quits and resume on the next start (ADR 0008).
- **Not wired in `api`:**
  - Chat attachments.
  - Model Tuning for the in-process engine.
  - Reminders scheduled for to-dos committed from chat.
  - Live llama-server load progress.
  - Due-date normalising before a summary is saved.
  - The device's language as the spoken-language default (`en` is used).
- **iOS:** placeholder only (`ios/README.md`). iOS-only Rust is in place but never compiled in Phase 1.

## ADRs

| ADR | Decision |
|---|---|
| 0001 | The vendored engines (llama.cpp, transcribe.cpp, GraphQLite, the llama shim) live in `crates/core/vendor`. |
| 0002 | Apple frameworks reach the backend through traits the Mac app implements. |
| 0003 | macOS-only Rust (Core Audio, ScreenCaptureKit, IOKit) stays in core behind `cfg`. |
| 0004 | The app stays an MCP server, in `ai::mcp`, serving the tools directly. |
| 0005 | MCP Apps screens are deferred. |
| 0006 | Where the conventions name no module: to-dos in meetings, chats in sessions, usage in models, and so on. |
| 0007 | The ai crate's Error, and the codes the UI keys on, `setup_required` among them. |
| 0008 | Model downloads use reqwest, resume with HTTP Range and are checksum-verified. |
| 0009 | Core work that needs a model goes through traits ai implements. |
| 0010 | Local models run in-process and through llama-server. |
| 0011 | Spotlight, Apple Notes and the menu bar are the Mac app's, on events. |
| 0012 | Identity values (folders, database name, Keychain item) come from outside the code. |
| 0013 | The agent loop runs on rig-agent, with step_guard and context_fit as one hook. |
| 0014 | Deferred tools are hidden per turn; `tool_search` reveals them. |
| 0015 | JSON already stored in the database keeps its shape. |
| 0016 | Transcription is local and on-device only. |
| 0017 | What crosses the FFI, and how. |
| 0018 | The FFI's names: `BackendFFI.xcframework` is the binary target `FFI`; the generated Swift is the target `Bindings`. |
