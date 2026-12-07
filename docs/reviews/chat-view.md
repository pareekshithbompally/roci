# Chat view review: old app vs native Mac app

Date: 2026-12-07. Step 1 of the chat rebuild: review only, no code changed.

Old app: `legacy/web/src/features/chat/**`, kit `legacy/web/src/shared/ui/**`, `styles/tokens.css`, `styles/markdown.css`.
New app: `app/Sources/Features/Chat/**`, kit `app/Sources/UI/**`.
Paths below drop those prefixes (`legacy:` = `legacy/web/src/`, `new:` = `app/Sources/`).

How this was checked: the old and new code were read side by side. I built the app (`scripts/build-macos.sh`, passed)
and opened it with `--mock`. I saw the landing page, but couldn't drive the window from the terminal to open a chat,
so the conversation screens were not compared by eye. Check this table in the app before signing off.

## 1. Why it looks worse (summary)

1. **Rhythm is too loose and uneven.** Turns sit 32 apart (old 16). A reply's parts sit 12 apart (old 8). Paragraphs are
   12 apart (old 10.5). Headings use the same gap above and below (old: roomy above, tight below). Lists have no indent.
2. **Secondary lines are too big.** The thinking line, tool rows and suggestions use body 13. The old app used 12 for these,
   and 11 for meta, so the answer stood out from the work around it.
3. **No reply header or working light.** The old app showed the model's logo tile with a light running round it while it
   worked, then "Provider · Model". The new app shows a generic ✦ symbol and a separate "Working…" line.
4. **The model's work doesn't fold.** The old app folded every run of two or more steps (thinking plus tools) into one
   line: "Thought · Used 3 tools". The new app lists every step, opens tools with the system disclosure triangle, and
   swaps thinking in and out with no height animation.
5. **No action bar.** There's only a bare Copy icon at the left. The old app had a hairline, then on the right Copy,
   Read aloud, Save speech and ⋯ details, with Suggestions/Sources on the left.
6. **Scrolling follows the stream.** The old app never followed streaming text and showed a "Scroll to bottom" button. The
   new app pins to the bottom on every size change.

## 2. Differences

### Typography and markdown

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| T1 | Reply prose | 14 / 22 (`styles/markdown.css:7-8`, `--fs-prose`) | 14 + lineSpacing 5 ≈ 22 (`UI/Theme/Typography.swift:12-13`) | Matches. Keep. |
| T2 | Paragraph and block gap | 0.75em = 10.5 (`markdown.css:15,53`) | `Spacing.medium` 12 (`UI/Components/MarkdownStyle.swift:11`) | `Spacing.snug` (10) for prose |
| T3 | Headings | h1/h2 15 semibold on 20, h3+ 14 semibold. 1.25em (17.5) above, 0.25em (3.5) below (`markdown.css:35-48`) | Uniform 12 above and below (`MarkdownView.swift:16`) | Per-block top padding in `MarkdownView`: heading gets `Spacing.large` above (not first), `Spacing.xSmall` below. Add `MarkdownStyle.headingTopSpacing` |
| T4 | Lists | Indent 1.5em (21), marker outside in text colour, 0.25em item gap, nested lists circle / lower-roman (`markdown.css:65-90`) | No indent. Marker grey (`secondaryText`). 8 between marker and text (`MarkdownView.swift:104-113`) | Fixed-width marker column (`Spacing.roomy` 20), leading-aligned, primary colour, `.firstTextBaseline`. Nesting depends on what `MarkdownBlock.parse` returns (check during build) |
| T5 | Inline code | 12 mono, `layer1` ground, hairline border, radius 4 (`markdown.css:105-114`) | 13 mono on `layer2` (`MarkdownView.swift:55-56`, `Typography.inlineCode`) | `Typography.inlineCode` → 12. AttributedString can't draw a border or radius, so a ground colour is the native limit. Use a softer ground (`Palette.fill`) |
| T6 | Code block | Header row 28 high with hairline under it, label 12 medium faint. Copy shows on hover only. Body 12/16 mono, padding 8/12, `layer1`, radius 8 (`markdown.css:198-290`) | Label caption 11, Copy always visible, no header rule, mono 12.5, padding 12, `Palette.fill` (`UI/Components/CodeBlockView.swift`) | Header `Control.small` high with `Divider`. Label `Typography.callout` medium tertiary. Copy as kit `CopyButton` shown `.onHover` (always shown when focused, for VoiceOver). Mono 12 (`Typography.monospaced` → 12, also the design-system doc). Ground `Palette.raised` as the doc says |
| T7 | Quote | 3 pt rule `border-strong`, 1em indent, muted (`markdown.css:93-100`) | 2 pt capsule hairline, indent 12 | Rule 3 wide (new `Layout.quoteRule`), a stronger hairline colour, indent `Spacing.medium` (12; old 14) |
| T8 | Rule (hr) | 2em margin both sides (`markdown.css:180-185`) | `Divider()` with 12 gap | Padding `Spacing.large` vertical |
| T9 | Thinking text (aside) | 12, 1.45 line height, block gap 0.5em (6), item gap 0.15em (`markdown.css:21-30`) | 12, lineSpacing 3, block gap 8 | Block gap `Spacing.compact` (6) |
| T10 | Secondary lines (thinking, tool, suggestion titles) | `helper` 12 muted (`tool-call/ActivityHeader.tsx:20`). Meta `caption` 11 faint | Body 13 (`ReasoningBlock.swift:27`, `ToolCallRow.swift:38`, `ChatView.swift:134`) | `Typography.callout` + `Palette.secondaryText`. Meta `caption` + `tertiaryText`. Done once inside the shared disclosure row (D1) |
| T11 | Reply header | `helper` 12 muted, logo tile 16 in the glyph slot (`message/AssistantMessage.tsx:69-76`) | Callout 12 with an SF `sparkle` (`MessageView.swift:52-56`) | See H1 |

