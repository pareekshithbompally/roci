# 0024. Math is drawn with SwiftMath; Mermaid shows as code

Status: accepted, 2026-12-03

## Context
Replies carry LaTeX (`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, ```` ```math ````) and Mermaid diagrams (```` ```mermaid ````).
The old app drew them with KaTeX and Mermaid in its web view. The Mac app has no web views (conventions), and nothing
the user writes or reads may go to an outside service to be drawn.

Checked 2026-12-03, SwiftMath (github.com/mgriebling/SwiftMath): MIT; release 1.8.0 on 2026-12-02 and active since
(LaTeX commands still being added); no open issues; no dependencies; macOS 12 and later (so 26); Swift tools 5.7, built
in Swift 5 mode as a dependency. It bundles OpenType math fonts under the SIL Open Font License and the GUST Font
License, both of which allow redistribution with their licence texts. It draws to an image (`MathImage`), so no AppKit
view is embedded.

## Decision
- Math is drawn on the Mac with SwiftMath, pinned `exact: "1.7.3"` in `app/Package.swift` (1.8.0 until ADR 0029), used only by the UI
  target's `MathRenderer`. Display formulas are blocks; inline formulas sit in the line (pandoc's `$` rule, so prices
  stay text). A formula SwiftMath can't parse shows as a code block with its source.
- SwiftMath is a rendering library, not a UI framework: the conventions' "no third-party UI frameworks" stands. Any other
  third-party Swift dependency needs its own ADR.
- Mermaid shows as a code block with its language and a Copy button. It is never sent anywhere to be drawn.
- About › Acknowledgements lists SwiftMath's licence and its fonts' licences.

## Consequences
Updating SwiftMath is a deliberate change of the pin. Diagrams can be drawn natively later, by ADR, without changing
what is stored.

## Note, 2026-12-21
ADR 0035 allows one sandboxed web view, for an artifact's page. This decision's ground stands for replies: they stay native.
