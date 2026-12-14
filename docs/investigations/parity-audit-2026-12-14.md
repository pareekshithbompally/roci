# Parity audit: the old Tauri app against the Rust + Swift app

Date: 2026-12-14. Method: six read-only passes, each checking its sections of `docs/parity.md` against the current code
(file:line evidence in the passes' reports). Only rows not already `done` or `deferred` were checked: 495 of them.
The old app's source is in git history (`git show 2f16f364^:legacy/...`).

`docs/parity.md` is stale: its Status column was last updated 2026-12-10 and only the Settings rows were ticked.

## Totals (the 495 rows checked)

| | Done | Partial | Missing | Superseded (deliberate redesign) |
|---|---|---|---|---|
| Shell, menu bar, shortcuts, palette, home | 36 | 18 | 16 | 10 |
| Chat | 43 | 28 | 2 | 4 |
| Settings, recording, live transcript | 39 | 16 | 2 | 14 |
| Notes, transcript, summary, to-dos, calendar | 47 | 13 | 2 | 17 |
| Import, history, Knowledge, reader, graph | 39 | 21 | 14 | 19 |
| Memory, Gallery, models, menu bar, integrations | 66 | 13 | 13 | 3 |
| **All** | **270** | **109** | **49** | **67** |

With the 121 rows already `done` and 10 `deferred`: about 458 of 626 rows are in place or deliberately redesigned;
109 are partly there; 49 are missing.

## Missing, by theme

1. **Knowledge graph screen** (P222, P520–P529, P082): Rust builds the graph and entity details; no Swift screen.
2. **Menu bar** (P032–P034, P038, P604, and partials P035, P603, P428): no Speech Model submenu, Manage Models/Agents,
   jobs, recent or next meeting, timer.
3. **Activity / progress** (P004, P014, P444–P445, P583): no activity tray or badge; imports and downloads show no
   progress outside Settings.
4. **App Intents / Shortcuts** (P605–P607): none.
5. **Permission guide window** (P624–P628): none.
6. **Reminders** (P391 custom time, P394/P617 notification buttons).
7. **Import** (P442 srt/vtt not stripped — the code assumes it is; P363 plain transcripts become one turn).
8. **Knowledge list** (P482–P484 type and state filters, sort by name; P492 new file appears late).
9. **Palette** (P058 Toggle Theme, P064 fuzzy ranking).
10. **Others**: reader window (P024), haptics (P023, P166: iPhone-only before), meeting Details sheet (P087),
    calendar attendees/Join on a meeting (P076), composer locked until set up (P071), download ring in the composer's
    picker (P072), audio player keys (P050), live draft kept after Stop (P349), Thinking off while recording (P169),
    cache expiry and cap (P599), interrupted downloads resuming at launch (P585).

## Risks among the partials

- **P304** notes typed in the last pause before Stop or Save for Later aren't flushed: they can be lost.
- **P347** `index_stretch` exists and nothing calls it: the search index isn't updated during recording.
- **P614** Notes export swallows "not authorized" (`try?`): the error never shows.
- **P612** Spotlight indexes meetings, but clicking a result does nothing.
- **P427** declined attendees are kept when recording from a calendar event.

## Gaps by section

### Shell, menu bar, shortcuts, palette, home, meeting results

Counts: done 36, partial 18, missing 16, superseded 10 (80 rows).

| P### | short feature | verdict | evidence or what's missing |
|---|---|---|---|
| P003 | Floating New chat/toggle when collapsed | partial | New Chat/Record live in the sidebar column's toolbar, so they go with it; ⌘N works |
| P004 | Activity count badge "9+" | missing | no badge or activity count |
| P005 | Narrow window: slide-over drawer | superseded | native split view collapse; no doc records the choice |
| P012 | Selected row scrolled into view | partial | highlight follows; nothing scrolls the row into view |
| P014 | Activity tray at sidebar foot | missing | footer holds only Settings |
| P019 | Settings load failure + Retry | partial | FailureNote per pane; no Retry |
| P023 | Haptics follow setting | missing | only the setting key exists |
| P024 | Reader window mode | missing | one WindowGroup only |
| P032 | Menu bar: Speech Model submenu | missing | MenuBarMenu.swift |
| P033 | Menu bar: Manage Models | missing | MenuBarMenu.swift |
| P034 | Menu bar: Manage Agents | missing | MenuBarMenu.swift |
| P035 | Menu bar: New Chat, Search | partial | only Settings… |
| P038 | Menu bar: jobs + recent meetings | missing | |
| P040 | ⌘K toggles palette | partial | opens; pressing again rebuilds instead of closing |
| P041 | ⌘L focuses composer | partial | on a meeting starts a new chat instead of the meeting's Ask |
| P050 | Audio player keys (Space, arrows, volume) | missing | AudioPlayerControls has no key handlers |
| P051 | Palette keys (⌫ back, layered Esc) | partial | no ⌫ back; Esc doesn't clear text first |
| P058 | Palette: Toggle Theme | missing | |
| P059 | Palette: Settings sections | partial | one Settings command; sections not findable |
| P060 | Palette: results before commands | partial | Commands come before Results |
| P061 | Palette row: date, status pill | partial | icon, bold, excerpt exist; no date, no pill |
| P062 | Palette: Show All N per kind | partial | one Results group paging on scroll |
| P063 | Palette: breadcrumb, count | partial | footer hints only |
| P064 | Palette: fuzzy ranking | missing | plain substring |
| P065 | Palette: titles-only fallback | partial | spinner and no-results exist |
| P071 | Composer disabled until provider set up | missing | canSend checks draft only; Settings link only after a failure |
| P072 | Chat model download ring / Resume in picker | missing | ModelPicker passes no setUp/progress |
| P074 | Meeting header: source icon, tooltip | partial | no Hex/Roci icon, no tooltip |
| P075 | Meeting meta: categories, time of day | partial | categories unused |
| P076 | Calendar meta: time, participants, Join | missing | participants, calendarEventId unused |
| P079 | Related tab | partial | tabs Meeting/Notes/To-dos; no Related |
| P082 | Related: graph + also discussed in | missing | |
| P085 | Meeting ⋯: Details | partial | everything but Details |
| P086 | Export HTML / per tab | partial | whole meeting, Markdown/text/JSON only |
| P087 | Meeting Details sheet | missing | |

### Chat

Counts: done 43, partial 28, superseded 4, missing 2 (77 rows).

| P### | short feature | verdict | what's missing |
|---|---|---|---|
| P090 | Composer spell check | partial | spell check/autocorrect off in the composer |
| P091 | Rotating placeholder hints | partial | one random hint per chat; no rotation |
| P092 | End button Record on empty draft | partial | Send greys out; Record only in ＋ |
| P093 | @-mention multi-select | partial | choosing closes the list |
| P099 | Attachment chip ✕ | partial | Remove is inside the chip's menu |
| P100 | "· N tokens" on how-it's-sent | partial | figure missing |
| P102 | Model picker "loaded" dot | partial | |
| P110 | Loading pane while a chat loads | partial | blank, no indicator |
| P115 | Pre-stream "seconds left" | partial | |
| P117 | Reasoning tokens · time · tok/s | partial | |
| P119 | MCP server's own icon on tool rows | partial | generic glyph |
| P125 | Video player; sent-image viewer; PDF in chat | partial | |
| P127 | Error raw details | partial | |
| P133 | Per-reply cost | partial | |
| P136 | Sources favicons, "+N more" | partial | |
| P137 | Citation pills in text | partial | |
| P138 | Site pills; unsafe-link filtering | partial | |
| P139 | Table Save, Expand | partial | |
| P140 | Meeting citation drawer with highlight | partial | |
| P144 | Draft title from attachment name | partial | |
| P149 | Tools globe indicator | partial | |
| P150 | "via provider" wording | partial | |
| P153 | Per-tool flyout for meeting tools | partial | |
| P154 | MCP Connect / Connecting… / No tools rows | partial | |
| P159 | To-do proposals: confirm all, per-item ✕, done/reopen | partial | |
| P160 | Edit proposed to-do: date, reminder, owner | partial | text only |
| P162 | Mic hidden without a ready speech model | partial | fails on start instead |
| P166 | Haptic when words land | missing | iPhone-only before (ADR 0021?) |
| P168 | Expand pane chat to full chat | partial | |
| P169 | Thinking off while that meeting records | missing | |

### Settings, shared UI, recording, live transcript

Counts: done 39, partial 16, superseded 14, missing 2 (71 rows).

| P### | feature | verdict | what's missing |
|---|---|---|---|
| P174 | API key field: show, copy | partial | hidden only |
| P199 | Providers failure: details, Retry | partial | |
| P222 | Knowledge graph view in Personalization | missing | client call only |
| P280 | Player: waveform, volume, elapsed/remaining toggle | partial | |
| P282 | Index rebuild progress rows | partial | busy state only |
| P284 | Chart hover readout; table sorting | partial | |
| P287 | Cost badge | partial | |
| P290 | Toolbar "Recording · clock" label | partial | |
| P291 | Record disabled while starting/stopping | partial | no busy guard |
| P292 | Toggle ignored while busy | partial | |
| P298 | "Stopping…" busy label | partial | |
| P302 | "Summarizing with <model>" credit | partial | |
| P304 | Notes flushed on Stop / Save for Later | partial | **data risk**: notes typed in the last pause can be lost |
| P310 | Permission recheck on focus; "All set" | partial | |
| P328 | Failure notification when the meeting isn't open | partial | |
| P336 | "Choose a speech model" live empty state | partial | |
| P347 | Search index updated during recording | partial | `index_stretch` exists, nothing calls it |
| P349 | Draft shown after Stop until the final transcript | missing | placeholders replace it |

### Notes, transcript, summary, to-dos, reminders, calendar

Counts: done 47, partial 13, missing 2, superseded 17 (79 rows).

| P### | feature | verdict | what's missing |
|---|---|---|---|
| P351 | Notes focused when the tab opens while recording | partial | |
| P363 | Plain-text transcripts split into turns and paragraphs | missing | one turn holds all the text |
| P364 | Opening from ⌘K or a citation jumps to the match | partial | ⌘F works |
| P375 | Overdue heading red | partial | |
| P380 | To-do date picker refuses past dates | partial | |
| P381 | Meeting picker search | partial | |
| P389 | Reminder bell hidden when notifications unavailable | partial | |
| P391 | Custom reminder date and time | missing | |
| P393 | "Notifications are off" with Open Settings | partial | only logged |
| P394 | Reminder notification buttons (View, Snooze, Dismiss) | partial | none |
| P407 | Calendar red now pill | partial | |
| P412 | New week's days show empty until read | partial | |
| P420 | "Couldn't start recording" from an event | partial | generic notice |
| P427 | Declined attendees excluded when recording an event | partial | kept |
| P428 | Menu bar next meeting | partial | |

### Import, Hex, Apple Notes, notifications, history, Knowledge, reader, graph

Counts: done 39, partial 21, missing 14, superseded 19 (93 rows).

Main gaps: the knowledge graph has a full Rust backend (graph, entity detail) and no Swift screen; srt/vtt imports are
not stripped of timecodes (code assumes they are, crates/api/src/meetings.rs:53); imports have no progress rows and no
cancel-all.

| P### | feature | verdict | what's missing |
|---|---|---|---|
| P438 | Audio import: several files, webm/ogg | partial | composer picks one file; no webm/ogg |
| P439 | Transcript import: several files | partial | one per pick |
| P442 | srt/vtt stripped to plain text | missing | raw text imported |
| P443 | "File too large" at import | partial | only at transcription, other text |
| P444 | Activity row per import with Cancel | missing | |
| P445 | Done rows leave after a delay | missing | |
| P447 | Cancel queued import / cancel all | partial | running step only |
| P461 | Notification permission asked on first enable | partial | onboarding and Settings only |
| P463 | To-do reminder action buttons | partial | recording check only |
| P467 | Sidebar no-match text | partial | |
| P468 | Speaker mark while audio plays | partial | |
| P469 | Row ⋯: phase action | partial | Rename, Delete only |
| P472 | "Couldn't delete" wording | partial | backend error shown |
| P474 | ⌘K instant title match | partial | all after 300 ms Rust search |
| P477 | Index unavailable: title matches kept | partial | |
| P479 | Status Paused, "Transcribing n/total" | partial | |
| P482 | Knowledge type filter | missing | |
| P483 | Knowledge state filter | missing | |
| P484 | Knowledge sort by name | missing | |
| P492 | New file shows at once | missing | appears after copy + reload |
| P494 | File size in row | partial | |
| P500 | Document facts, badge, error on its page | partial | |
| P503 | Chat chip shows a deleted doc as removed | partial | |
| P505 | Unreadable PDF message | partial | blank |
| P514 | Reader header icon, facts | partial | |
| P520–P529 | Knowledge graph screen, entity detail, Related tab | missing / partial | backend done, no UI |

### Memory, Gallery, image generation, read aloud, models, services, menu bar, native integrations

Counts: done 66, partial 13, missing 13, superseded 3 (95 rows).

| P### | feature | verdict | what's missing |
|---|---|---|---|
| P534 | Memory search over the subject too | partial | text only |
| P541 | Memory save optimistic | partial | sheet waits |
| P564 | "via <model>" on Image generation | partial | |
| P573 | Voices reload on focus | partial | |
| P578 | On-device model capability chips | partial | |
| P583 | Download progress outside Settings | missing | no activity tray |
| P584 | "<model> is ready" notice | partial | |
| P585 | Interrupted download resumes at launch | missing | only on Download |
| P587 | "Loaded" mark on models | partial | |
| P599 | Cache expiry and size cap | missing | cleared by hand only |
| P601 | Menu bar VoiceOver title while recording | partial | |
| P603 | Menu bar rows: dots, icons, submenus | partial | |
| P604 | Menu bar live rows (timer, downloads, next meeting) | missing | |
| P605–P607 | App Intents: Ask, Start/Stop Recording, Settings | missing | none |
| P612 | Open a Spotlight result | partial | indexed, but a click isn't handled |
| P614 | Notes "isn't allowed" error | partial | swallowed by try? |
| P617 | To-do reminder buttons | missing | |
| P624–P628 | Permission drag guide window | missing | |
| P632 | Tools menu stays open after a switch | partial | |

