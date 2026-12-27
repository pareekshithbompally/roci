# Design system: the Mac app

How UI work is done (HIG, process, layout, states and loading, motion, the done checklist) is in `docs/UI.md`: read it
first. This file is the catalogue it points to.

The old app's design (`legacy/web/src/styles/tokens.css`, `tailwind.config.js`, `shared/ui/*`), ported value for value
to Swift. Every view takes its colours, sizes, type and motion from `app/Sources/UI/Theme` and is built from
`app/Sources/UI/Components`; no literal value appears in a view. A screen is built from components, never styled in
place. Approved before any further UI is written.

## 1. Principles

- **Quiet by default.** Content first; controls recede (secondary grey) until hovered or needed.
- **One weight of chrome.** Hairline borders, one soft shadow, no heavy fills. Nothing is "fat": controls are the
  macOS sizes below, padding is the 4-point scale.
- **Copper means the app.** Copper is used for the mark, the glow, the Mac's main action (Send) and focus; never as
  decoration on ordinary controls. An iPhone's main action is black in light mode and white in dark (`mainAction`).
- **Native behaviour, Roci's look.** SwiftUI and macOS for behaviour (menus, keyboard, focus, accessibility); the
  tokens below for the look.


## Mac and iPhone (ADR 0030)
- One name, one API: a screen writes `SearchField`, `MenuButton` or `TokenField` and never asks which system it is on.
- Where the two differ, the kit has two files: `Name+Mac.swift` and `Name+Phone.swift`. A part only one system has is left
  out of the other's build whole.
- iPhone type is iOS's own text styles, so it follows the reader's text size. Touch targets are at least 44 pt.
- The iPhone app (`Features/Phone`): Chats is home. Its large title shares a line with Search and Settings, and with two Macs or more
  the menu of Macs before them and the open one's name under the title. A switch stays where it was made; at the bottom,
  `AskBar`: a field that opens a new chat, and the mic on glass. Dictations has the same bar in the same place, its field for
  searching (`SearchBar`). Dictations and Gallery stand over the chats. A chat, an artifact, Search,
  Dictations, Gallery and Settings push over it. Gallery is `PhoneGalleryView`: a switch for Images, Audio and Artifacts, images
  three in a row, the others as `DatedRow`s on cards, all by day. A page only the Mac has says so.
- The welcome page is the app's colours from the top (`ColorSweep`), then the mark, one headline, one quiet line and Get Started, centred; pairing is the sheet it opens.
- Every iPhone list and form is `groupedCards`: the system's cards, 16 between them. Glyphs are 28 in every list and menu; a
  button at a row's end is `.pill`; what is done or chosen is a green `DoneMark`, with no word beside it.
- Every iPhone page stands on one ground, the system's behind grouped lists, and what matters stands on its card: a list's
  rows, a sent message, the composer, a reply's code and cards. The tokens say so (`page`, `raised`, `bubble`), never a screen.
- Every iPhone page but home has the small title that never moves, so the `StatusLine` under it stands in one place.
- A chat names its model once, not over each reply. Mac: in the composer. iPhone: under the title, and the composer has its logo
  alone, which opens the same menu. A `TurnLabel` says where the model changed; Turn Usage has each reply's own.
- An iPhone chat is its own design, not the Mac's made small. A new chat is an empty page: no mark, glow or greeting. The
  composer (`ComposerRows`) is one line at rest and opens, with the model in it, when tapped; sending, or a tap outside it, puts the keyboard down.
  Last stand the mic and one round button (`ComposerAction`): the wave talks while the box is empty, Send once it isn't, Stop
  while a reply comes. Dictating and talking then look as on the Mac (`VoicePill`, `VoiceStage`).
- Where the work runs is said only when it isn't the Mac: one quiet line over the words, "On this iPhone" or "Mac lost. This iPhone will finish."
- Every `BottomSheet` opens at half the screen and pulls up to all of it. It is never fitted to what it holds: that is measured
  only once the sheet is on its way up, so it would jump.
- An iPhone composer grows to 6 lines, the Mac's to 10 (`Layout.composerMaxLines`); then it scrolls.
- On the iPhone what a chat opens, opens in `BottomSheet`: + (`MenuSheetButton`), the reply's work (`ActivitySheet`), its sources
  and usage. Each row that has more is a page inside the sheet; nothing unfolds in the conversation.
- An iPhone list row is `DatedRow`: one line cut with …, its time quiet at the end. A search's row has its excerpt under it. A dictation's
  whole text opens in `BottomSheet` as `WholeText`, with Copy.
- Behind an iPhone row are `SwipeButton`s: Delete red, the others grey. A chat's page has the same Rename and Delete under ⋯.
  What needs the Mac while it is away says why when it is tapped; it is never just grey. A copy is felt, and its row says Copied.
- Delete and Rename ask in an alert on the iPhone: a confirmation dialog there points at the view it is on.
- Under an iPhone reply: Copy and ⋯ at the right end, then the next questions as plain lines. Holding a sent message offers Copy, Select Text, Share.
- While the Mac can't be used, one `StatusLine` stands under the title (`connectionNotice`), with no box: the crossed mark,
  one line, one word to press. `ConnectionProblem` alone decides it, words it and says what helps. It shows after 2 s, and as
  the Mac comes back its mark loses its cross before it leaves. Send waits; typing, reading and copying don't. A chat or
  artifact that isn't here shows the large mark instead, never both.
- The iPhone's Settings has one row for reaching the Mac from anywhere, Away from Home. The Mac's own line says how it
  is connected now. The row says Works only after the iPhone has really reached the Mac through Tailscale
  (`AwayViewModel`). Its sheet lists the three things that must be true, each with a live `.step` mark. The Mac's pane
  says what is left to do on the Mac.
- An iPhone icon is the text's own black or white; in a row it stands on a grey tile. A step has its own mark: a ring, a spinner, a green tick or a red exclamation mark.
  Colour always says something: copper is for the mark, the voice, what is running, a switch that
  is on and links, never a button's ground; green is connected or done; red deletes. A brand's logo keeps its own colours.
- Dictating on the iPhone: the mic, on glass, is at the bottom right of Chats and Dictations. It opens a `BottomSheet` with the
  words (`SpokenWords`) over `DictationBar`, then all of the words to copy. Dictations the Mac hasn't got yet stand first in
  Dictations. One mark by Chats' buttons, there only while something is under way, opens the Activity sheet.
- The keyboard is one height whatever it shows, known before it opens and a little lower than iOS's own, with its one key colour: the ship at rest on the voice's
  line, over four rows of keys; or, dictating, how long it has listened over `DictationBar` in the keys' place, while the words go
  into the text being written as they are heard. Pressed, the ship
  flies off the top. Once something is typed the ship stands at the right and up to three words are offered beside it: the one that
  goes in by itself on a capsule, the letters as typed in quotes. Why it can't dictate stands in the line's place until something is typed.
- The welcome page has one filled button, Get Started (`pageAction`); under it, alike in width and on clear glass, Dictate on This iPhone and Try a
  Sample; then the links Privacy Policy and Support. The sample keeps a `StatusLine` over Chats that says so, with Leave.
- After pairing, one `BottomSheet` names the AI companies the Mac uses: Continue or Not Now. It comes back only for a new
  company, or when something is sent after Not Now.
- Setting up is one sheet: the models, then the microphone and the keyboard, each with its button until it is done. Once a
  model is here the others leave. Apple Speech is first, with the waveform tile.
- Settings' header has the open Mac's name with a chevron (`ComputerMenu`): the paired Macs, the open one ticked, each with when it
  was last connected, then Pair Another Mac…, the welcome page's own camera sheet. Switching stays in Settings. The last button removes the open Mac.
