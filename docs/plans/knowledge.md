# Knowledge: the base everything you add becomes

Status: proposed, 2026-12-08. Supersedes the paused Sources work's popover (see Sources below). Rules it follows:
`docs/design-system.md` §5 and §7, ADR 0028 (what gets indexed).

## Goal

Everything you add (files, chat attachments, notes, saved answers, meetings, chats) becomes one knowledge base that any
question searches, and every answer shows where it came from. The loop: **add → indexed → ask → see the source → save**.

## Rules every screen here follows (design-system §7)

| Rule | Here |
|---|---|
| One frame | Every sidebar screen is `Page` + `DestinationPage`; a screen supplies only its groups and rows |
| No third column | Sidebar + one page. An item drills in on the detail's navigation stack (as Settings does); never a list beside a reader |
| Toolbar owns title, search, actions | Search is `.searchable`; actions are toolbar buttons; nothing of this inside the page |
| Rows and groups | `PageGroup` (pinned `PageSectionLabel`) and `PageRow` (two lines, trailing figure, hover and selected grounds) |
| States | `PlaceholderRows` loading, `EmptyState` nothing yet, `FailureNote` failed, `StatusBadge` per item |
| Keys | ↑↓ select, Return opens, ⌘C copies, Delete deletes after a confirm; the same in the row's context menu |
| No popovers | The model card is the one approved popover; anything else opens in place |
| Symbols | One source per kind: `SessionSymbol` (meeting, chat), extended with document and note |

## Screens

### 1. Knowledge (sidebar destination)
| Part | Design |
|---|---|
| Frame | `DestinationPage(width: .reading)` |
| Toolbar | Title "Knowledge"; `.searchable` (names now, contents later); a scope control: All · Documents · Notes (meetings and chats keep their own screens); **Add** (+) opens the file picker |
| Groups | By time added: Today, This week, Earlier (`PageGroup`) |
| Row (`PageRow`) | Glyph by kind or file type; name; second line "PDF · 12 pages · added 3 Dec"; trailing `StatusBadge`: Indexing / Ready / Couldn't read (with why, on hover) |
| Add | Toolbar +, or drop files anywhere on the page |
| Empty | `EmptyState` "Add files, and every chat can use them", with Add |

### 2. A document (drill-in from Knowledge, a source, or a page pill)
| Part | Design |
|---|---|
| Frame | `Page` with the document's name as title; back returns to Knowledge |
| Reader | PDF: PDFKit `PDFView`, scrolled to a page when opened from a citation. Markdown and text: `MarkdownView`. Anything else: Quick Look (`QLPreviewView`). One `DocumentReader` view picks by type |
| Toolbar | **Ask**, Open with default app, Show in Finder, Delete (confirms) |
| Ask | The native trailing `.inspector`: a chat about this document (the existing chat, the document attached as Search). It belongs to the page, not a third window column; it toggles with the toolbar button |

### 3. Chat attachments (composer)
| Part | Design |
|---|---|
| Chip | The shared `ContextChip` (one line, no wrapping, ✕ to remove), its glyph from the file type |
| How it's sent | The chip opens a `ChoiceMenu`: **Search** (default) / **Send whole · N tokens**; only for documents |
| Kept | Every attached document is **kept in Knowledge automatically** (your loop: what you add becomes knowledge); an image stays the chat's. A sent document's chip opens its page, where Delete (with a confirm) removes it |

### 4. Sources under an answer (the paused work, reshaped)
| Part | Design |
|---|---|
| Place | The answer's action bar, left side: one chip per kind ("2 meetings · 1 document · 1 chat · 3 web") |
| Open | A chip **expands in place** under the action bar (no popover): rows of the shared source row: title, when or which page, a two-line passage |
| Row action | Meeting or chat: its screen (`openDestination`); document: the reader at that page; web: the browser |
| Data | Rust gives one list per reply, each source once, grouped by kind (`ReplySource`, built; uncommitted) |

### 5. Save
| Part | Design |
|---|---|
| Answer | The action bar gets a **Save to Knowledge** button (⋯ is the details panel, not a menu): the answer becomes a note document, indexed |
| Notes | A note is a Markdown document in Knowledge (scope Notes), written in the reader's editor; it indexes like any text file |

## Shared components (UI or Features/Shared)

| Component | New or reused | Used by |
|---|---|---|
| `Page`, `DestinationPage`, `PageGroup`, `PageRow`, `EmptyState`, `PlaceholderRows`, `FailureNote`, `StatusBadge` | Reused | Knowledge |
| `ContextChip`, `ChoiceMenu`, `.chip` style | Reused | Attachments, Sources |
| `SourceRow` | New, one | Sources, later citation pills |
| `DocumentReader` | New, one | The document page, citations |
| `ItemSymbol` | `SessionSymbol` extended: meeting, chat, document (by type), note, web | Sidebar, Knowledge, Sources, chips |
| `openDestination` | New environment action, set once by the shell; `Destination` gains `.document(path, page)` | Sources, pills, search |

## Rust

| Piece | Change |
|---|---|
| Knowledge list | One api call: kept files with their index state, kind, size, pages, added date |
| Keep | Attached documents `kept` when sent (images stay the chat's); a document is removed from its page |
| Extractors (later phase) | One per type, Mac-native, behind the existing `DocumentReader` seam: Vision OCR (scans, images), Word/RTF/HTML (macOS text conversion), audio (Roci's transcription). The index pipeline after extraction stays as it is |
| Save to Knowledge | Write the answer as a Markdown file, keep it |
| Naming | The people/projects graph becomes "People & Topics" in copy and the `find` scope description, so "Knowledge" means one thing |

## Phases (each: write it whole, build and test once at the end, then commit)

| # | Phase | Done when |
|---|---|---|
| 1 | Shared pieces: `ItemSymbol`, `SourceRow`, `openDestination`, `Destination.document` | Previews snapshot; nothing else changes |
| 2 | Sources under answers, in place (reshape the uncommitted work) | A reply with meeting, document, chat and web sources shows four chips that expand and open |
| 3 | Knowledge screen and the document page with Ask | Add, see state, open, ask, delete; keys work |
| 4 | Attachments: chip menu, kept by default | An attached PDF is in Knowledge and searchable after sending |
| 5 | Save to Knowledge and notes | A saved answer is found by the next question |
| 6 | Extractors: OCR, Word/RTF, audio | A scanned PDF and a .docx answer questions |

## Decided (recommended defaults)
- Attachments kept automatically; removable.
- The reader opens in the main window (drill-in), not its own window; Ask is the page's inspector.
- Excel and PowerPoint: after phase 6.
- Sources expand in place; no new popover.
