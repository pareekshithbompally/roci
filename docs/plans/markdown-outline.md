# Markdown outline rail

Status: built 2026-12-14; release-runner access to the fork pending.

## 1. What it is

A rail of short ticks at the leading edge of any page whose content is Markdown, one tick per heading, longer for
higher levels, the current section's tick strong. Hovering the rail opens a glass panel beside it listing the headings,
indented by level, the current one marked with a bar; a click scrolls its heading to the top. Same look and behaviour
on every Markdown surface.

## 2. What exists (checked 2026-12-14)

| Source | Has an outline? | Notes |
|---|---|---|
| SwiftUI / AppKit | No | No table-of-contents or minimap control. Pages and Preview build their own sidebars. |
| swift-markdown-engine (pinned `8f1efce`) | No | No heading list, no top-aligned jump, no "what's on screen" signal. `findScrollToRange` scrolls only when off screen, places the range 20% down, and paints a find highlight, so it can't be reused. Its displayed text can differ from the source (LaTeX, images, links), so source offsets don't map to its positions. |
| `MarkdownBlock.parse` (our chat/summary parser) | Headings, yes | `.heading(level:text:)` blocks: an outline is a filter over what is already parsed and drawn. |
| Rust `pulldown-cmark` (`core/meetings/notes.rs`) | Could | Not the drawing parser of either surface, so its headings could disagree with what is shown. |

## 3. Design

One kit component, one model, and one producer per Markdown renderer. Each producer is the renderer itself, because
only the renderer knows where a heading is drawn.

| Piece | Owner | What |
|---|---|---|
| `Outline` (model) | UI kit | `[Heading]` (`id`, `level`, `title`), `current: Heading.ID?`. Shown only with ≥ `Layout.outlineMinHeadings` (3). |
| `OutlineRail` (view) | UI kit | The ticks; hover opens the panel (`.glassEffect`, `Motion.standard`, instant under Reduce Motion); click calls `onSelect`. VoiceOver: one "Outline" element whose items are buttons. Compact width: hidden. |
| `outlineRail(_:onSelect:)` (modifier) | UI kit | Places the rail in the page's leading gutter, vertically centred, outside the scroll's fade. One placement rule for every page. |
| `MarkdownView` producer | UI kit | Headings from its parsed blocks, each heading block given an id; current section from the scroll position; jump via `ScrollPosition.scrollTo(id:anchor: .top)`. |
| Engine producer | Private fork `pareekshithbompally/swift-markdown-engine` | Three bus additions, in its own coordinates: `outlineDidChange` (headings with display ranges), `revealRange` (scroll to top, no highlight), `visibleHeadingDidChange`. Apache-2.0: LICENSE kept, changed files marked. Pinned by commit, as ADR 0029 pins. `MarkdownReader` and `NotesEditor` bridge them into `Outline`. |

No Rust change: the outline is how a page is drawn, not stored data.

## 4. Surfaces

| Surface | Renderer | In v1 |
|---|---|---|
| Knowledge › a Markdown document | engine (`MarkdownReader`) | Yes |
| Meeting › Notes | engine (`NotesEditor`, in the page's scroll) | Yes |
| Meeting › Summary | `MarkdownView` | Yes, when it has headings |
| Chat | `MarkdownView` per reply | Yes: one rail for the conversation, each question top level, its reply's headings under it (loaded turns only) |

## 5. Steps

1. Kit: `Outline`, `OutlineRail`, `outlineRail` modifier, tokens; previews; `docs/UI.md` row.
2. `MarkdownView` producer; meeting Summary on it.
3. Private fork at `8f1efce`; three bus additions with tests; `Package.swift` points at it; ADR 0029 note; CI read access.
4. `MarkdownReader` and `NotesEditor` producers.
5. Chat: the conversation's outline (questions, then their replies' headings).

## 6. Risks

- A private package needs read access on the release runner: a read-only token as a repository secret and one
  `git config url.insteadOf` step, or the release cannot resolve packages.
- Chat is a lazy stack: a heading in a reply not yet laid out is reached by scrolling to its turn first.
- Notes grow inside the page's scroll: the engine reports heading positions in its own view, which the bridge converts
  to the page's scroll.