- What was said for a removed Mac stands in Dictations under Mac Removed, after what waits for the open one.
- Settings › Dictation, in order: In Roci (a fact: it uses the Mac, and its model), On This iPhone (the same model rows), Words
  (Custom Vocabulary: the Mac's list, read any time, changed only with the Mac), Keyboard.
- A speech model's row says what it will write for you: your languages, two by name and the rest counted, or its one language with
  "only". Until it is here it says what it knows and its size, with Get. Every model that is here opens the same page
  (`SpeechModelPage`): use it, its script if it has one, Languages You Speak, More Languages. The list, its order and its
  words are the Mac's own (`LanguageLists`, `PersonalizationWords`), as the choice is one for every model.
- Acknowledgements lists only what that app includes, each group with its line. A project opens its licence in the app: a page on
  the Mac, a bottom sheet on the iPhone (`AcknowledgementText` in both), its website one tap further.
- Pull to refresh is `glyphRefresh`: the mark hangs from the list's edge and moves with it, stretches and fills with copper as it
  is pulled, and is thrown off the top, turning about its length, the moment the finger lets go. With Reduce Motion it fades.
  Taps are felt through `Haptic`.
- iPhone type is iOS's own text styles. What stands beside text grows with it: `@ScaledSize` for a control (to `controlGrowth`),
  `glyphColumn` for a leading glyph. A name in a list takes two lines before it is cut.
- An iPhone code block always has its bar, with Copy in it; a formula too wide to fit fades at the right while there is more.
- iPhone parts are the system's: `Menu`, sheets where the Mac has popovers, and `UITextView` under the token field. Code
  is shown uncoloured there: the highlighter is Mac only.

## 2. Colour (roles; light / dark)

| Role | Light | Dark | Used for |
|---|---|---|---|
| `page` | Mac #FFFFFF; iPhone `systemGroupedBackground` | Mac #161616; iPhone the same role (black) | Chat, screens, the side pane |
| `sidebar` | #F6F6F6 | #080808 | The sidebar |
| `raised` | Mac #FAFAFA; iPhone `secondarySystemGroupedBackground` | Mac #242424; iPhone the same role | Cards, popovers; on the iPhone the composer and user bubbles too |
| `bar` | #161616 at 6% | #242424 at 82%, blurred | The composer and floating bars |
| `layer2` | Mac #F2F2F2; iPhone `systemGray5` | Mac #2E2E2E; iPhone the same role | Chips, key caps; the Mac's user bubbles |
| `primaryText` | #161616 | #EFEFEF | Text (dark a touch under white, so it doesn't glow heavy) |
| `secondaryText` | #5C5C5C | #AEAEAE | Icons, labels, placeholders |
| `tertiaryText` | #808080 | #808080 | Times, section labels |
| `hairline` | black 10% | white 10% | Borders, dividers |
| `hover` | black 4% | white 6% | Hovered row or control |
| `pressed` | black 8% | white 10% | Selected row, pressed control |
| `copper` | #B4532A | #E39B4A | Accent, focus |
| `mainAction`, `onMainAction` | `page` on copper (Mac) or on `primaryText` (iPhone) | the same roles | The one filled button and what stands on it: Send, Done, Get Started, a card's yes |
| `recording` / `failure` | #F1484F | #F17471 | Record dot, errors |
| `success` | #198B43 | #6BD586 | |
| `warning` | #CB9F34 | #F2CF76 | |
| `info` | #24796F | #5CC2B4 | |

Brand: ship light #E8925A, ship shade #A9461F (the mark). Glow (still): copper-500 20%, copper-400 16%, copper-600 16% (dark;
light ×1.6). Dot ground: `dotRest` black 12% / white 10%, `dotLit` copper-500 / copper-300, brighter than the accent. Shadow `bar`: white 12% hairline ring + black 25%, radius 10, y 2.

## 3. Type (SF Pro, macOS sizes; size / line height)

| Style | Size / line | Weight | Used for |
|---|---|---|---|
| `caption` | 11 / 14 | regular | Times, badges |
| `callout` | 12 / 16 | regular | Secondary lines, thinking, tool rows |
| `body` | 13 / 16 | regular | Controls, sidebar rows, menus |
| `section` | 13 / 16 | semibold | Group headings |
| `prose` | 14 / 22 | regular | Replies, the composer, user bubbles; semibold (`proseStrong`) for a chat card's title |
| `title3` | 15 / 20 | semibold | Markdown h1–h2, card titles |
| `title2` | 17 / 22 | semibold | Screen titles |
| `title1` | 22 / 26 | semibold | |
| `greeting` | 26 / 32 | semibold | The landing greeting |

**Tracking:** every style but code gets +0.2 pt (`Typography.tracking`, applied in `.font(TextStyle)`). macOS tightens SF Pro
by size (−0.15 pt at 14, HIG tracking values); this offsets it so text reads open, as Claude's does.

## 4. Space, size, shape

- **Spacing** (4-point): 2, 4, 6, 8, 10, 12, 16, 20, 24, 32.
- **Controls:** xs 24, sm 28, md 32, lg 36 (height of icon buttons, rows, chips).
- **Icons:** xs 14, sm 16, md 20, lg 24, xl 40.
- **Window:** opens at 1200 × 780 (`Layout.windowWidth`, `windowHeight`), then as macOS restores it; never under
  900 × 600. The floor sits beside the page (`RootView`), never as a frame round it, so the window still grows as the
  side pane opens and nothing is cut off.
- **Toolbar and menu icons (one rule, `systemIcons()`):** macOS colours them: the text's colour, and white on the
  highlighted row. The window's copper tint never reaches them, and none is given a colour of its own, Delete included.
  It goes on the items (a button, a toggle, a menu), never on their label, where a menu ignores it.
- **Toolbar glass:** a toolbar item is a plain system button or menu with a `Label`; macOS sizes its glyph and its Liquid
  Glass. A kit button (`IconButton`) never goes in a toolbar: its own size makes the glass narrower than its neighbours'.
  A page's actions are icons, named by their tooltip, so they share one capsule: Edit is `pencil`, ⋯ has no arrow. Only
  Cancel, Done and Save are words.
- **Row glyphs (one rule, in `Glyph`):** every row's leading glyph sits in one column, `IconSize.rowGlyph` (20), so
  titles line up whatever the symbol's shape. A list draws all its glyphs in one style, chosen by its kit component,
  never by a screen:
  - **line** (`Row`: app sidebar, ⌘K palette; native menus through `MenuOption(systemImage:)` or `MenuIcon`, never a tile; a brand
    keeps its logo tile): an SF Symbol in the row's own font and weight
    (`.imageScale(.medium)`), grey, so it balances with its title as SF Symbols are designed to;
  - **tile** (`SettingsRow`, the Settings sidebar): a rounded tile like the panes' art, as System Settings does. A
    symbol becomes a `SymbolTile` (copper on `tileGround`), a logo keeps its `LogoTile`, pane art fills the column.
- **Rows:** sidebar and menu rows `md`: min height 32, padding 4 vertical / 10 horizontal, row-glyph column + 8 gap, radius 6.
  Content rows `sm` (thinking, tools, suggestions): min height 28, callout. Settings rows: min height 44, row-glyph column (tile style), gap 10.
- **Radius:** small 6 (rows, chips), block 8 (code, tables, tool output), card 12, sheet 16, bubble 18, composer 12.
- **Layout:** chat column 680 (about 95 characters of prose a line), sidebar 260 (min 220, max 360), section gap 24, popover 240–340 wide.
- **Width class (one rule, in `WidthClass`):** a chat, a list page or the side pane measures its own width
  (`measuresWidthClass`): under 560 it is `compact` (a 20
  gutter; a grid shows three tiles a row, the Calendar fewer days), else `regular` (a 24 gutter). A chat changes nothing but
  the gutter: the same controls, words, text size and motion at every width. Every margin to a view's edge is its class's `gutter`, never a number of its
  own; on iOS the class is the system's horizontal size class. Trailing facts on a row (a time, a count) never wrap or
  shrink, and their digits are even; only the title truncates.

## 5. Components (`UI/Components`)

