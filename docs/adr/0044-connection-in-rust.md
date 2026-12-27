# 0044. A paired device's connection is written once, in Rust

Status: accepted, 2026-12-25. Several Macs: ADR 0049. Changes ADR 0030's "the server is Swift" and its transport; the product (one paired iPhone
app, a client of the Mac) stays.

## Context
Kotlin and Compose apps for Android, Windows and Linux come after the Apple ones. The owner's rule: whatever every platform
needs is in Rust, Apple screens are native SwiftUI, and Swift reaches Rust through the bridge.

ADR 0030 put both ends of the connection in Swift. An Android phone would write its end again, and a Windows or Linux
computer would have no server. Its reason was the cost of a second set of types for the wire. The bridge's types can be
that set: they are already plain records, one per thing the apps show. Nothing of the Swift version was built.

## Decision
- **`crates/link`** is the connection: keys, pairing, frames, the host, and the client that finds the host and stays
  connected. It carries JSON and bytes, and knows nothing of chats or settings.
- **`crates/wire`** holds the types that cross, to an app in the same process or to a paired device: today's
  `ffi/src/types`, with serde. Its `host` feature adds the conversions from core, ai and api, so a phone's build carries
  no backend.
- **`crates/remote`** is a paired device's side: the calls it can make, typed, over `link` and `wire`, exported by UniFFI.
  The host's side, which answers those calls from `api::Backend`, is in `crates/ffi`'s place in the layers and is
  the same on macOS, Windows and Linux.
- **UniFFI** is allowed in `wire`, `remote` and `ffi`, and nowhere else.
- **Swift** keeps `BackendClient`. `RemoteClient` wraps `remote` on the iPhone as `LocalClient` wraps `ffi` on the Mac.
  The planned Swift `Pairing` target is dropped.
- **Transport:** length-prefixed frames over TLS 1.3 on one TCP connection, with rustls. No WebSocket: both ends are this
  crate.
- **Identity:** each device makes an Ed25519 key and keeps it in its own secure storage. The QR code carries the host's
  public key, so the phone trusts that one computer and no certificate. The host keeps the public key of each phone it
  paired. No token exists to be stolen.
- **Pairing code:** 128 random bits, used once, gone after 5 minutes.
- **Finding the host** on the network belongs to each system (Bonjour on Apple). It hands addresses to the client.

- **Staying found (added 2026-12-26):** on every connection the device asks where the host can be reached now, and keeps
  the answer before the older addresses. An address the host gets after pairing, such as Tailscale's, needs no new pairing.
- **Away from home (added 2026-12-27):** Roci uses the Tailscale app on both devices and embeds nothing. `wire` holds
  the one rule for its addresses. The device tries that address beside the connection it has, so "Works" is a fact and
  not a guess. When the host's networks change it sends `SettingChanged(Pairing)`, and the device asks where it can be
  reached; nothing polls.
- **Saved items (added 2026-12-26):** `remote::saved` keeps recent chats and dictations as text on the device, and
  answers for the computer while it can't be reached or one side needs an update. It sits under the calls, so screens and a
  later Android app need nothing of their own. Nothing is changed or queued without the computer. The app gives the
  folder: out of backups, and locked until the first unlock after a restart. Unpairing, on either side, erases it.
- **Heartbeat:** a ping every 15 s, and 45 s of silence ends the connection. No system event says the other end is gone.

## Consequences
- Kotlin gets the same client from UniFFI, and a Windows or Linux computer can be a host.
- An iPhone build needs Rust's iOS targets and a second XCFramework.
- The iPhone and the Mac can be on different versions. Both say their protocol number first, and a mismatch says which
  side to update. Within one number, fields are only added, with defaults.
- TLS 1.3 gives forward secrecy, which ADR 0030's pre-shared keys did not.
