# 0026. Settings reaches macOS through Features' `SystemServices`

Status: accepted, 2026-12-05

## Context
Settings panes need macOS beyond the backend: privacy permissions (Calendars, Reminders, Automation for Notes), System
Settings panes, revealing a folder in Finder, opening another app (Hex), app icons, and Reminders lists. ADR 0020
covers what the backend calls; these are calls the UI makes. View models are tested on MockClient, so they can't call
EventKit or NSWorkspace directly.

## Decision
- Features declares `SystemServices` (`Features/Shared/SystemServices.swift`), main-actor, in Features' and UI's own
  types (`PermissionAction.State`, `SystemPermission`, `SystemSettingsPane`, `ReminderList`).
- `macos/Platform/MacSystemServices.swift` implements it with the app's one `EventKitStore`, `NotesAutomation`,
  `RemindersSync` and NSWorkspace. `AppSession` passes it to `ShellViewModel`, which hands it to Settings.
- Previews, tests and `--mock` use `PreviewSystemServices`, which allows everything, opens nothing and records what was
  asked.

## Consequences
A pane asks `system` and never imports AppKit or EventKit. A new macOS need adds a method here, its Mac
implementation and its preview stand-in.