| Component | Spec |
|---|---|
| `Row` | 32 min, 4/10 padding, row-glyph column (line style), 8 gap, radius 6; hover `hover`, selected `pressed`; body type |
| `IconButton`, `IconButtonStyle` (`.icon`), `BoxedSymbol` | control sm (28) square, radius 6; secondary until hovered. The style dresses any one-symbol button the same (a `MenuButton`'s ⋯). Its symbol draws at `IconSize.glyphType` (13) and never outgrows `IconSize.glyphBox` (15): a bigger one is scaled down, a small one (✕, ‹) is never scaled up. A row ending in one trims its margin by `Control.iconInset` |
| `ActivityButton`, `ActivityRow`, `ActivityMark` | Live work. The button at the sidebar's foot: the leading task's mark on a 28 Liquid Glass circle tinted in its colour; a live recording is listed but never leads it (its row in Recents and its dock show it, one red mark per place; Stop is never red). A row: mark, then title, detail and bar, then buttons, centred on one line. One mark for both: the task's symbol and `symbolActivity` (a meeting's step takes its phase's, as in State marks), pulsing while it runs, still under Reduce Motion; never a spinner |
| `Chip` (composer menus) | control sm height, 8 horizontal padding, body type, optional icon xs and chevron; hover `hover` |
| `ChoiceMenu` (popover) | `raised` ground, radius 12, rows as `Row`, section labels caption tertiary, check in copper |
| `Composer` | `bar` ground, radius 12, hairline, shadow `bar`. Text: prose, padding 12 top / 12 sides / 4 bottom, min 36, grows to 10 lines. Controls row: 12 sides, 8 bottom, 2 gap, controls sm (28). The text is a `TokenField`: "@" anywhere, or "/" first, offers what to use (`ReferencePicker`), its groups named and marked as their own pages are: Knowledge is the kept files, and a skill has a symbol of its own (`SessionSymbol.skill`). Leading: + (Add Context…, files, screenshot, meetings, Tools ▸). Trailing: model ▾ (Thinking Level ▸ and context in its menu), ring at warning only, mic, Send (copper; greyed while empty) ⇄ Stop. The same in a chat and an Ask panel, at every width: only a long model name shortens. While dictating it closes from its bottom edge to one 44 pt row (`VoicePill`) that never holds text, and opens the same way |
| `ComposerBox` | The composer's surface and its two faces: text and controls, or the voice row with the spoken words over it. It owns the closing and opening, the words' landing and every size in them; a chat only passes what each part shows |
| `VoicePill` | The composer while voice is on: ✕, the Horizon line, Stop and Send, on the composer's surface, 44 high (`Layout.voiceRow`). No words, clock or model name; the line's tooltip and VoiceOver name the state. A button that is away keeps its place, so the line never moves |
| `VoicePill` in a conversation | The same row (`init(conversation:)`): ✕ ends it, the form folds, then Mute and Show the voice view. |
| `HorizonView` (`folds`) | Dictation's line never folds. In a voice conversation the line is the user's (copper, grey while muted) and the ring is Roci's: on Roci's turn the line rolls from the top into a turning ring of silk, with no light around it, teal while it thinks and sand while it speaks, when it bounces with the voice (`HorizonRoll`, `HorizonRing`, tokens in `Horizon.Fold`), never taller than the row's 44. It lands at the bottom before it opens. 30 frames a second. Reduce Motion: the line or the ring, still. |
| `VoiceStage` | A voice conversation's full view, over the chat's own area only: the user's bubbles and Roci's words alone (while a question is heard `HeardWords` widens its bubble to `voiceBubbleMaxShare`, then adds lines; the right edge stands still, the words glide with the left edge as one, and a new word fades in once there is room for it), with no model, logo or actions (the chat shows those), held to the bottom, every change one glide (`lines`), older ones fading out at the top, what waits for an answer, the form at twice the row's size, its state in words, then Mute, Show the chat and End. Esc shows the chat; the conversation goes on. |
| `TurnLabel` | The quiet line over a chat's turn: "Voice conversation · 3 questions · 2 min" where one starts, "Now using GPT-4.1" where the model changed |
| `LogoLabel` | A logo and its name on a control. The logo alone where the name stands elsewhere; the name alone without a logo |
| `SpokenWords` | The words over that row, as plain text on the page: no box, border or background, the row's edges their limits. Prose, 14/22, 12 margins, as the box sets it. `LiveWords` inside: each word fades in whole, at a steady pace, settling ones faint. What was typed before comes first. Up to 6 lines, then it scrolls and older lines fade out at the top; scrolled back it holds still, and follows again after 2 s. The conversation ends above it. "Didn't catch anything" or why it failed takes its place for a moment |
| `TokenField` (`TokenText`, `TextToken`, `TokenEditor`) | A growing text field whose sentence can hold tokens, on the system text view: typing, undo, spelling, dictation and input methods are macOS's. A token is one character: its line symbol and name on `pressed`, radius 6, as high as its line, never copper, cut in the middle past `Layout.chipMaxWidth`. It knows a name and a symbol, not what they stand for; it reports the "@" or leading "/" word being typed, a click in its text, and each key its owner may take first. With `catchesTyping` it is where typing goes: a letter, number, symbol or paste that nothing else in the window took lands in it, the first one included (`TypingCatcher`, last in the window's responder chain); Space, arrows, Return and shortcuts never do. Typed over read-only text, selected or not, they land in it too (`ReadingTextView` passes a paste on) |
| `clickArea(_:)`, `onClick(outside:)` | Views that count as one place to click, such as a box and the list floating off it, and what a click outside them does; the click still does what it does |
| `MenuButton`, `MenuEntry` | The Mac's own menu (`NSMenu`, in `NativeMenu`), for a menu with switches: flipping one keeps it open, where SwiftUI's `Menu` always closes. Entries, each led by its `MenuIcon` (a line symbol or an app's icon): an action, a switch, a submenu that opens beside its row with its state under its name ("3 of 4 on", "Off"), a section, read-only figures (`facts`, drawn as `FactsPanel`), a divider. macOS does the highlight, keys, Esc and screen edges; a switch row is drawn at its rows' sizes (`Layout.menuRow`…), in copper, since the system switch turns grey in a menu. Used by a reply's ⋯ and the composer's + menu (`AddMenu`): Tools ▸ (`ToolsMenu`) lists Web Search, then Roci, Create, Apple Apps and each connected MCP server, each led by All Tools (on while any of its tools is). Every other menu stays SwiftUI's `Menu` |
| `Bubble` | `layer2`, radius 18, prose, padding 8 / 14 |
| `Disclosure` (thinking, tools) | `Row` sm; chevron xs rotates 90°; whole row clickable; content callout secondary, indent 16 |
| `CodeBlock` | `raised` ground, radius 8, monospace 12.5, a header only to name its language, copy on hover in the top right |
| `MarkdownTableView` | Header on `layer2`, rows alternating `page` and `raised`, a hairline edge, radius 8; cells wrap; columns set once from the header and first row; wider than its column it widens, centred, into the page's room (`pageOutset`), then scrolls sideways with the first column held |
| `ListPopover`, `ListPopoverRow`, `listPopover(isPresented:)` | The one popover of rows (the activity tray, a reply's sources): title, one action, rows that hug up to six, then scroll; groups led by a `SidebarSectionLabel` (a reply's sources by kind) |
| `PagePlace`, `keepsPlace`, `holdsPlace` | Where a page was left, kept by its model: it opens there again, by its offset or, where rows are uneven (turns), by its top row; a conversation with something newer opens at its end |
| `BubbleLayout` | A sent message at the trailing edge, at most `Layout.bubbleMaxShare` of the width, sized in the layout pass |
| `KeyCaps` | caption, `layer2`, radius 4 |
| `AppMark`, `LandingGlow` | Mark xl 40 on the landing, sm 16 in the sidebar header |
| `dotGround()` | The Ask panel's ground: dots 1.5 wide every 12 (`Dots`) in `dotRest`; a glow in `dotLit`, 60 in reach, drifts after the pointer on a soft spring; each dot it passes lights at once, a little larger, and cools by itself, so a quick move leaves a trail. It draws only while something moves or cools. Applied by the shell around an Ask chat, never inside `ChatView`; the page chat has none. With Reduce Motion the glow stays right under the pointer, with no drift or trail |
| `Glyph` | What leads a row or menu item: an SF Symbol, a logo, art or the mark, drawn in the list's style (line or tile) in the row-glyph column |
| `SymbolTile` | An SF Symbol on a rounded tile: a Mac Settings row's in the panes' art style (copper on `tileGround`), an iPhone row's in the text's colour |
| `ColorSweep` | The banner's colours from a page's top edge, fading out: under `PageBanner`, and on a welcome page |
| `WelcomeHeader`, `welcomeGround()` | The first page on the Mac and the iPhone: the mark (`IconSize.hero`), one headline and one quiet line, on the page with `ColorSweep` from its top edge |
| `LogoTile`, `Art` | The old app's pictures in `UI/Resources/Art.xcassets`: brand logo tiles (`BrandLogo` picks one), pane art in light and dark, coding agents' marks |
| `IconButton` tones | neutral (info, more: secondary until hovered), accent (copper: Download), destructive (red: Delete, in a confirmation). A list row carries no action icons: its actions are its right-click menu, its keys and its details popover |
| `CopyButton` | Copy in place of a toast: the icon (or titled) button shows ✓ Copied for a moment. Its text is given, or read when clicked (a section Rust writes, as Copy Section); nothing to read copies nothing. Its mark (`CopyButton.symbol`) leads any menu row that copies when picked |
| `ModelCard` | A model's card from its info button (`modelCard(isPresented:)`, the one approved popover): logo, name, repository, facts, its Hugging Face link, its actions |
| `FlowLayout` | Chips in a line that wraps (a meeting's people and projects) |
| `GraphCanvas` (`GraphLayout` places it) | Things and their links as a map in one Canvas (People): colours from `Palette.categories`, size by how central; a click lights what a point touches, a double-click opens it, drag moves, pinch zooms, a double-click on the ground shows it whole; names that would overlap wait for a zoom |
| `WeekGrid`, `EventBlock` | The Calendar tab's days as Calendar.app draws them: week number, day headers (today's date in `today` red), an all-day strip when needed, hours with the now line, events in their calendar's colour side by side where they overlap; an event opens its `DetailsPopover` |
| `DetailsPopover`, `detailsPopover(isPresented:)`, `InfoButton` | An item's details beside it, as Calendar and Reminders show them (approved 2026-12-10): title or full text, its own content (a player, a call row), facts as label–value rows (`FactRows`, a long value wraps), its actions in one line (`DetailsActions`: the first in words, the rest as symbols with tooltips, Delete last in red); the system popover's glass and motion, a sheet on iPhone. Opened by a click on its row, the row's ⓘ (fades in on hover or selection) or Return; it always pops out from the ⓘ, which a row is given as its `RowDetails`. Every list uses it; nothing expands inside a list |
| `ActionCard` (`ActionCardPlace`) | Something to approve or its outcome: icon, title, rows, then its choices. `.composer` while it waits: the composer's floating surface, right above it, "N more waiting" in its header. `.reply` once answered: the outcome in words, Undo and Open |
| `ItemAction` | One of an item's actions, symbol and words: the same in its context menu, its ⋯ menu and its details popover. Every item action uses it |
| `DatePickerButton` | A toolbar button (`calendar` symbol) that opens a month to pick a day from, Calendar.app's mini month, in a popover (approved 2026-12-10); picking a day closes it: the Calendar tab's Go to Date beside ‹ Today ›, whose Today stays in place, greyed while today shows |
| `anchoredPopover`, `AnchoredPopover` | The one route to SwiftUI's popover, which every approved popover above takes (lint `design_native_menus` allows `.popover` only here). It keeps SwiftUI's popover type inside the kit: Xcode 27.2's SDK doesn't export it, so an optimised (Release) build that named it elsewhere fails to link (swiftlang/swift#92850) |
| `SettingsChoiceRow` | A settings row pressed to choose it: a control before it that acts without choosing (play a voice), title, detail, and a copper check on the chosen one, its room always kept. Its `failure`, like a `SettingsRow`'s and a `SettingsLink`'s, is a red line in place of the detail. A `SettingsSection` of hundreds is `isLong`: rows are drawn as they scroll into view. |
| `PaneHeader`, `SettingsPage`, `SettingsSection`, `SettingsRow` | A pane: header card (art 64, name, description), then sections of 44 rows; switches copper (`settingsSwitch`), menus neutral (`settingsMenu`). A page drilled into has its title in the toolbar beside Back. A drilled-into page with nothing to set passes `empty` (a `ListNote`), centred on the page; one with a long list passes `pinned`, its search and filters, which stay under the toolbar as the rows scroll. A group with nothing to show has no title either. A row that opens a sheet ends in a button (**Edit…**, **View…**); a chevron means a page |
| `SettingsTable`, `EditableList` | Every table in Settings, as System Settings draws one: its column headers, then only the rows it has (no stripes, no filler rows, nothing printed over them), scrolling past 10 on a page or 4 in a sheet. `EditableList` adds + and − under it; empty, it is the headers and + −, with an optional button at the end of that bar (Import…) and a right-click menu for its rows. − asks before it deletes a saved thing, and is off for a row that can't go. A list that can't be added to says why it is empty in a line under the headers. A page with one table doesn't repeat its title over it |
| `SettingsTextRow`, `CommitField` | Words the user writes sit on the card itself, full width, growing as typed (`.plain`); keys and addresses keep a box (`.bordered`). Both save on Return, on leaving the field and on leaving the page |
| `ListPage`, `TileGrid` | A list's or a grid's body (`placeholder: .tiles`), a screen's or an item page's tab (`width: .reading`): rows or a `TileGrid` in `PageGroup`s in the page's column; loading, failure, and empty or no match as `EmptyState` centred. Its count, filters and search are its surface's (`pageSurface`) |
| `ItemRow` (`RowLayout`, `RowFact`, `RowSymbol`) | **The one row of every page**: a 20 glyph (a grey line symbol, a file icon, a tick or a play button), title, context, one fact, when. From 720 one line, 32 high: the title two thirds of the room it shares with its context (half on Routines), the fact 148, when 136 and trailing. Narrower, two lines, 44 high: when ends the first (the fact, if there is no when), the fact the second. The ⓘ stands right before when, so rows end on one edge. On one line the title ends at its own column: a context it lacks leaves its place empty, so a list's columns stay in line; a context reaches over a missing fact. The fact is words, or a `StatusBadge` only for a state that needs seeing (running, waiting, wrong, off), never for On or Ready. Its glyph and its end sit on the page's edges; its ground reaches 10 past them. No column titles. It lays out at most 300 characters of its title; the full words are in its details |
| `SplitColumns` | Two columns of a wide page (the Overview): what matters now, five eighths, beside what can wait; under 840, or with one side empty, one under the other |
| `PageBanner` (`PageSurface.banner`) | Heads an item page (a person, a routine, a meeting): a 72 glass `NameBadge`, the name in `title1`, one line, and the faces it is with. Its colours (`Palette.banner`, a still `MeshGradient`) run to the window's edges behind the toolbar and fade into the page. Scrolling (`Layout.bannerTravel`) fades them out, then the name moves to the toolbar. The page has no subtitle. Lists, chats, documents, images, artifacts and Settings have none |
| `NameBadge` | Who or what it is about: a person's initials in a circle, anything else's symbol in a square. 24 in a row, 32 on a card, 72 on a banner; grey, glass on a banner, a wash of a tint on a suggestion. `NameBadges` is a few of them, then how many more |
| `ItemCard`, `CardGrid` | A person or thing as a card (People): badge, name and when; the one thing to know, two lines kept so cards stand level; its counts, late ones in red. As many of at least 260 as fit, 12 apart |
| `StillPage`, `pageNotices()` | A page with nothing to scroll (an empty tab), its banner still on top; the notices of a whole page, under its banner on every tab; a live page holds them under the toolbar as it scrolls |
| `PlayButton` | A recording's row glyph: play or pause, its progress running round it once loaded |
| `CheckCircle` | A to-do's tick, as Reminders draws it: an open circle, filled copper with a check once done |
| `ActionRole`, `.action(_:)` | An action button's prominence, one rule app-wide: one `.primary` per surface (filled, `mainAction`), others `.secondary` (bordered); always regular size — `small` is for dense lists only. An iPhone page's own large buttons are the same two on glass: `.pageAction(_:)` |
| `PermissionAction` | Where a macOS permission stands, one rule everywhere: not yet asked → **Allow**, on the iPhone **Continue** (macOS's own prompt; macOS lists an app in Privacy only once it asked); denied → **Open System Settings** at its pane; read again when the app comes forward. System audio asks through capture's process tap |
| `Notice` | A page's callout about where something stands: symbol (spinner while working), title, one line, one action as `.action(.primary)` and optionally a second as `.action(.secondary)` (Keep and Stop) (so its ground shows on the tint); its tone's tint (`StatusBadge.Tone`, 14%), `Radius.card`, the page column's width |
| `SectionHeading` | The one heading, over a group of rows (`PageGroup`) or a section (`PageSection`): the title in `section` type, primary, then its count in `figure`, secondary. No symbol, no capitals, never coloured |
| `pageColumn()` | Centres content in the page column (680, or a width given; `DestinationPage` uses it) with the page's gutter: every part of an item page, its bars' controls too. It hands what is inside the page's room (the page inside its gutter, up to the wide column, 1040); `pageOutset(wanting:)` lets a block draw that wide, centred on the column, the column keeping its width |
| `CardFact` | A labelled value in a card: the label in a column (`Layout.cardLabel`), the value beside it, whole: text, a field or tokens. A person's and a routine's page, and the cards for a drafted routine, a changed card and a held call |
| `TokenListField` | Several short texts (other names, emails) typed as macOS's own tokens, `NSTokenField`, without their colour; a comma or Return ends one; read, they are plain words |
| `ContentCard` | A quiet grouped surface for a section's items: `raised` ground, `Radius.card`, `hairline` ring, rows 8 apart, 12 padding; the Settings card, used for lists inside a page. With `onOpen` the whole card is a button, lit under the pointer as a row is |
| `OfferCard`, `OfferGroup`, `OfferArt` | A suggestion on a `ContentCard`: its drawing (48), who it is with or "New" at the line's end, when or where from, the title (two lines), one detail, one secondary button. A group is side by side at one height, 12 apart; in a `compact` page each is a row, 8 apart. The drawings are copper with one part in the kind's colour (`Palette.offer…`: violet meeting, blue routine, magenta approval, teal to-do, coral recording), made in Icon Composer as the panes' art is; colour is used besides only for what is pressing, new, or who is coming |
| `ActionCard` | One thing the app did or asks to do in a chat, on a `ContentCard`: the app's own icon (24), its title, one line (how it went, then facts), Open on that line, rows under it, and at most two main choices, which go once one worked. To-dos, memories, notes and events all use it. Several changes at once (settings, People) are rows with a checkbox each (`SettingsProposalCard`, `PeopleProposalCard`): the button acts on the ticked ones, and what is left after says what was saved |
| `NotesEditor` | Notes in Markdown as Apple Notes writes them, on the system text view (swift-markdown-engine, ADR 0029): marks style as typed and hide once the caret leaves; tables, task boxes, code and formulas drawn. A paste keeps its structure (Markdown stays Markdown, a web page's HTML becomes Markdown) and drops its fonts and colours; files and images aren't dropped in. Commands (`MarkdownCommand`, one list for the toolbar's **Aa** and the Format menu, sent to the focused notes alone): Bold ⌘B, Italic ⌘I, Strikethrough ⇧⌘X, Highlight (`==`), Code, Title ⇧⌘T, Heading ⇧⌘H, Subheading ⇧⌘J, Bulleted ⇧⌘7, Numbered ⇧⌘9, Checklist ⇧⌘L (toggles), Block Quote ⌘', Table, Text Color (`NoteColor`, `@color(red){…}`, Default takes it off); each writes the Markdown and is one undo step. It grows with its text in the page's one scroll, the page going on 240 below it (a click there writes on); one editor is kept across meetings, so undo stays. Every edit goes to the model, which saves 600 ms after the last, in order, again after a failure, and before the app quits. No underline: Markdown has none |
| `DocumentView`, `DocumentPlace` | A file that is read, not written in: text on the system text view in the page column, anything else in Quick Look. Given a `DocumentPlace` (a page and a quote, from a source in a chat) it jumps there and highlights the quote in the match colour (`noteHighlight`; `paperHighlight` on a PDF's white page); the file is never changed. `enginePlace` does the same for a Markdown document in `NotesEditor`. A quote that isn't found marks nothing: a PDF shows its page |
| `PDFMarkupView`, `PDFMarkup` | A PDF, read and marked up as in Preview, on PDFKit. `PDFMarkup` is the open file: its tool, look, undo and what is unsaved. Marks are standard PDF annotations written into the file, in the same colours in light and dark (`MarkupLook`). Marks on words select but don't move; shapes, drawings, text boxes and notes move, and all but notes and drawings resize. A note opens in a popover. It takes a `DocumentPlace` as `DocumentView` does: the quote is highlighted over the page (`MarkupOverlay`, `paperHighlight`), on a scan once its words are read, the page showing meanwhile |
| `MarkupBar`, `HighlightButton` | The PDF page's tools. `HighlightButton` is the toolbar's split button: highlight, or pick a colour, underline or strikethrough. `MarkupBar` sits under the toolbar while Markup (⇧⌘A) is on: select, draw, shapes, text, note, then line, border, fill and text size, which fold into one style menu where it is narrow. The chosen tool is in the accent |
| `pageSurface(_:query:perform:)`, `PageSurface`, `SidePane` | **Every screen's chrome, declared as data**: subtitle, tabs (a menu where the page is too narrow for them), filters, its actions and its ⋯ (`more`; one toolbar group, one order: filter, actions, ⋯), ＋ (`create`), search (one button, last on every page, opening the `FindBar`; greyed on a tab with nothing to search, `.off`), dock (audio, Ask) and what the side pane can hold. The kit draws it alike on every screen; what the person does comes back as one `SurfaceEvent`; the shell owns `SidePane`. New chrome is a new field here, never a screen's own modifier |
| `PageDock` (drawn by `pageSurface` from `SurfaceDock`) | A document page's bottom (a Knowledge file, a meeting): one Liquid Glass capsule, centred, at most the page column wide, in the page's bottom safe area so the content scrolls under it. Reading: the page's audio (`MeetingDock`), a divider, Ask. While the page's notes are written (`NotesEditor` focused, reported up as `WritingDocument`), the audio goes compact and the Format tools come in: Table, Headings ▾, Lists ▾, Text Color ▾, Text Style ▾ (`MarkdownCommand`'s groups), then Done; short of room, the one Aa menu (`MarkdownFormatMenu`). Its tools are in the text's colour. Ask is the mark in the accent and its name on the dock's own glass; the name turns the accent too while its pane is open. Never a filled pill inside the capsule. Pages that draw with AppKit (PDF, Quick Look) run under the dock too (`DocumentView`'s readers ignore the bottom safe area and inset their own scroll by the dock's height); only chat keeps its own layout. The capsule morphs on `Motion.standard`. Never two bars |
| `sidePane(_:bar:perform:content:)`, `PaneBar` | The window's side pane from its right edge: one trailing `inspector` on the split view, full height, on the `page` ground (the system's glass would take on what lies behind it); Esc closes. **Its top row is data** (`PaneBar`), drawn in the toolbar over it: a title as plain text, never in a glass button (the chat's, else Ask: the composer names its subject), or, for a chat's artifacts, a switcher, the one case where the pane's title is a control (a system pop-up of what the pane can show; a long name ends in "…", the menu and a hover show it whole); then its tabs (`SurfaceTabs`, the segmented choice a page has) and its actions (`SurfaceAction`s, as a page's). What the person does comes back as a `SurfaceEvent` (`.switcher` for the title). No feature draws a toolbar. Its width is one rule (`PaneWidth`, ADR 0036): every pane opens at a third of the window, 320 to 480, and drags from 320 until the page beside it has just the room it needs; where it is left is kept on this Mac, Ask and forms as one, an artifact on its own. A form in it is a `PaneForm`: a grouped form that fades under the title, its failure and one button below; its menus are neutral (`formMenu`). Its content stays until it has slid shut. Its toggle (`sidebar.right`, set apart by a fixed spacer) stands right before search, or ends the toolbar where there is none, drawn by `pageSurface`. The sidebar's toolbar never holds it |
| `SandboxedWebView` | The app's one web view (ADR 0035): one page given as text, in WebKit's own process, with no network, no stored data and no way into the app; it loads only the files it is handed, and a link opens in the default browser once the person agrees. A failed load or an ended process shows `FailureNote` with Reload. Only an artifact's page uses it |
| `textAction(_:isEnabled:panel:)` | One action on the words of the text inside, at the top of the Mac's right-click menu, its popover at those words. It draws `MarkdownView`, and `HighlightedText` given a style, on the system text view (`ProseText`, ADR 0039); without one they stay SwiftUI's, but for a Markdown line or table cell with a link (`ProseLine`), so the hand shows over the link and the I-beam over words |
| `SettingsMenuRow` | A setting picked from a few values, as a pop-up menu that saves each choice; one that is none of them reads Custom |
| `listKeys(_:move:open:space:delete:)` | Every list's keys: arrows, Return, Space and Delete on the selected row |
| `SettingsPopover` | A settings row's value that opens a popover to edit it, for what would grow the sheet or the form: Redo's names, a group of tools in a routine's form (`ToolGrantGroup`) |
| `FormSheet`, `FormSheetButton` | A sheet that adds or edits one thing. Bottom row: its other action at the start (Delete…, Duplicate, Reset to Default), Cancel and the submit at the end; on the iPhone a `Form` in the `BottomSheet`, ✕ and ✓ in its bar. A `SettingsAction` is a card's row, never loose in a sheet |
| `QRCode` | A link as a QR code, 220 square, black on white in light and dark so any camera reads it (Settings › iPhone) |
| `ConnectionMark` (`Glyph.connection`) | The mark as the connection's sign: the copper ship; a red cross on it without a connection. 28 in a row (`IconSize.connection`), 20 in a `StatusLine`, 72 on an empty page. Reconnecting, the cross fades and shrinks as the copper returns; Reduce Motion changes it at once |
| `StatusLine` | The iPhone's one plain line about the connection: the mark, what is wrong, and a word to press that helps |
| `AskBar`, `SearchBar` | The iPhone's bottom bar (`FieldBar`): a 48 glass field and a 48 round button on glass, in one place on every page. Home's field opens a new chat; Dictations' searches |
| `StateDot` | How a thing stands, by colour alone: green for a connected device in Settings, red while a meeting records, grey while paused |
| `.pill`, `DoneMark`, `OpensMark` | What ends an iPhone row: a grey capsule 34 high, a green tick once it is done (the Mac's rows have it too), a chevron where a tap opens a sheet |
| `ScanWindow` | The camera in a `BottomSheet`: a rounded window, with `viewfinder` corners over the live picture; pairing, or why it failed, then takes the camera's place in it |
| `SheetHeader` | What an iPhone sheet's list is about, over its first card: a glyph, a headline, a line, centred |
| `GlyphRow` | An iPhone row led by a tile, the mark, a step's mark or a ring, 28: title, a line under it, its value or button level at the end |
| `DictationBar` | A dictation under way on the iPhone, in Roci and its keyboard: a quiet Cancel, the voice's line, a filled Done, 48 each |
| `DictationKeyboard` | The iPhone's keyboard, sized by `KeyboardMetrics`: the `LaunchLine` and `SuggestionLine` over the `KeyRows` (one `KeySurface` drawing a `KeyLayout`; `KeyTyping` knows the page and the case), or how long it has listened over the `DictationBar` |
| `SheetField` | A form sheet's field under its name, for one too tall or wide for a `SettingsRow`, with an optional line under it |
| `SourceText` | Source text to read, not edit, on the ground `SourceEditor` edits on |
| `SourceEditor` | Source text to edit (JSON, a prompt, a page's HTML): monospaced on the system `TextEditor`, on the raised ground, coloured by its `language` with the code blocks' highlighter, with Copy on hover and an optional placeholder. The one monospaced editor: Settings' MCP JSON and prompt templates, and an artifact's Code tab |
| `FindBar` | A page's find bar under its toolbar (⌘F), over the page column only: the system search field, "3 of 12", ‹ › and ✕; Return steps on, Esc closes. Every list is searched here too, without ‹ ›. A search left on shows its bar again when the page comes back |
| `MeetingDock`, `AudioPlayback` | A meeting's audio in its page dock; compact (play and time, or the dot and clock) while notes are written. `.recording(clock, isPaused, isLive, hasWords, levels)` is a small pill: the red dot, the clock (paused time not counted), the live mic mark (`LevelMeter`'s three red bars, only while words are written live and the voice is heard; still under Reduce Motion), Pause or Resume and Stop (`.action(.secondary)`: Stop ends and saves, so it isn't red), ⋯ with Save for Later (also Stop's context menu); no level meter. `.playing(AudioPlayback)` is the player, as Voice Memos: back 15 s, play or pause, forward 15 s, the scrubber between elapsed and remaining, a speed menu (1×, 1.25×, 1.5×, 2×), capped at the page column; it stops at the end and when the page is left. `.audioRemoved` is a quiet line. Stop morphs the pill into the player (`Motion.standard`); notices never sit on it. |
| `OutlineRail`, `outlineRail(_:position:)`, `outlineAnchor(_:)`, `Outline` | A page's headings as ticks at its leading edge (3 or more, only where the margin beside the column fits the rail), the current one strong. Hovered, a glass panel lists them as `Row`s, indented by level, the current one on the selected ground; the rows' corners sit concentric in the panel's, and it opens on the current one and follows it. A click scrolls a heading to the top on `Motion.standard`. The same on every page that has one: chat lists its questions; a meeting its summary and that one's parts, Chapters, then the transcript and each chapter in it (`MeetingSection`), a chapter further down read first (`reach`); notes and documents their Markdown's headings. A heading takes its place from `SectionHeading` or `PageSection` (`anchor:`), `MarkdownView`'s own names, or `outlineAnchor`. VoiceOver: one Outline element with an action per heading |
| `onScrollSettled(_:)` (`ScrollReader`) | The one way the kit watches a scroll view (`followsEnd`, `keepsPlace`, `loadsMore`, `scrollEdgeFade`): its geometry once each layout has settled, as `onScrollGeometryChange` drops the last change of a frame that has three |
| `followsEnd(_:newest:)`, `endsContent(_:isLast:)` (`FollowsEnd`) | The one at-end owner of a scroll view (chat; a live `DestinationPage` through its `newest`): keeps to the newest content as `newest` changes unless the reader scrolled up, and shows the ↓ button (`RoundButton` `.overlay`, fading on `Motion.quick`) while there is more to read below. A row with blank room kept under it (a chat's newest turn) marks the content's end with `endsContent`, so that room never counts as more |
| `symbolActivity(_:)` (`SymbolActivity`) | What a symbol does while its work runs, with SF Symbols' own effects: `.pulse` (work under way: recording, transcribing, summarizing, a live task; the dock's dot stays still), `.variableColor` (listening: only symbols with variable levels), `.none`; held still under Reduce Motion |
| `EmptyState` | The system's empty view centred on the page: a symbol (its `tint`, secondary by default; red for a recording, `Palette.recording`), a title, one line, an optional action |
| `SearchField` | Search inside a sheet or panel: the system search field (`NSSearchField`), the `FindBar`'s too, magnifier and clear button, filtering as you type |
| `ResultList`, `ResultGroup`, `ResultItem` | Rows in titled groups (`SidebarSectionLabel`), each a `Row` with its matched words and excerpt, scrolling past a cap and as tall as its rows below it; one highlight that ↑↓ and a moving pointer move alike, kept in view; Return or a click takes it; `PhasedList` draws its empty and no-match notes, and a failure with Try Again. A row that can't be used is greyed, says why at its end, and is passed over; `ResultHeader` names what the rows are inside of, with the way back. The ⌘K palette, and the composer's "@" (`ReferencePicker`: the newest things, then groups that open; ten rows, or as many as the page has room for, then it scrolls), which floats off the composer's edge on a `floatingSurface` (below the centred landing composer, above one at the bottom) so the box never moves; one crossfade as it opens or closes. Esc goes out of a group, then closes it; a click outside the box and the list, or the box losing the keyboard, closes it too; the words stay, and a click back in them opens it again |
| `SearchList` | A sheet's searchable list: `SearchField` over a fixed-height card of rows with dividers, a note when none match, a spinner while loading. Add Models and a set's Choose a Model sheet |
| `TextLinkButtonStyle` (`.textLink`), `ShowAllLink` | Words that act as a link, one look everywhere: the accent at medium weight, dimmed under the pointer, tertiary when it can't be used; `.quietTextLink` for one repeated down a page (a transcript's times): tertiary until the pointer is on it (lint `design_text_links` bans the system's blue). Under a section that shows only its first rows: "Show All 24", with a › when it opens another page or tab |
| `ExpandableText` | Long text shown to `Layout.collapsedLines` (6) lines; below it Show more ⌄ (callout, a text link), unfolding in place; Show less ⌃ folds it back. Only when the clamp hides text. Text with tokens is drawn by `TokenProse` as `TokenField` draws it, each a link to its page (a deleted one says "Deleted" when pointed at). The sent-message bubble; any long text block reuses it |
| `RecordingPlayer`, `SpokenTrack` | A recording and its words, one view everywhere: a reply's card (in a `ContentCard`, at most 520 wide, words 110 high then Show more), the Gallery's details popover, and its sheet on the iPhone. The player on top (±15 s in the popover only); the words under it light as they are said (`HighlightedText`), scroll along until the reader scrolls them, and play from the one pressed. `SpokenTrack` places the voice's marks in the text once; a voice that times only sentences lights those alone, and words with no times stay plain. One recording plays at a time (`AudioPlayback`) |
| `SpokenHighlight` | What Read Aloud is saying, as macOS Spoken Content draws it: the sentence heard, its word underlined in copper. The one owner of words being heard (Read Aloud's sentence, a playing transcript's line): `markHeard` sets `heardText` (the accent) and `HeardWash` draws `heardFill` (the accent, lighter than `matchFill`) rounded on each line; applied by `MarkdownView` (a reply) and `HighlightedText` (a transcript, a recording's words). Text not found stays unlit. |
| `CapabilityIcons` | What a model takes, gives and can do, one rule for every site: **takes → gives · can**. SF Symbols at `callout` in secondary (tertiary when guessed); the arrow (`arrow.right`) and the dot in tertiary. Each glyph named on hover and to VoiceOver ("Takes image", "Gives audio", "Tool calling", "(estimated)" after a guessed one). A group with nothing is left out with its separator; a model with no known facts draws nothing. Its text form (`CapabilityWords.line`) reads "Text, Image → Audio · Tools, Thinking". Glyphs: text `text.alignleft`, image `photo`, audio `waveform`, video `film`, PDF `doc`, vector `point.3.connected.trianglepath.dotted`, tools `wrench.and.screwdriver`, thinking `brain`. Rust sends the three groups (`ShownCapabilities`); Swift only draws them. Never chips. |

## 6. Motion

Quick 0.18 s (hover, toggles), standard 0.28 s (layout), emphasized spring 0.4 s with little bounce (the composer's glide).
Streamed text appears at the display's rate. Reduce Motion makes every one of them instant.

**Loading** (one flow, every screen; `loading(_:)`, `SettingsPage(isLoading:)`, `SaveTracker.isLoaded`,
`ChatViewModel.isLoading`):

| State | When | What shows | Motion |
|---|---|---|---|
| 0: not loaded | First time the screen's data is needed this session | Frame and header at once; nothing more for `Motion.placeholderDelay` (300 ms; most local loads finish first). Then the screen's own shape as placeholders: rows in the list's own shape (`PlaceholderRows`, whose shape is one value: `.row` for the sidebar and ⌘K, `.item` for pages, `.turn` — a short name bar over two text lines, a turn's gap apart — for chat and a transcript), a settings page's placeholder section and settings lists (`SettingsPlaceholderRows`, drawn by `SettingsPage`), grids (`PlaceholderTiles`); placeholders are inert and one element for VoiceOver; shown at least `Motion.placeholderMinimum` (400 ms). Never in transient UI; in chat while its slow first load or a page of older messages loads (two `.turn`s at the top), and under a transcript while its next turns load (three at the bottom). Timing owned by `LoadingGate` (docs/UI.md §6) | The kit's shimmer inline on the placeholders (still under Reduce Motion); one crossfade to the content |
| 1: first load ends | The view model's first load returns, or fails (then its failure note shows) | The content, built with its data | One fade in (standard); no control animates from a default to its value |
| 2: reload | The screen shows again, a refresh or an event, same session | The content stays | None: values change in place |
| User change | A switch, menu, add or remove | The control's own system animation | System's |
| Pane or screen switch | Sidebar, Back to App | The other screen, whole: one not read yet waits behind the screen before for `Motion.pageHold` (150 ms) at most (docs/UI.md §6) | None |

- Data in two parts shows its first part at state 1, and keeps placeholders for the rest until it arrives (Providers: the
  rows, then the servers after this device's scan). A rescan keeps the rows; one found or lost fades (`Motion.standard`).
- Every provider, cloud or server, says one of six states: Not set up, Off, Needs key, Needs address, Can't connect, On.
  Its page says the same word until it can be asked, then how its last test went. `ProviderConnectionSection` is the
  one place a key, an address and Test Connection are shown.
- Settings stays loaded while the app runs and loads every pane when it first opens, so a pane is usually in state 2.
- A saved chat starts in state 0 (never the landing page). The composer's glide plays only when a first message is
  sent. A chat is one view from its landing on: what it gains as it is saved (its id, its title, its ⋯ menu) is added to
  it, never a reason to build it again, which would cut the glide.
- A section with no rows draws no card.

## 7. Screens

- **First-run setup** (`OnboardingView`): a sheet of one size for every step, 640 × 560 (`Layout.onboardingWidth`,
  `onboardingHeight`). The welcome is the iPhone's (`WelcomeHeader`): the mark, a headline and one line in the middle, the app's
  colours from the top, and Get Started. Every step stands in the middle, and the buttons stay at the foot.
- **Sidebar:** header row (mark sm, name in body semibold, new-chat icon button); Search row with ⌘K caps; destinations
  as `Row`s; "Recents" label; recents as `Row`s, each with its kind's symbol from `SessionSymbol` (chat `bubble.left`,
  meeting `waveform`; the one source for every list), a meeting its phase's mark (the state-mark table below). Settings
  `Row` sits in a footer on the `sidebar` ground below the list; the list ends above it, so nothing scrolls under it.
  Ground `sidebar`, no system tint.
- **State marks:** one mark per meeting phase, the same in the sidebar and on the meeting page, from
  `MeetingPhase+Presentation` (the one owner; symbol, tint, `symbolActivity`, words). Red only for recording and
  failure; activity only while work runs; under Reduce Motion every effect holds still. Paused is not a phase: it shows
  only on the page's pill, and the sidebar keeps Recording.

  | Phase | Symbol | Colour | Activity | Words |
  |---|---|---|---|---|
  | Recording | `record.circle.fill` | `Palette.recording` | `pulse` | Recording |
  | Transcribing | `text.bubble` | accent | `pulse` | Transcribing |
  | Summarizing | `sparkles` | accent | `pulse` | Summarizing |
  | Not transcribed (`captured`) | `waveform` | secondary | none | Not transcribed (a normal state, no ⚠) |
  | Not summarized (`transcribed`) | `doc.text` | secondary | none | Not summarized |
  | Ready | the kind's own (`waveform`) | secondary | none | — |
  | Failed | `exclamationmark.triangle` | `Palette.failure` | none | Couldn't record / transcribe / summarize |
- **Settings:** in the main window. The sidebar swaps to Back to App (Esc) as its header, in the mark's place, then 12
  below it the user's card and the panes in their groups (App, AI, Data, then About on its own) with their art; the pane fills the detail under its header, its name in the toolbar. ⌘, opens it.
- **Landing:** the composer centred in the page, horizontally and vertically; mark xl and greeting 24 above it, with the
  glow behind them (they never move the composer). A chat about something (Ask: `ChatContext`) has no landing: its composer
  starts at the bottom, where every chat goes next, with the page's item as its chip.
- **Suggestions (Mac):** up to three `OfferCard`s hang 12 under the centred composer, in Rust's order (`StartPage`): today's next
  meeting, a result to approve, a new result, a to-do due today, a later meeting; before the first meeting, the first steps.
  They fade for the first words typed or said, don't show where the window is too short, and never move the composer.
  Settings › General › Suggestions turns them off, which leaves the page plain. A new kind is a source in Rust, its words in
  `StartCopy`, and a drawing and colour in `OfferArt`.
- **Scrolling:** `scrollEdgeFade`, the kit's mask: content fades in under the top edge once scrolled, and on a page with a dock it fades out behind the dock, so no line shows cut off beneath it; an iPhone chat runs on behind its composer the same way (`scrollEdgeFade(under:)`); nothing at rest is faded. On the Mac the system's edge effect is hidden: under a hidden toolbar band it draws nothing (measured 2026-12-14). On an iPhone every `Page` runs on under its bars' floating buttons, with the system's soft fade at both edges (`.soft`; its automatic choice is a hard strip).
- **Pages:** every screen in the detail sits in `Page`, which fills the column with `page`, under the bars and the iPhone's keyboard too, hides the toolbar's band
  and sets the title. A screen never paints its own ground, toolbar or title (lint `design_page_chrome`).
- **Chat:** column 680; turns 32 apart; replies in prose; the composer pinned 24 above the bottom. The turns are a lazy
  stack of `TurnRow`s, each equal one skipped, so a long chat sends and scrolls as a short one. **One scroll rule for every chat** (a page's, a
  result's, Ask's in the side pane, recording or not; `ChatView` alone owns it): a sent question, typed, dictated or spoken in a conversation, rises to the top once, by one motion that nothing else joins (from anywhere in the chat: one below the rows built is brought to the bottom edge first, then rises)
  and is held there; its reply is never followed. On an iPhone it rises once the keyboard has gone, typed or picked alike. A chat never rests on its end while a reply writes, as SwiftUI follows
  an end it is held at.
- **Under a reply** (`ReplyActionBar`, the same on a page and in the Ask panel): a line, then one row: "Ask next" at the
  leading edge (when it has suggestions), then at the trailing edge Sources ("7 sources", `SourcesButton`: one popover,
  grouped by kind, a document with a row for each place drawn on), Copy and ⋯. ⋯ is the Mac's own menu: Read Aloud (Stop Reading), Save to Knowledge, Save Audio, then
  Turn Usage ▸ with the reply's figures read-only. While a Mac voice reads on for a chosen voice that didn't answer, a
  callout in secondary text says so under the row. The suggestions follow, the latest reply's only: compact rows, a
  hairline between, the send arrow (`arrow.up`) at the trailing edge; a click sends one.
- **Model capabilities:** wherever a model is listed, its capabilities read takes → gives · can, from one Rust list:
  Settings › Providers' saved models (`CapabilityWords.line`, the grey detail line), Add Model's rows
  (`CapabilityIcons`), model menus' facts lines (`CapabilityWords.line`, then marks such as Live), and the model ⋯
  menu's corrections in the same groups (Takes, Gives, Can). On this device's info popover is unchanged.
- **Destinations** (Agenda's tabs, Knowledge, Gallery, Dictations, a meeting): one frame, `DestinationPage`, inside
  `Page`, so every sidebar screen has the same width, header and rhythm and a new screen supplies only its rows.
  - **Agenda:** one sidebar row (its count is what needs the user) over four screens shown as toolbar tabs: Overview,
    To-dos, Calendar (only on a Mac that reads calendars), People. Tabs as every tabbed page has them: one screen
    (`AgendaView`) with one `pageSurface(tabs:)`, the shown tab's content under it. Agenda owns the tabs,
    ＋ New To-do and the to-do form's pane on every tab, as a meeting does, so the toolbar keeps its shape; a tab adds
    only its subtitle, Show and search (the Calendar its `CalendarNavigation`). One destination,
    `.agenda(AgendaTab)`, so a link opens a tab; the tab itself is the page's state (`agendaTab`), set by a pick as a
    meeting's is, and a link to a tab while on Agenda only switches it, never a page turn; the shell reads all four lists
    once from launch and events keep them current, so a tab never re-reads when shown. A page pushed on one (a
    person) has no tabs. The row opens the tab shown last.
  - **Routines:** one `ListPage` (name · last result, or what stops it · schedule, or its state · last run) in Rust's sections (Needs you, On, Off), in each the one that
    ran last first; ＋ opens the form in the side pane, ⋯ pauses them all. A routine is a sections page. A
    result is the chat view, with Stop while it runs and `RunNotice` over the composer when it failed.
  - **Sections pages** (a person, a routine, the Overview, a meeting's Summary): `PageSection` per section (heading and
    count, flush rows, then a link to all or a note), hidden when empty, in one column
    (the Overview stands in two, `SplitColumns`). Each reads: what it is, its details, its activity. Rows that open a page are `DestinationLink`s.
    - **A person:** their card (`ProfileCard`), what they owe you, what you owe them, the meetings, Connections and
      Remembered. An organization or a project has one Open to-dos; your own page says Your to-dos. With no to-dos or
      meetings, one quiet line.
    - **The card:** every person, organization and project has one, and so do you. Edit turns its rows into fields in
      place, with Cancel (Esc) and Done (⌘Return) in the toolbar; what is blank isn't shown. A name someone else goes
      by asks whether they are the same. Your own is also the first row of Settings (`SelfCardView`) and first in People.
      ⋯ ends with Remove from People…, which asks and says how many memories go; not on your own.
    - **Names not in People:** one quiet line over the cards (a `ListNote`), or in the empty state, with Review with
      Roci: a new chat with that question in its composer, not sent.
    - **A routine:** What it does (what its skill does, for Roci's own without the model's "use when", then what the user added), Setup on a card (its skill's name, if it has one, opens it: `SkillFact`), then Runs with the
      newest on a card of its own at the top. What stops it, or a failed run, is a notice under the banner. Before its
      first run, Runs has one quiet line: when the first is.
  - **Which person is you:** `SelfQuestionNotice` asks over People and the Overview, with Rust's guess, until
    answered or put off (Not Now); your card in Settings can always say.
    This week's rows name their day. A screen that changes on its own (an offer opening, a
    meeting ending) reads again at Rust's `next_change_at` through one `NextDeadline`; the day turning is a calendar
    change event.
  - **Column:** centred, `Layout.sectionGap` (24) from the edges. The sidebar's screens take `Layout.pageWideColumn`
    (1040), 16 below the toolbar; a person, a routine and pages that are read take `Layout.pageColumn` (680, the chat's). The Calendar and the People
    graph fill the page. No screen sets its own width.
  - **No third column.** The window is sidebar + one page. A list item shows its details in its popover or
    drills in on the detail's navigation stack, as Settings does; never a list pane beside a detail pane.
  - **Title, search, actions:** the title is the toolbar's (`Page`). Search is the button that ends the
    toolbar on every page that has it, and the find bar under it. Every action has one place only:
    - Every screen declares its chrome as its surface (`pageSurface`); the kit draws it. Create is ＋ in the
      toolbar (`PageSurface.create`), a button of its own after the page's actions, never in the dock or floating: the
      dock holds only the player, the Format tools and Ask, and a page with none of them has no dock. A form (New To-do) opens in the side pane, its title and ✕ over
      it, its primary action (Add, Return) at its foot; a row's Edit opens the same form. A picker (Add files) opens
      directly. Ask (the mark) is the dock's chip; its chat opens in the side pane, New Chat over it.
    - A list page has no header line: its count is the window's subtitle and its filters are the toolbar's filter menu
      (`PageSurface.filters`, the filter symbol, a titled section of choices per filter), first in its group. While one
      narrows the list, the kit fills the symbol and leads the subtitle with the choice ("Notes · 12 files").
    - A page with nothing to create has no ＋ (Dictations).

    | It opens | Where | How |
    |---|---|---|
    | Nothing to create | no ＋ | — |
    | One form | ＋ in the toolbar | the form in the side pane (`formPane`) |
    | One system picker | ＋ in the toolbar | the picker directly (file importer) |
    | Ask | the dock's Ask | the chat in the side pane, its composer at the bottom with this item attached |
    | Several of these | ＋ in the toolbar | a native `Menu`; each entry then opens as above |

  - **Per screen:**

    | Screen | Subtitle | Body | Filter menu | ＋ and Ask |
    |---|---|---|---|---|
    | Overview | the day · N need you | two columns, 5 to 3, one under the other below 840. Needs you (results to approve, late to-dos, failed meetings: the sidebar's count), Today (the next meeting's `ContentCard`: the event, Record, its people's briefs; then the rest of the day), New results (`RunRow`). Beside them Waiting on, This week, Most discussed (chips). A next meeting on a later day stands under that day; a to-do section shows 5, then Show All n (the To-dos tab, which lists them all); Waiting on lists everyone | none | ＋ New To-do (form) |
    | To-dos | N open · N done | rows in due sections | Show | ＋ New To-do (form) |
    | Calendar | this week's range | time grid (week; day on iPhone) | Calendars | none |
    | People | N in all | cards by kind, or the graph (Show › View); drills in | Show | none |
    | Knowledge | N files | rows in date groups; drills in | Show | ＋ Add files (picker) |
    | Gallery | N items | Images: grid in date groups (a click opens). Audio and Artifacts: rows in date groups (an artifact's title, tags, chat and time; a click opens its page) | Kind as tabs; Tag on Artifacts | none |
    | Artifact (item) | none | the running page or its source (`ArtifactPane`, the same view the chat's side pane shows); Preview / Code tabs; Save and ⋯ (Reload, Edit Details, Versions, Export, Delete) | none | none |
    | Dictations | N dictations | rows in date groups; a click shows the details | none | none |
    | Person, organization, project (item) | banner: their organization or kind · last met · N meetings · other names | sections in two columns; ⋯ menu | none | ✦ Ask |
    | Document (item) | toolbar only: Open with its app, or on a PDF Markup and Highlight; the rest in ⋯ | the document | none | ✦ Ask |
    | Meeting (item) | banner: date · length, who it was with | tabs, all in the page column, notices under the banner; the bottom bar records, then plays | none | ✦ Ask; ＋ New To-do, once it is recorded |
  - **Item pages** (a meeting, a document): everything sits in the page column (`Layout.pageColumn`, 680, centred,
    the chat's width), on every tab and in every bar: the notice, the content, the empty states, the bars' controls.
    A meeting's To-dos tab too: the To-dos screen's list in the column (`ListPage(width: .reading)`). Text is
    the chat's size and spacing (`prose`): `MarkdownView` for what the AI writes, `NotesEditor`
    for documents and notes. Hierarchy comes from type, symbols, spacing and the one quiet card, never from new colours.
  - **Meeting page**:
    - Banner: title, "Wed 9 Dec · 32 min" and who was coming. Toolbar: the tabs centred (a menu when narrow): while recording
      **Transcript**, **Notes**; after, **Meeting**, **Notes**, **To-dos (n)**, **Related**; ⋯ (Rename…, Correct Name…, Redo…, Restore Previous Version,
      Copy Summary, Copy Transcript, Export ▸, Show Recording in Finder, Delete…); then, each set apart, ＋ (on To-dos only), the side pane's toggle and 🔍 Find (⌘F). The toggle shows only where the pane always has something
      to show (Ask, a chat's artifacts), or while a form is open, to close it.
    - One frame for every tab, Summary's: `DestinationPage` (one scroll, its bar at the window's edge, both edges fading,
      the page column, the page gutter). Over it, placed once for every tab and staying while the tab scrolls: the
      last failed action (`FailureNote`) and the phase `Notice` while there is a next step (its one action: Run on Rust's next step, Cancel while one runs, Set Up
      AI when Rust says so). No tab scrolls inside the column.
    - Meeting (one document, no cards, no dividers): **Summary**: the overview as the lead paragraph, then each list as
      a `SectionHeading` over Markdown bullets (Key points, Decisions, Next steps, Your notes,
      filled in), its to-dos only in their own tab; while it is written, or the transcript is, three slim lines under
      its heading (`PlaceholderRows(.paragraph)`); **Chapters**: start (▶ and the time: plays from there and scrolls the
      transcript to it; without audio, only scrolls), title, one line, Copy Section (`CopyButton`: the chapter's title,
      line and transcript as Markdown); **Transcript**: each chapter's start and title over its first turn, a section's
      gap above, as the Chapters list shows them (`ChapterStart`, one link for both), then per turn "Speaker · time"
      (time plays from there) over its words, a pause as a centred caption; a turn never runs across a chapter's start.
      The playing turn has no box: its speaker in the accent and a quote's rule beside it in the accent (in the margin,
      so nothing moves); the line being heard reads in the accent on a lighter accent wash rounded on each line
      (heard, as Read Aloud's sentence is, through `HighlightedText`'s `current`) and its others step back to secondary text;
      a turn of one line keeps only the rule. ⌘F's matches keep the copper wash (`matchFill`),
      the current one scrolled to.
    - While recording, the first tab's body is one of:
      **Listening…** (`EmptyState` with the waveform's variable-colour effect) until the first words; the live
      transcript, following its newest line (`DestinationPage`'s `newest`, through `followsEnd` on the page's own scroll
      position), words still settling part of their speaker's turn, the
      newest fading in (`RevealFade`); or, with no live transcript (After, Manual, or no model), the red recording
      symbol, "Recording" and "The transcript is written when you stop" (Manual: "…when you choose Transcribe"). The
      stage comes from Rust's `LiveDraft.live`, crossfading once per stage. Notices above it, in the page, crossfading
      in once: live transcript unavailable, a source stopped (gone once it's back), and the recording check when
      notifications are off ("Still recording?", Keep and Stop). After a stop by the check, "Stopped after N minutes
      with nothing heard" takes the phase notice's place, with its Run action (Rust's saved stop reason).
    - Notes: the `NotesEditor`, growing in the frame; its text on the column's edges.
    - To-dos: the To-dos screen's own list (`ListPage` + `TodoList`: to-do, owner, reminder and due, its groups), filtered to the meeting: what the summary found and what was added here.
    - Related: `RelatedTab`, who it is with and the other meetings, so the Meeting tab holds only this one. Four groups of rows,
      each with its count: People & Projects (badge, kind, meetings; Not This Person in its menu), Also mentioned (names in
      no one's card; a click or the menu offers Link To… and Add to People), Meetings about the same (what both discussed beside
      the title), Similar meetings.
    - Empty tabs: the system's empty view centred, under the notice.
    - Bottom: its `pageDock`: `MeetingDock` (the pill while recording, the player once the file is whole, else a quiet
      line), then Ask; on Notes while writing, the Format tools. Stop morphs the pill into the player and crossfades
      the body once per phase (docs/UI.md §6–7); the player gets the file only once it is whole.
    - Redo… opens `RedoSheet` (a `FormSheet`) once its models are read. It keeps one size: a switch, Redo Transcript (off:
      only the summary; fixed off once the recording is gone), the model of the step redone (its menu ends with the one
      used last time), the languages (dimmed when off), the names (`SettingsPopover`: a field and `ContextChip`s), and
      what to change in the summary. Notes under a card are one line whatever is chosen.
      Settings don't change. The old text stays on the page until the new one is saved; a step that is cancelled or fails
      replaces nothing, and the sheet opens again as it was left.
    - Correct Name… opens `CorrectNameSheet` (a `FormSheet`): what was heard (⌘F's words when finding) with how many times
      it is found, what it should be (`NameField`, the same field Redo adds names with, People & Projects as the system's text suggestions), and Remember for future meetings.
      In the summary, chapters or transcript, right-click a wrong name (or select two words first) and choose Correct Name… at the
      top of the Mac's own menu: the same form opens as a popover at those words, what was heard filled in (`textAction`), without a ’s or the marks round it, and
      the page keeps its place once it is corrected.
      People & Projects aren't renamed: two of the same are merged on their own page.
    - Link Calendar Event… opens `EventPicker` (a `FormSheet` with that day's events); once linked, ⋯ says Unlink
      Calendar Event. Neither shows while the calendar can't be read.
    - Restore Previous Version swaps the meeting with what its last redo replaced; choosing it again swaps back.
    - Side pane: Ask (the meeting's chat), or the to-do form (⋯'s New To-do, a row's Edit), filed under the meeting.
  - **Groups:** `PageGroup`: its `SectionHeading` (28 high, the page ground behind it) pinned while its rows scroll, with
    a count only where the list holds the whole group; groups `Layout.sectionGap` (24) apart; rows sit tight.
  - **Rows:** `ItemRow`, everywhere: hover and selected grounds, `Radius.small`, its ⓘ. A row never opens in place: its
    details show in its `DetailsPopover`.
  - **States:** loading is the placeholders of docs/UI.md §6, nothing yet is `EmptyState`, a failed action is `FailureNote` at the
    top of the column; the same on every screen.
  - **Keys:** ↑↓ move the selection, Return opens or closes it, ⌘C copies it and Delete deletes it after a confirm,
    where it can be. The
    same actions are in the row's context menu.
