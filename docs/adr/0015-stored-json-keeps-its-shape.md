# 0015. JSON already stored in the database keeps its shape

Status: accepted, 2026-12-02. Amended 2026-12-05 (stored types across the FFI, below).

## Context
The conventions want serde `rename_all = "snake_case"`. Some JSON the old app wrote is stored in the database and in app-data files in camelCase: a provider row's `data` (its models: `displayName`, `contextTokens`, `inputPer1M`), the models.dev cache's `fetchedAt`, the meeting's `input_source` value `systemAndMicrophone`, chat messages' `data`. Renaming the fields would make existing rows unreadable.

## Decision
- Types that only describe stored JSON (`SavedModel`, `ModelReport`, `ModelOverrides`, `SavedPrice`, and the like) keep the stored field names, each with a comment saying why.
- Every type that crosses the API is snake_case. Where a stored type also crosses the API, the api crate maps it to a snake_case type.

## Consequences
Existing databases read unchanged. The camelCase lives only at the storage edge.

## Amended 2026-12-05
With settings and provider data crossing the FFI as typed records (ADR 0017, amended), most stored types reach Swift as
UniFFI records, where their serde field names play no part. A snake_case copy of each would be a second type with no
reader.

- A stored type may cross the API unchanged when the API doesn't serialize it: the FFI mirrors it as a record and Swift
  sees Swift names.
- The snake_case api type is kept only where the CLI prints the value as JSON, so the CLI's output follows the
  conventions.
- The stored type still keeps the stored field names and says why (Decision, first bullet).
