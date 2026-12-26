# 0020. Apple frameworks reach the backend through Client's protocols

Status: accepted, 2026-12-03

## Context
The backend takes six callback interfaces from Bindings (`AppleOnDeviceModel`, `AppleSpeech`, `DocumentReader`,
`CalendarSource`, `Notifier`, `AppLauncher`; ADR 0002). Their implementations use Apple frameworks and belong in
`macos/Platform`. The dependency direction is `macos → Features → (UI, Client)`, `Client → Bindings → FFI`: if
`macos` implemented the Bindings protocols it would depend on Bindings directly.

## Decision
- Client declares Swift-native protocols for the same capabilities (`OnDeviceModel`, `SpeechRecognizer`,
  `PDFTextReader`, `CalendarStore`, `NoticeCenter`, `AppOpener`) in Client's own types, `async` where the framework is.
- `macos/Platform` implements them. The app passes them to `LocalClient` in a `PlatformServices` value.
- `LocalClient` adapts each one to its Bindings callback interface. The adapters are the only Swift that bridges the
  backend's synchronous callbacks to async framework calls.

## Consequences
`macos` imports Client, UI and Features only. MockClient takes no platform services. A new callback in the ffi needs a
Client protocol, an adapter and a Platform implementation.

The iPhone supplies `AppleSpeech` too (ADR 0047): `crates/wire` exports that trait, its adapter is in
`BackendClients/Callbacks`, and `DevicePhoneSpeech` hands it to `crates/remote`.
