# Review: Settings Phase 3 (Integrations, Analytics, Shortcuts, About)

**Status: built, tested, reviewed and fixed.** 2026-12-08. Commits `119b3200` … `55cea464` on `rebuild/phase-2-macos`.

An independent reviewer read the Phase 3 commits against the plan, `docs/design-system.md` and `docs/testing.md`. It
found 16 confirmed defects; all are fixed in `55cea464`.

| # | Defect | Fix |
|---|---|---|
| 1 | Reminders: a tick made in the app was undone by the reminder's old value | Each to-do's last agreed completion is kept; the side that changed wins |
| 2 | Reminders: to-dos were marked sent before EventKit saved | Synced only once the app confirms the save |
| 3 | Reminders couldn't be turned on before macOS access | Access is asked first; the access row shows while off |
| 4 | Any web page could start a recording unseen or send a prompt with tools | `ask` fills the composer; every link but Stop brings the window forward |
| 5 | A price you set dropped the cache rates (cached tokens billed as input) | Your price keeps models.dev's cache rates |
| 6 | "71% less than last week" on a Tuesday | The change compares the same days of the period before |
| 7 | Quick period clicks could land the wrong report | Only the latest load lands |
| 8 | Two models with one name merged in the chart | Series keyed by model |
| 9 | Hex's single-sync flag could stick | Released by a drop guard |
| 10 | Every reminder rewritten on every meeting save | Written only when it differs |
| 11 | Note headings and reminder notes worded in Rust | The app words them |
| 12 | Lead figures, cost per request and row ids decided in Swift | Rust sends them |
| 13 | The copied MCP command quoted in Swift, wrongly | Rust's quoted shell line |
| 14 | Agent names hard-coded | From the agent list |
| 15 | Prices editable only by double-click; source shown only by colour | Edit Price… menu item and button; Source column |
| 16 | Charts silent for VoiceOver | Bars labelled with their day, part and figure |

Also in Phase 3c: Shortcuts name the app from its bundle (`f09d10e7`); acknowledgements brought up to date
(`fbd62afc`: Rig, GraphQLite, jiff, notify, Nemotron 3.5 ASR, Whisper Small, licences read from source).

## Tests

Settings and model-registry Rust tests went from 135 to 84 (tables per rule; old-app copies, getter and mapping tests
removed); Swift plain-mapping tests and the mock's own tests removed. Every key use case keeps a test. All gates pass;
the UI suite passes (accessibility audits skip: macOS's audit service times out on this Mac).

## Open

- No test checks that the engine's memory settings reach the running engine: it would change a process-wide value
  other tests also set (flaky). Needs a test seam in `crates/api/tests/`.
- Calendar's "View week" waits for the Calendar screen; link failures ("That meeting isn't in Roci.") wait for toasts
  (P020).
- Meeting statuses and usage categories are untyped strings across the pipeline (a separate cleanup).
- The Debug build shares the bundle id and `roci://` with the installed app (links may reach either).
