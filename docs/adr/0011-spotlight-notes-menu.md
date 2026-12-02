# 0011. Spotlight, Apple Notes and the menu bar work on events

Status: accepted, 2026-12-02

## Decision
The Mac app does Spotlight indexing, Apple Notes export, the menu bar, global shortcuts, App Intents, `roci://` links and update checks in Swift. It reads state through `api` and reacts to `core::events` (for example `MeetingUpdated`, `RecordingStarted`). The backend defines no trait for them.

## Consequences
Core has no Spotlight or Notes code. `api` needs read calls for menu-bar state (recording, next reminder, call detected).
