# 0022. The minimum macOS is 26.0

Status: accepted, 2026-12-03

## Context
The app's Apple features need macOS 26 frameworks: FoundationModels for the on-device model, SpeechAnalyzer for
speech, and Liquid Glass for the native look. Supporting older systems would mean availability checks and fallbacks on
every one of them. The Rust and C++ engines are linked into the app and must target the same system, or the linker
warns and the app may not load.

## Decision
- The minimum is macOS 26.0. Nothing earlier is supported.
- It is written once, in `.cargo/config.toml` `[env]`: `MACOSX_DEPLOYMENT_TARGET` (rustc and the `cc` builds) and,
  beside it, `CMAKE_ARGS` with `-DCMAKE_OSX_DEPLOYMENT_TARGET` (transcribe.cpp's CMake build). llama-sys's build script
  passes `MACOSX_DEPLOYMENT_TARGET` to its CMake build and reruns when it changes.
- `scripts/build-macos.sh` reads it there and passes it to XcodeGen as `DEPLOYMENT_TARGET`; `macos/project.yml` uses
  `${DEPLOYMENT_TARGET}`. `app/Package.swift` must say `.macOS(.v26)` (SwiftPM can't read a variable); the script
  fails when it, or the `CMAKE_ARGS` line, disagrees.
- Swift code uses macOS 26 APIs directly: no `#available` or `@available` checks for earlier systems.
- Building needs Xcode 26 or later (the macOS 26 SDK).

## Consequences
Raising the minimum later changes `.cargo/config.toml` and `Package.swift` together; the script catches a mismatch.
Release CI needs a macOS 26 runner with Xcode 26 or later.
