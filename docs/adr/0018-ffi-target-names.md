# 0018. The FFI's file and target names

Status: accepted, 2026-12-03

## Context
`docs/conventions.md` named the folder `app/Sources/FFI` but not the XCFramework's file or the Swift targets that use it. `scripts/build-xcframework.sh` writes `app/Sources/FFI/BackendFFI.xcframework` (C module `BackendFFI`, library `libBackendFFI.a`) and `app/Sources/Bindings/Bindings.swift`. `app/Package.swift` is written in Phase 2 and must agree.

## Decision
- The XCFramework is `app/Sources/FFI/BackendFFI.xcframework`; its C module is `BackendFFI`.
- `app/Package.swift` declares it as the binary target `FFI`: `.binaryTarget(name: "FFI", path: "Sources/FFI/BackendFFI.xcframework")`.
- The generated Swift is the target `Bindings` (`app/Sources/Bindings/Bindings.swift`), depending on `FFI`; it imports `BackendFFI`.
- `docs/conventions.md` states these names.

## Consequences
Renaming any of them changes the script, `Package.swift` and the conventions together.
