# 0002. Apple frameworks reach the backend through traits

Status: accepted, 2026-12-02

## Context
Five backend features need Apple frameworks that only Swift can call well: FoundationModels (on-device LLM), SpeechAnalyzer (on-device speech-to-text), PDFKit (PDF text for search), EventKit (calendar events for reminders and call detection) and UserNotifications. The old app called them over blocking JSON-over-C-string FFI.

## Decision
- Each is a plain Rust trait in the module that uses it: `ai::providers::apple_on_device::AppleOnDeviceModel`, `core::transcription::AppleSpeech`, `core::library::DocumentReader`, `core::integrations::CalendarSource`, `core::integrations::Notifier`.
- `crates/ffi` wraps each as a UniFFI callback interface; the Mac app implements it and hands it to `Backend` at startup. Only ffi depends on uniffi.
- Streaming (LLM text, live speech) goes through a sink object the backend passes in, so Swift pushes pieces as they come. Each call carries a request id; cancel is a separate method taking that id. The old 120 s timeout stays, in Rust.
- With no implementation given, the feature is reported unavailable by `capabilities()`. The CLI runs with none.

## Consequences
No `extern "C"` survives. The CLI can't index PDFs or use Apple models; tests use fake implementations of each trait.
