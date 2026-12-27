# 0030. The iPhone app is a paired client of the Mac, served by a Swift pairing server

Status: accepted, 2026-12-10. Its connection is changed by ADR 0044, and one Mac by ADR 0049. Supersedes ADR 0021 and the reserved `crates/server` in `docs/conventions.md`.

## Context
The owner froze the iPhone product on 2026-12-10:
- one mode, paired with the Mac;
- only Chat and Dictations;
- a dictation keyboard in the first release.

The Mac holds the one database, the embeddings and the models, and the iPhone works through it. To-dos and events reach
the iPhone through Reminders and Calendar, which the Mac already syncs to.

The conventions reserved `crates/server` and a `RemoteClient` over it. A Rust server would need serde DTOs for every
type it carries: the api types have no serde, and ffi's 190 records are UniFFI-only. The iPhone would then map those
DTOs to `Client/Models` a second time. A spike on 2026-12-10 built `Client` for iOS with one fix. So the Swift models
can be the wire types on both ends.

opencode (`anomalyco/opencode`, MIT) pairs with a single-use code and a long-lived token. Its client reloads state
after a reconnect. Hex (`anomalyco/hex`, MIT) ships the iOS dictation keyboard. Both are the references for this work.

## Decision
- **One mode:** the iPhone app and its keyboard are clients of the Mac app. They hold a pairing token and a display
  cache, never a database (ADR 0046 adds one for the iPhone's own dictations). There is no standalone mode and no iCloud sync.
- **The server is Swift, in the Mac app:** a new `Pairing` target (both platforms) holds:
  - the wire frames;
  - `PairingServer`, generic over `BackendClient`;
  - `RemoteClient: BackendClient`;
  - pairing codes and tokens.
  The Mac runs `PairingServer` over `LocalClient`.
- **`crates/server` is dropped.** Rust gains only the API calls the iPhone needs, such as `dictate_audio`.
- **Transport:** Network.framework only. One WebSocket over TLS, Bonjour on the local network, Tailscale away from it.
- **Pairing and reconnect follow opencode:**
  - The QR code carries `{code, urls, name}`; the code is single-use and expires after 5 minutes.
  - The token lives in the Keychain.
  - After a drop, the client reloads instead of resuming streams.
- **The keyboard follows Hex:** WebKit capture in the keyboard, with a fallback through the app. The risk is accepted
  for TestFlight first.
- **`Client` splits:**
  - `Client` (protocol, models, mock) builds for macOS and iOS.
  - `LocalClient` (today's `Client/Local`, plus `Bindings`) is Mac-only.
- **iPhone layouts are built,** for Chat, Dictations, the pairing screen and minimal settings only. ADR 0021's
  deferred rows stay deferred unless they belong to those screens.

## Consequences
- `Client/Models` types the iPhone's calls carry become `Codable`. A wire change is a model change, checked by the
  compiler on both ends.
- The iPhone works only while the Mac app runs and can be reached. It says so quietly and keeps cached screens.
- `UI` builds on both platforms: AppKit uses get `#if os(macOS)` branches. The Markdown engine stays Mac-only, and
  chat on iPhone reads Markdown without it.
- Code adapted from opencode or Hex is credited in `THIRD_PARTY_NOTICES.md`.

## Changed 2026-12-25
The owner split the work in two:
- **Iteration 1** is the paired app (pairing, Chat, the Dictations list, settings), up to TestFlight. It has no keyboard
  and no microphone.
- **Iteration 2** adds the keyboard and dictating in the app. Speech becomes text on the iPhone with Apple's models, so it
  works without the Mac. A dictation the Mac hasn't got yet waits on the iPhone, the only thing it queues.
- Rust gains `save_dictation` instead of `dictate_audio`.