### Message layout and widths

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| L1 | Column | 768 max (`max-w-3xl`), 16 side padding (`ChatShell.tsx:230`, `config/layout.config.ts:10`) | 768, 24 side padding (`ChatView.swift:94-95`) | Side padding `Spacing.large` 16, so the text column matches the old one |
| L2 | Turn gap | 16 (`space-y-4`) | `Layout.turnGap` 32 (`UI/Theme/Layout.swift:72`) | `turnGap` → 16 (token change; only chat uses it) |
| L3 | Gap between a reply's parts | 8 (`gap-2`, `AssistantMessage.tsx:83`). Header 8 below | `Spacing.medium` 12 (`MessageView.swift:51`) | `Spacing.small` 8 |
| L4 | User bubble | Max 75% of the column, padding 8/14, `layer2`, radius 18, reading 14/22, its own scroll past 40% of the window height (`message/UserMessage.tsx:58-63`) | Fixed 80 pt inset, padding 8/12 (`MessageView.swift:17-27`) | `containerRelativeFrame` or a `Layout.bubbleMaxShare = 0.75` with `.frame(maxWidth:)` from `onGeometryChange`. Padding 8 / 14: add `Layout.bubblePadding`, as 14 isn't on the spacing scale |
| L5 | Bubble chips | Inset chips above the bubble: icon xs faint, helper muted, max width 160, "removed" state (`UserMessage.tsx:27-44`) | Plain labels, callout | Chips as small capsules on `Palette.fill` (same as the composer's attachment chip, see C5). Shared component `ContextChip` in the UI kit |
| L6 | Error reply | Error callout. Raw details behind a chevron when they say more (`message/ErrorMessageBox.tsx`) | Red label (`MessageView.swift:63-66`) | Kit `FailureNote` (exists) plus a disclosure for details. Rust's `ClientError` already gives text and recovery. Only the layout changes |
| L7 | Sources | Inside the action bar (tabs / "N Web Search" button) (`AssistantActionBar.tsx:126-150`) | A separate "Sources" list of links (`MessageView.swift:86-100`) | Move into the action bar (A1). The drawer and meeting citations are parity items P135–P141 and out of scope for the look pass |

### Header and working animation

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| H1 | Reply header | Model logo tile (16, corners 22%) in the glyph slot, then "Provider · Model" (`AssistantMessage.tsx:69-76`) | ✦ symbol + label | `LogoTile` (kit) + label. The logo comes from Rust's model choices (`BrandLogo.model(logo:maker:)` as `ModelPicker.swift:20` does). The turn needs the logo name: look it up in `model.modelChoices` by provider and model in the view model (a lookup, not a rule). If a saved reply's model is gone from the choices, show the provider's logo or none. **Ask:** if you'd rather Rust put the logo on the message, that's a Client/Rust change outside my scope |
| H2 | Working light (**the missing "thinking animation"**) | While loading or streaming, a conic light (info → ai accent) spins round the logo tile, 2 pt outside it, every 1.5 s. The tile never moves (`shared/ui/icon-tile.tsx:35-53`, `streaming.config.ts:5`) | None | Add a `working: Bool` to `LogoTile` (kit). Overlay a `RoundedRectangle` stroke filled with an `AngularGradient`, rotated by a `TimelineView(.animation)` phase (same pattern as `ShimmerText`). Masked to the ring. Under Reduce Motion or `motionHeld`, a still ring. New tokens: `Motion.workingRingPeriod = 1.5`, `Layout.workingRing = 2`, `Palette.info` → `Palette.aiAccent` gradient (check that the ai-accent token exists, else add it from `tokens.css`) |
| H3 | Pre-stream status | Header label becomes the status ("Working…", "Loading model… 40%", seconds left) with a compact progress bar (`message/loadingStatus.ts`, `AssistantMessage.tsx:73-75`) | A separate shimmering "Working…" line under the header (`MessageView.swift:57-59`). `loadingModel` is not shown | Header label shows the status in `ShimmerText` while loading. Progress comes from Rust events (P115). If the Client already gives a percent, show it with the kit `ProgressRing`. Otherwise just the label |
| H4 | Shimmer | Faint → primary → faint band, 2 s linear, sweeps leading to trailing over a background twice the text's width (half of each sweep rests off the edge) (`tailwind.config.js:187-190`, `motion.config.ts:46`). Still and faint under Reduce Motion | Secondary → primary, 1.6 s, left to right (`UI/Components/ShimmerText.swift`) | Base `tertiaryText` (faint), period 2 s, leading → trailing over twice the width, band ±15% of that (old stops 35/50/65). Add `Motion.shimmerPeriod`. Kit change plus its `#Preview` |

### Thinking and tool sections (collapse)

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| D1 | One disclosure row | Kit `Disclosure`: `row` variant = `Row` sm (28 high, callout, hover ground, radius 6) with a chevron (xs, faint) rotating 90°. `inline` variant has no chevron and dims slightly on hover. Content indent 22. Height + fade animate on the move spring (0.28 s), instant under Reduce Motion, never on first render (`shared/ui/disclosure.tsx`) | Thinking: a custom button, chevron, `if isOpen` + `.opacity` with `Motion.quick`, no height animation (`ReasoningBlock.swift:13-36`). Tools: system `DisclosureGroup` with the macOS triangle and its own indent (`ToolCallRow.swift:13`) | A shared `ActivityDisclosureStyle: DisclosureGroupStyle` in `UI/Components` (new `ActivityRow.swift`). Header = `Row`-sm look: glyph column, title (or `ShimmerText` while running), trailing meta, chevron. Content clipped and revealed with a `.transition(.opacity.combined(with: .move(edge: .top)))` inside a `.clipped()` container, animated with `Motion.standard` (0.28, as the old move spring), nil under Reduce Motion. Use `DisclosureGroup(isExpanded:)` with this style for thinking, tools and the run, so VoiceOver gets the native expanded/collapsed trait. Needs its `#Preview` (closed, open, running) |
| D2 | Activity run (**"doesn't collapse fully"**) | Back-to-back steps (thinking, tool calls) form one run. A lone step is its own row. Two or more fold into one line: Layers glyph, "Thinking…" or the live tool's title (shimmering) while working, then "Thought · Used 3 tools", then "N failed" badge or total time. Closed by default; opening shows each step as a nested row (`message/ActivityRun.tsx`, `message/groupActivity.ts`). Back-to-back thinking blocks merge into one | Every reasoning part and tool call is its own row, always listed (`MessageView.swift:60-79`) | Group in Swift as pure layout: walk `turn.parts`, merging consecutive `.reasoning` / `.tool` into one run (as `groupActivity.ts`). A tool's view (`meta.view`) closes the run and shows after it. The run's words ("Thought", "Used %d tools", "%d failed") are localized strings. Durations come from Rust's `executionMs`. **Ask:** this grouping is presentation (which rows share a fold), not a data rule, so I'd keep it in Swift. Say if you want Rust to send runs instead |
| D3 | Thinking while live | Folded by default. Opened while thinking, the text is capped at 144 high and follows its newest line. Local servers add tokens · time · tok/s meta (`message/ReasoningBlock.tsx`) | Collapsed shows the latest line under the header. Opened, uncapped (`ReasoningBlock.swift:37-43`) | Drop the latest-line preview (the old app didn't have it). Open + live: `ScrollView` capped at `Layout.thinkingMaxHeight = 144` with `.defaultScrollAnchor(.bottom)`. Stats meta only if the Client streams them (not today, so leave it out) |
| D4 | Thinking glyph and words | Lightbulb glyph, "Thinking…" / "Thought" (`ReasoningBlock.tsx:45-46`) | Chevron only, "Thinking…" / "Thought" | `lightbulb` SF symbol in the glyph column. Chevron trailing (D1) |
| D5 | Tool row header | Glyph (or the MCP server's icon), verb + detail title, duration caption, Failed state badge (`tool-call/ToolCallBlock.tsx`) | Close, but body 13, an SF symbol switch inside the view (`ToolCallRow.swift:57-68`), no server icon | Use D1's header. The icon map stays in `ToolCallTitle` (chat-only). MCP server icon: if the Client has server logos (Rust "owns logos", commit 699ad249), use `LogoTile`. Otherwise the puzzle symbol |
| D6 | Tool body | "Output" block (label + mono 12, JSON pretty-printed, max 192 high, scrolls). "Parameters" as wrapped `key value` pairs, key muted, value primary, both 12 (`DefaultToolBody.tsx`, `ToolParameters.tsx`) | Output mono 11, Parameters as raw JSON mono 11 (`ToolCallRow.swift:70-83`) | Output: mono 12 on `Palette.raised`, radius block, max `Layout.toolOutputMaxHeight` (200 ≈ 192). Pretty-printing JSON is formatting: Swift `JSONSerialization` `.prettyPrinted` is fine. Parameters: a wrapping `FlowLayout`-style `Layout` or `ViewThatFits`. Simplest native: `Text` concatenation of `key` (secondary) + value (primary) joined by spaces. Keys come from `call.inputJson` decoded as a dictionary |
| D7 | Meeting results under a find | Meeting rows inside the tool's body (`MeetingResultsBody.tsx`) | Listed under the row, always visible (`ToolCallRow.swift:40-52`) | Move inside the disclosure content (the old app hid them when folded) |
| D8 | Hide tool activity | Filters tool calls out of runs (`PartsList.tsx:28`) | Same (`MessageView.swift:75`) | Keep, applied before grouping |

### Action bar

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| A1 | Bar | After a complete reply with text: a hairline (16 above, 12 below), then one row. On the left, the "Suggestions" label (or Suggestions / Sources tabs, or "N Meetings" / "N Web Search" buttons). On the right, icon buttons 8 apart. **Always visible**, not on hover (`message/AssistantActionBar.tsx:119-169`) | Only a borderless Copy at the left, no hairline (`MessageView.swift:102-111`) | `ReplyActionBar` (chat-only): `Divider` with padding `Spacing.large` / `Spacing.medium`, `HStack` with leading label or tabs and trailing kit `IconButton`s. Always visible, matching the old app and Messages / Notes. Hover shows each button's ground (kit already does) |
| A2 | Copy | Copy → check while copied (`AssistantActionBar.tsx:155`) | Copy, no feedback | Kit `CopyButton` (has the check and `Motion.confirmation`) |
| A3 | Read aloud | Speaker → spinner while preparing → stop square while speaking. Only where local models exist. The spoken chunk is highlighted in the reply (`AssistantActionBar.tsx:157-165`) | Missing | `IconButton("speaker.wave.2" / ProgressView / "stop.fill")` calling `client.speakReply(requestId:text:)` / `stopSpeech()` (both exist, `Client/BackendClient.swift:134-138`). Busy state in the view model. The spoken-chunk highlight needs word or chunk events from Rust. **Ask:** leave the highlight for later unless the Client already sends them |
| A4 | Save speech | Download glyph, spinner while saving, saved to Gallery › Audio (`AssistantActionBar.tsx:66-70`) | Missing | `client.renderSpeech(text:)` exists. Whether it also saves to Gallery is Rust's call: check during build. If it doesn't save, this needs a Rust/Client change (**ask**) |
| A5 | ⋯ details | A popover: model logo + name + day/time, then rows Speed (tok/s), Tokens (in → out), Cost (`AssistantActionBar.tsx:40-63`) | Missing | `IconButton("ellipsis")` + `.popover` with a logo header and `LabeledContent` rows. Data on hand: model, `createdAt`, `usage` (`ChatMessage+Content.swift:21`). Speed and cost aren't on the message: `listSessionUsage(sessionId:)` may have cost per reply (check). Show only the rows that have data |
| A6 | Suggestions placement | In the last reply, under the bar's "Suggestions" label: `Row` sm flush (highlight hangs outside the column), arrow-right xs faint glyph, up to 2 lines (`message/SuggestionsList.tsx`) | Below the conversation, body 13, `arrow.turn.down.right`, borderless buttons (`ChatView.swift:127-140`) | You said suggestions are fine. I'd still move them under the last reply's bar (same rows), so the bar has its left label. **Ask:** move them, or leave them where they are |

### Composer

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| C1 | Frame | `bar` surface (blur, shadow), radius 12, 16 side / 8 vertical outside padding (`ChatInput.tsx:337-346`) | Same ground, radius and shadow. 24 below it (`ChatView.swift:38`) and 24 at the sides | Bottom `Spacing.medium` (12; old 8 plus the shell's edge), sides `Spacing.large` so it lines up with the message column (L1) |
| C2 | Text | Reading 14, padding 12 / 12 / 4, min 36 (`ChatInput.tsx:283-298`) | Same (`ChatComposer.swift:24-32`) | Matches. Keep |
| C3 | Controls row | 12 sides, 8 bottom, 2 gap. Order: +, model, tools, thinking, context ring … mic, end button in a 28 slot (`ChatInput.tsx:320-333`) | 8 sides (`ChatComposer.swift:50`). No tools picker, context ring or mic | Sides → `Spacing.medium`. The tools picker, context ring and mic are parity features (P105, P106, P162), not look. Out of scope here unless you want them in this pass |
| C4 | Placeholder | A random hint from a rotating set, one per chat (`ChatInput.tsx:42,147`) | Fixed "Type @ to add meeting context" | P091: pick one per view model from a localized list (as `greetings`) |
| C5 | Attachment chips | Kit `AttachmentStrip`: thumbnail or icon, name, ✕ | Capsule on `fill` (`ChatComposer.swift:73-93`) | Shares a `ContextChip` with L5. Thumbnails are P099 |
| C6 | End button | Stop (danger, filled square), Record (red dot), Send (copper arrow), morph between them with the pop spring (`ChatInput.tsx:306-310`) | Same three, swapped with no transition (`ChatComposer.swift:95-113`) | `.contentTransition(.symbolEffect(.replace))` on the glyph, with the tint animated by `Motion.quick`. Check that `RoundButton` takes it |

### Scroll and motion

| # | Area | Old | New | Fix |
|---|---|---|---|---|
| S1 | Follow | Opening a chat lands at its end. A new message scrolls into view once (smooth). Streaming text is **never** followed; the user scrolls freely (`ChatShell.tsx:169-189`) | `.defaultScrollAnchor(.bottom, for: .sizeChanges)` pins to the bottom while streaming (`ChatView.swift:100-101`) | Keep `.defaultScrollAnchor(.bottom)` for the open. Drop the `.sizeChanges` anchor. Hold a `ScrollPosition` and call `position.scrollTo(edge: .bottom)` in `onChange(of: model.turns.count)` with `Motion.standard` (macOS 15+, checked in Apple docs) |
| S2 | Jump to bottom | Round arrow-down button centred over the bottom edge, shown whenever the view isn't at the end (`ChatShell.tsx:31-39,245`) | Missing | `onScrollGeometryChange(for: Bool.self) { $0.visibleRect.maxY >= $0.contentSize.height - threshold }` → `isAtBottom`. Overlay a kit `RoundButton("arrow.down")` at the bottom, `.transition(.opacity)`, tap → `position.scrollTo(edge: .bottom)`. Add `Layout.atBottomTolerance` |
| S3 | Disclosure motion | Move spring 0.28, no bounce. Reduce Motion: a 0.16 fade (`config/motion.config.ts:18,35`) | `Motion.quick` 0.18, no height change | `Motion.standard` (smooth 0.28) through `.motion()` / `Motion.animation(_:reduceMotion:)`. The kit already turns this off under Reduce Motion |
| S4 | Composer glide | Shared element from the landing to the bottom (`ChatShell.tsx:250-255`) | `Motion.emphasized` on `isLanding` (`ChatView.swift:43`) | Matches in spirit. Keep |
| S5 | Empty chat and loading | "Start a conversation..." note; loading pane (`ChatShell.tsx:198-219`) | Landing page; `.loading(model.isLoading)` | Matches the design doc. Keep |

## 3. Where each change lands

| Change | Shared kit (`UI/`) | Chat only (`Features/Chat/`) |
|---|---|---|
| Markdown rhythm (T2–T9) | `MarkdownStyle`, `MarkdownView`, `CodeBlockView`, `Typography.inlineCode` / `monospaced` → 12 | — |
| Shimmer (H4) | `ShimmerText`, `Motion.shimmerPeriod` | — |
| Working light (H2) | `LogoTile(working:)`, `Motion.workingRingPeriod`, `Layout.workingRing`, AI accent colour in `Palette` if missing | Header uses it |
| Disclosure row (D1) | New `ActivityDisclosureStyle` (+ `#Preview`) | Thinking, tool and run rows use it |
| Run folding (D2), thinking cap (D3) | `Layout.thinkingMaxHeight` | `MessageView`, new `ActivityRun.swift`, `ReasoningBlock`, `ToolCallRow` |
| Spacing (L1–L3, C1, C3) | `Layout.turnGap` 32 → 16, `Layout.bubbleMaxShare`, `Layout.quoteRule` | `ChatView`, `MessageView`, `ChatComposer` |
| Chips (L5, C5) | New `ContextChip` (+ `#Preview`) | Bubble and composer use it |
| Action bar (A1–A6) | Reuses `IconButton`, `CopyButton` | New `ReplyActionBar.swift`; read-aloud state in `ChatViewModel` |
| Scroll (S1–S2) | `Layout.atBottomTolerance` | `ChatView` |
| Design doc | `docs/design-system.md` §4–6: turn gap, mono 12, disclosure motion, working ring | — |

Tests (per `docs/testing.md`): no Swift test for layout. One view-model test is worth having: read aloud toggles
speak ↔ stop and calls `stopSpeech` (a user-visible bug if it got stuck). New and changed kit components get their
`#Preview`. Snapshot PNGs stay uncommitted until you approve them. I'll prune any chat test that only checks a mapping.

## 4. Questions before building

1. **Run folding in Swift (D2).** Grouping back-to-back steps into one fold is layout, so I'd keep it in Swift. OK?
2. **Reply logo (H1).** Look the logo up from Rust's model choices in the view model, or have Rust put it on the message
   (a Client/Rust change, not mine)?
3. **Read aloud (A3–A4).** Build speak/stop now and leave the spoken-word highlight and Save speech for later if they
   need Rust work?
4. **Suggestions (A6).** Move them under the last reply's action bar as in the old app, or leave them where they are?
5. **Parity features out of the look pass.** Tools picker, context ring, mic, citations drawer, progress %: leave them
   for a later pass?
