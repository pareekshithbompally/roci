# 0031. Replies read inline Markdown with one parser of our own

Status: accepted, 2026-12-16

## Context
A line of a reply had three readers: a repair that added closing marks to text still arriving, a splitter that cut out
formulas, and Apple's Markdown parser on each part left over. They disagreed: bold around a formula showed its stars,
`$…$` inside code became a formula, and a new mark showed raw, then jumped, as its pair arrived. Apple's parser reads
only finished text.

## Decision
- `InlineParser` reads a line once, formulas, code, links and emphasis together, for arriving and finished replies alike.
- Arriving text is never added to. A mark not yet closed styles its words to the end; what can't be known yet (an image, a
  formula, a lone mark at the end) waits. `MarkdownDocument.arriving` holds back unfinished blocks, by cutting only.
- The rule it is held to: words once shown never change (`arrivingTextOnlyEverGrows`).
- `*` is read by the spaces beside it, more kindly than CommonMark, so bold holds beside quotes and Chinese punctuation.
- One `~` is a plain tilde ("~5 minutes"); only `~~` strikes out.
- Not the notes engine's `InlineParser` (ADR 0029): it is made for editing, has no unfinished state, and is Mac only, while
  the iPhone reads replies too (ADR 0030).

## Consequences
Notes and replies read inline Markdown with two parsers. HTML entities are a short list of the common ones. Where
Markdown can't tell sooner, words can still change: a star before a word that never closes shows italic until its
paragraph ends, and "[TODO]" shows its brackets a moment late.
