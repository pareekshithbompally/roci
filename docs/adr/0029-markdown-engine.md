# 0029. Notes and Markdown pages are written and read with swift-markdown-engine

Status: accepted, 2026-12-10

## Context
Meeting notes were an RTF rich-text view of our own. Pasted Markdown stayed as raw `#`, `**` and `|`; a paste from a
terminal kept its monospace and colours; only three line starts became formatting; and the notes and the Markdown
documents in Knowledge drew Markdown two different ways. SwiftUI's rich `TextEditor` (macOS 26) has no lists (Apple's
developer forums, thread 812732), and RichTextKit has no Markdown.

Checked 2026-12-10, swift-markdown-engine (github.com/werk-42/swift-markdown-engine, formerly nodes-app): Apache-2.0,
about 1,300 stars, the editor of the shipping Nodes app, release 0.16.0 on 2026-11-15. A Markdown editor on the system
text view (AppKit, TextKit 2): live styling with marks hidden off the caret, GFM tables, task boxes, code blocks
(highlight.js), LaTeX (SwiftMath), `==highlight==`, `@color(red){…}`, read-only, and a height that fits its content.
A spike pasted a 7,000-character note from a terminal in 44 ms as clean Markdown, typed at about 2 ms a key, and ran
Bold through its request bus.

## Decision
- Notes are stored as Markdown text (schema v22 drops the RTF column; the old editor's "•" and "1." lists become
  Markdown's). Rust reads the same Markdown.
- `NotesEditor` (writing) and `MarkdownReader` (reading, Knowledge's Markdown documents) wrap the engine;
  `MarkdownEditorStyle` is its one configuration, from the tokens. Formatting is `MarkdownCommand`, one list for the
  toolbar's Aa and the Format menu, with Apple Notes' names and keys.
- Pinned to commit `8f1efce` (after 0.16.0): 0.16.0 never frees an editor taken off screen (upstream #227). Move to
  the next release once it carries that fix.
- It is an editor component, not a UI framework: the conventions' "no third-party UI frameworks" stands for screens.
- One code highlighter: one instance of the engine's highlight.js bridge, themed with the Palette's syntax roles
  (dynamic colours, so it never asks AppKit which appearance is on), colours notes, documents and chat code blocks;
  HighlightSwift is removed.
- Format requests are named per notes document, so with any number of editors alive only the focused one answers.
- The app sets `NSApp.appearance` from its Appearance setting, so AppKit's drawing (formulas) follows it; window tabbing
  is off (one window, and ⇧⌘T is Title).
- SwiftMath moves to 1.7.3, the line the engine's LaTeX bridge is held to (1.8.0 mis-sizes inline formulas there).
- About › Acknowledgements lists the engine and highlight.js.

## Consequences
The engine is macOS only; iPhone notes need their own editor later, over the same Markdown. Underline is not offered:
Markdown has none. Chat replies keep their streaming `MarkdownView` (its parser: ADR 0031). The Mac scheme sets `MD_PERF=0`, so Debug runs
don't print the engine's per-keystroke timings. ⌘F in notes and documents needs a find field that drives the engine's
find requests; it isn't built yet.

## Amendment, 2026-12-14: our private fork
The engine is now `github.com/pareekshithbompally/swift-markdown-engine` (private), forked at `8f1efce`; upstream is not
asked to take our changes. Apache-2.0: its LICENSE is kept and each changed file says it is the Roci fork. The fork adds
the outline events on `MarkdownEditorBus` (`outlineDidChange`, `readingHeadingDidChange`, `revealHeading`,
`outlineRequest`) for the outline rail (docs/plans/markdown-outline.md). The release runner reads the fork with a
read-only deploy key.
