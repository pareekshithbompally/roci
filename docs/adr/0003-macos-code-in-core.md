# 0003. macOS-only code stays in core behind cfg

Status: accepted, 2026-12-02

## Context
Recording and call detection already call Core Audio, ScreenCaptureKit, IOKit and AppKit from Rust (process taps, mic-use listeners, the clamshell watcher, the wake lock, permission reads). Moving them to Swift would split one recording pipeline across the FFI.

## Decision
That Rust stays in core (`recording`, `meetings`, `speech`), inside `#[cfg(target_os = "macos")]`. Each such module has a stub for other targets that reports the feature unavailable. Swift keeps only what shows UI or asks the user (permission prompts, notifications, menus).

## Consequences
Core is not pure Rust on macOS; the workspace still builds and tests on macOS only, which matches Phase 1's aarch64-apple-darwin target.
