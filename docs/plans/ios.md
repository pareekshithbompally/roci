# iOS — the paired iPhone app

Status: approved by the owner on 2026-12-10, with decisions D1–D4 as recommended. Product direction frozen on
2026-12-10.

**References, treated as first class (both MIT):**
- `anomalyco/opencode` for pairing and connection.
- `anomalyco/hex` (`ios/`) for dictation and the keyboard.

Where they solved something, we follow them instead of inventing. Anything adapted is credited in
`THIRD_PARTY_NOTICES.md`.

## Product (frozen)

- **One mode: paired with the Mac.**
  - The Mac runs the backend, models, transcription and the one database.
  - The iPhone keeps only its pairing and a display cache. No standalone mode, no iCloud sync.
- **Chat and Dictations, nothing else.**
  - Screens: sidebar (chats + Dictations) · chat · dictations · minimal settings (paired Mac, unpair, keyboard setup,
    about).
  - A chat from the iPhone runs on the Mac, so it still uses meetings, knowledge, embeddings, memories and tools.
- **No duplicates:** to-dos and events reach the iPhone through Reminders and Calendar (the Mac syncs to them; iCloud
  carries them). The app never shows them.
- **Dictation through the Mac:** iPhone audio → the Mac's speech model → text, saved in the Mac's database.
  - In the app.
  - In a system keyboard, in any app (first release). The keyboard is dictation-first; letter keys are a plain
    fallback.
- **Later, not this plan:** an on-device speech model.

## Decisions (approved)

- **D1:** Wi-Fi, plus Tailscale for away from home. No relay of our own.
- **D2:** a read-only Markdown view for chat replies on iPhone. The Mac's editor engine stays Mac-only.
- **D3:** `RemoteClient` hand-writes the calls the iPhone uses (about 25). The rest throw `.unsupported`.
- **D4:** TestFlight first. Needs a paid Apple Developer account (iPhone, keyboard, App Group).

## Quality bar

Apple-native, elegant, very fast and smooth.

- **Native:** SwiftUI and system components only (`NavigationSplitView`, `List`, sheets, Liquid Glass bars, haptics,
  Dynamic Type, dark mode), with the Mac's design tokens.
- **Instant:** every screen opens from a display cache, then refreshes. No spinner on open. Sends are optimistic.
- **Smooth:** replies stream with the Mac's reveal (`InlineMarkdown`). Rows have stable identity. Nothing waits on
  the network to scroll or type.
- **Measured targets** (real iPhone, release build, same Wi-Fi as the Mac):

  | What | Target |
  |---|---|
  | Launch to chats list | < 400 ms |
  | Open a cached chat | < 100 ms |
  | Send to first reply token | the Mac's own time + < 50 ms |
  | Keyboard mic key to recording | < 300 ms |
  | 10 s of speech to text | < 1 s |

## Architecture

```
iPhone app ─┐                                Mac app (while it runs)
Keyboard ───┤ RemoteClient ══ WebSocket ══▶ PairingServer ─▶ LocalClient ─▶ Rust backend ─▶ one SQLite DB
            └─ shared: App Group (token, Mac address, pending text)
```

### Pairing (opencode's `pair.ts` and `pairing.ts`)

1. The Mac's Settings › iPhone shows a QR code holding `{code, urls, name}`.
   - `code` is single-use and expires after 5 minutes.
   - `urls` holds every address the iPhone could reach the Mac at: the local network and Tailscale, never loopback.
