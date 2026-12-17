# 0032. Rust owns Apple Notes; the chat works in Notes and Calendar

Status: accepted, 2026-12-16. Replaces ADR 0011 for Apple Notes.

## Decision
- Core renders notes (Markdown through pulldown-cmark, adjusted for what Notes drops) and decides every write. The Mac app implements one trait, `NotesStore`: list, read, create, replace, show.
- A note Roci wrote is one `apple_notes` row: its id, its meeting, a hash of what was sent (the same again needs no write) and a hash of what Notes returned (another means the user edited it, and it is left alone). A deleted note isn't made again unless asked for.
- The chat has two tools named for their apps, `apple_notes` and `apple_calendar`, each with one `action`: find, read, create, update. Neither deletes. Notes are saved at once; every calendar change waits on a card. They are always sent while their switch in the Tools menu is on (ADR 0014), and macOS asks for access at the first use.
- They are the chat's only, not served to coding agents over MCP: those agents run other models, and the user's notes and calendar aren't Roci's to hand on.

## Consequences
- The Mac app talks to Notes through Scripting Bridge on its own queue. `NSAppleScript` off the main thread took 32 s for what takes 0.2 s on it, and on it would stop the app.
- Notes from before v26 have no row: they stay as they are, and the sync starts from the upgrade.
