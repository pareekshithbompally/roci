# 0021. iPhone and iPad layouts are deferred to iOS

Status: superseded by ADR 0030, 2026-12-10

## Context
The old app ran on iPhone and iPad too, and `legacy/web` has iPhone-only shells, sheets and controls. Phase 2 builds
the Mac app only; `ios/` stays a placeholder.

## Decision
Rows in `docs/parity.md` that exist only on iPhone or iPad are deferred, with this ADR as the reason. Behavior they
share with the Mac (the same feature in another layout) is built for the Mac.

## Consequences
The iOS phase starts from those rows. Features and UI keep no iPhone layouts.