2. The iPhone tries all addresses at once and redeems the code for a long-lived token.
   - Answers: a `401` means the code was spent or expired; no answer means unreachable.
   - It keeps the first address if that one answers within 1 s (opencode's `preferFirst`).
3. The token lives in the Keychain, in an access group shared with the keyboard. The Mac lists paired iPhones, each
   with Remove.
4. Bonjour advertises the Mac on the local network, so a changed IP is found again without re-pairing.

### Connection

- **Transport:** Network.framework, with no third-party packages (probe 1a).
  - The established API: `NWListener` / `NWConnection` with `NWProtocolWebSocket` over `NWProtocolTLS` over TCP.
    The iOS 26 `NetworkListener`/`TLS` API can't set a pre-shared key.
  - **TLS with pre-shared keys** (`sec_protocol_options_add_pre_shared_key`), each key derived with HKDF-SHA256:
    - from the pairing code, under identity `pair`;
    - from each device's token, under the device's id.
    Apple negotiates TLS 1.2 `TLS_PSK_WITH_AES_128_GCM_SHA256` (`0xa8`). That has no forward secrecy, which is
    accepted for the local network and Tailscale.
  - The listener's keys are fixed when it starts. Showing a new QR code or removing a device restarts it, which takes
    milliseconds.
  - Endpoints: the Bonjour service, or `wss://host:port/` URLs. A bare host:port aborts the WebSocket handshake.
- **One socket, JSON frames:**
  - `call {id, method, args}` → `result {id, value}` or `error {id, ClientError}`
  - `stream {id, event}`, `end {id}` and `cancel {id}` for the three streams (`events`, `dictationLevels`,
    `streamChat`)
  - binary frames for audio and files
- **Health (opencode's `health-machine`):** a check every 10 s, plus at once on a network change (`NWPathMonitor`)
  and on return to the foreground. Reconnects with short backoff.
- **Reconnect (opencode's `connection.ts`):** on the handshake after a drop, mark everything stale and reload what's
  on screen. Nothing resumes mid-stream.
  - A reply still running on the Mac keeps running and is saved there.
  - `chatSaved` then brings it to the iPhone.
  - `dictationSaved` / `chatDeleted` / `dictationDeleted` keep the lists fresh.
- **Offline:** a quiet "Mac not reachable" line under the title, never a modal. Cached screens stay readable. A send
  that fails shows Retry on the message. There is no background queue.

### Code layout

- `Client`: protocol, models, mock. Builds on both platforms.
- `LocalClient`: today's `Client/Local`, plus `Bindings`. Mac only.
- **`Pairing`** (new target, both platforms):
  - the wire frames
  - `PairingServer`, generic over any `BackendClient`, so tests run it over `MockClient`
  - `RemoteClient: BackendClient`
  - pairing codes and tokens
  The Mac runs `PairingServer(LocalClient)`; the iPhone and keyboard use `RemoteClient`.
- `UI`, `Features`: shared. The iPhone uses Chat and Dictations.
- `ios/` (XcodeGen like `macos/`): `App/` (shell, pairing screen, settings, iPhone layouts) and `Keyboard/` (the
  extension).
- Rust: one new API call, `dictate_audio(path) -> Dictation`. It transcribes with the dictation model, saves the
  dictation and emits `dictationSaved`. The Mac's `startDictation` records the Mac's own mic, so it can't be reused.

### Dictation and the keyboard (Hex's `ios/`)

- **In the app:** `AVAudioEngine` records 16 kHz mono. Audio streams to the Mac while recording, and the text shows
  when the Mac answers.
- **In the keyboard (Hex's `KeyboardWebCapture` and `KeyboardLocalDictation`):**
  - A keyboard can't use `AVAudioEngine`. A hidden `WKWebView` records with `getUserMedia`, and the PCM goes to the
    Mac over `RemoteClient`.
  - `textDocumentProxy.insertText` inserts the result. The user never leaves their app.
- **Fallback (Hex's `ContainingAppOpener` and `DictationController+Handoff`):** when in-keyboard capture isn't
  available,
  1. the keyboard opens the app through the responder chain;
  2. the app records with a warm background audio session (`UIBackgroundModes: audio`);
  3. the text goes into the App Group;
  4. the keyboard inserts it when it reappears, with a "swipe back" hint.
- **Setup (Hex's `Info.plist` and onboarding):**
  - Keyboard `RequestsOpenAccess = YES`.
  - The app owns the mic prompt; keyboards can't show it.
  - Onboarding steps: add keyboard → Allow Full Access → mic.
- **Accepted risk:** both keyboard paths rely on behaviour Apple doesn't document for keyboards. Hex and Wispr Flow
  ship them; an iOS update can break them. TestFlight first (D4).

## What the spike found (2026-12-10, on a copy, iOS 27.2 SDK)

| Layer | Result |
|---|---|
| `Client` | Compiles for iOS after one fix: `homeDirectoryForCurrentUser` (2 uses). |
| `UI` | 28 files touch AppKit, QuickLookUI or the Markdown engine. With them aside, 81 of the 84 remaining errors are "cannot find `Palette`/`Typography`/`Glyph`/`LogoTile`". The theme is the bottleneck. |
| `swift-markdown-engine` | AppKit-only. Mac-only target condition (D2). |
| Rust backend for `aarch64-apple-ios` | Compiles, 0 errors (for the later on-device model). |

### UI files to make dual-platform

Each file keeps its API: an `#if os(macOS)` branch, or the SwiftUI-only version on iPhone.

| Group | Files | iPhone version |
|---|---|---|
| Theme (first) | `Palette`, `Typography`, `Appearance`, `LogoTint` | `UIColor`, `UIFont` |
| Images | `Glyph`, `ImageTile`, `Thumbnails`, `MathRenderer`, `MenuImage`, `MenuOption`, `LogoTile` | `UIImage` |
| Copy | `Clipboard`, `CopyButton`, `CodeBlockView` | `UIPasteboard` |
| Menus and anchors | `UpwardMenu`, `AnchoredView`, `ViewAnchor`, `FileMenuItems` | `Menu`, `.popover` |
| Search, floating action | `SearchField`, `FloatingAction` | `.searchable`, SwiftUI |
| Chat Markdown (read) | `InlineMarkdown`, `MarkdownReader`, `MarkdownTableView`, `CodeHighlighter` | Read-only, without the engine (D2) |
| Mac only | `NotesEditor`, `MarkdownCommand`, `MarkdownEditorStyle`, `DocumentView` | Not compiled on iOS |

## Phases

One phase at a time. Each ends green and committed by path. Every screen gets a spec + mock and the owner's approval
before it's built.

### Phase 0 — Decision record
- ADR 0030: the paired iPhone app.
  - One mode; the Swift `Pairing` target; Network.framework.
  - Supersedes ADR 0021's "no iPhone layouts" and the reserved `crates/server` / `RemoteClient over crates/server`.
- Update `docs/conventions.md` (layout, dependency rules) and `ios/README.md`.
- **Exit:** docs committed.

### Phase 1 — Probes (throwaway, `tmp/probes/`, never shipped)
- **1a, transport:** Mac `NetworkListener` (WebSocket + TLS-PSK + Bonjour) ↔ iOS Simulator client. One call, one
  stream, a pairing code redeemed. Decides PSK or the fallback.
- **1b, keyboard capture:** on the owner's iPhone, a bare keyboard extension.
  - `getUserMedia` in a hidden `WKWebView`.
  - PCM to a Mac stub over 1a's socket; text inserted.
  - Measures keyboard memory and mic-key-to-recording time. Also tries the responder-chain opener.
- **Exit:** both work on device, numbers written into this plan. If 1b fails, stop and decide with the owner.
- **1a results, Mac to Mac (2026-12-10):**

  | Check | Result |
  |---|---|
  | Pair with the code | paired, token returned |
  | Same code again | 401 |
  | Wrong code or wrong token | TLS refuses it (`bad MAC`) before any frame |
  | Connect with the token: Bonjour, LAN IP, loopback | all work |
  | Connection ready | 6–13 ms |
  | Call round trip (LAN IP) | 0.34 ms median, 0.75 ms max |
  | Stream | events in order |

  Still to run: the same client on the iOS Simulator (runtime downloading) and on device in 1b, which also proves
  the local-network prompt (`NSLocalNetworkUsageDescription`, `NSBonjourServices`).

### Phase 2 — Shared code builds for iOS
- `Package.swift`:
  - add `.iOS(.v26)`;
  - split `Client` / `LocalClient`;
  - make the Markdown engine a macOS-only dependency.
- The `homeDirectoryForCurrentUser` fix.
- `Codable` on the models the iPhone's calls carry.
- UI files dual-platform, theme first.
- **Exit:**
  - `Features` builds for iOS Simulator.
  - The Mac app builds, and the snapshot suite still shows 98/98 approved images.
  - The S-tests pass.

### Phase 3 — Pairing target and the Mac side
- The `Pairing` target: frames, `PairingServer`, codes and tokens, `RemoteClient`.
- The Mac runs `PairingServer(LocalClient)`. Settings › iPhone pane: QR code, paired list, Remove (spec + mock
  first).
- `dictate_audio` in api → ffi → Client.
- **Exit:** tests P1–P6 and R1 pass. The pane works from a simulator.

### Phase 4 — The iPhone app
- `ios/` project, app shell, pairing screen (QR scan), connection health line.
- Sidebar, chat, dictations, settings. Each screen: spec + mock → approval → build.
- Display cache.
- **Exit:** U1 passes. Targets for launch, open chat and first token met on device.

### Phase 5 — Dictation in the app and the keyboard
- In-app recording → `dictate_audio` streaming.
- Keyboard extension: Phase 1b's capture made real, the App Group, the shared Keychain, the fallback through the app,
  onboarding (spec + mock first).
- **Exit:** M1–M6 pass on device. Keyboard targets met.

### Phase 6 — TestFlight
- Signing, App Group and keyboard entitlements, the privacy manifest, the TestFlight build.
- **Exit:** installed from TestFlight on the owner's iPhone. All targets re-measured and written here.

## Tests (minimal, numbered; `docs/testing.md` rules)

Each catches a bug a user would notice that no other test catches. Rules are tested as tables.

**`app/Tests/PairingTests`** (new; `PairingServer` over `MockClient` on loopback, no real network beyond localhost):
- **P1** `pairing_code_works_once_and_expires`: table of fresh / spent / expired → paired / 401 / 401.
- **P2** `removed_or_wrong_token_is_refused_typed`: the call fails as `ClientError(.unauthorized)`, and the iPhone
  shows re-pair.
- **P3** `first_address_kept_when_it_answers`: opencode's `preferFirst`, as a table.
- **P4** `reply_streams_in_order_and_stop_stops_it`: streamChat events arrive in order; `cancel` ends with
  `stopped`.
- **P5** `drop_mid_reply_reloads_and_saved_reply_appears`: kill the socket mid-reply. The client reconnects, reloads,
  and the reply arrives through `chatSaved`.
- **P6** `client_errors_cross_the_wire_typed`: a Mac-side `ClientError` arrives with the same code and recovery.

**Rust `crates/api/tests/`:**
- **R1** `dictate_audio_saves_one_dictation`: a fixture WAV with a stub transcriber. One row saved, `dictationSaved`
  sent, text returned.

**UI (`ios/UITests`, app on `--mock`):**
- **U1** pair (mock link) → send a question → the reply shows → it's in the sidebar.

**Manual on device** (keyboards and the mic can't be automated; checked at Phase 5 exit, results written here):
- **M1** The keyboard dictates into Notes, Messages and Safari without leaving them.
- **M2** The fallback path works with in-keyboard capture off. The text is inserted on return.
- **M3** Mac asleep or unreachable: the keyboard says so within 2 s and doesn't hang.
- **M4** Wi-Fi → cellular + Tailscale mid-session: the next dictation works.
- **M5** Latency targets met (keyboard and app).
- **M6** Unpair on the Mac: the iPhone and keyboard both show re-pair.

**Not tested:** the Codable mappings, the mock, the layouts (snapshot previews cover shared components), and anything
the compiler checks.

## Sources checked

- opencode: `packages/cli/src/commands/handlers/pair.ts`, `packages/app/src/servers/connect/pairing.ts`,
  `packages/app/src/runtime/server/health-machine.ts`, `packages/app/src/runtime/server/server-sync/connection.ts`.
- Hex: `ios/HEXKeyboard/{ContainingAppOpener,KeyboardWebCapture,KeyboardLocalDictation,KeyboardSpeech}.swift`,
  `ios/HEXKeyboard/Info.plist`, the entitlements, `ios/HEXMobile/DictationController+Handoff.swift`.
- Apple (Context7): `NetworkListener`, `WebSocket`/`TLS` stacks (26.0+), `NWListener.service` (Bonjour). TLS-PSK is
  in Apple's `nwcat` sample.
- Keyboard limits: Apple Developer Forums 742601, 843118, 858612 and 841057. Wispr Flow's "Adapting to iOS 26.4".
