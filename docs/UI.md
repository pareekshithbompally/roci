# UI: how UI work is done in Roci

The top of the UI rules. Read it before any UI change. Each section builds on the one before:
principles → process → layout → components → colour and type → states and loading → motion → interaction →
accessibility → done.

**Order of authority:**
1. Apple's Human Interface Guidelines.
2. This guide.
3. `docs/design-system.md`, the catalogue of tokens, kit components and per-screen layouts.
4. The code.

When they disagree, the higher one wins, and the lower one is fixed to match.

## 1. Principles

1. **Native first.** Use the platform's own control, behaviour and motion before building anything: SwiftUI and
   AppKit controls, `searchable`, menus, popovers, `fileExporter`, `scrollEdgeEffectStyle`, `ViewThatFits`, the
   system's edge effects and keyboard conventions. Hand-rolled versions of things the system does are rejected.
2. **Content first, chrome quiet.** Hierarchy comes from type, SF Symbols, spacing and one quiet card, never from
   new colours or boxes. Nothing decorative competes with the content.
3. **One shared kit.** Every view is composed from `app/Sources/UI` (components and theme tokens). A screen never
   defines its own popover, row, chip, panel or loading look. A new need goes into the kit first, then the screen uses it.
4. **One owner per rule.** A behaviour (loading, a transition, an error line) is decided in one place and every
   screen inherits it. Fixing a rule means fixing its owner, never patching screens.
5. **Consistency over cleverness.** The same object looks and moves the same way on every screen. A change to a
   shared pattern changes it everywhere, so it needs a spec and approval first (§2).
6. **Works at every width.** A component is correct in the narrow side pane and the full window. Layouts adapt in
   the kit (`WidthClass`, `ViewThatFits`), never per screen. Narrow is the same design with less room: an Ask panel is
   the chat, with the same composer, menus and motion. What its page shows is already attached (`ChatContext`), so it
   starts with the composer at the bottom, never at the landing.

## 2. Process

1. **Understand the ask.** Restate what changes, on which screens, and what must not change.
2. **Find the existing owner.** Look in `docs/design-system.md` and `app/Sources/UI` for the component or rule that
   already does this. Extend it; don't add a parallel one.
3. **Check the guidance.** Apple's HIG for the pattern (loading, motion, popovers, buttons…), and research when the
   HIG is silent. Cite what you rely on.
4. **Spec and mock before code**, for a new screen, a new kit component, or any change to a shared pattern:
   - The spec names every state and transition and its code radius: which files and screens change.
   - The mock shows every state, and its motion where motion matters.
   - The owner approves before any code is written.
5. **Build in the kit, then the screens.** The kit change first, then each screen's call site, nothing inline.
6. **Check:** swift-format and SwiftLint on the changed files. Build only when the owner says to.
7. **Verify against the mock** in light and dark, narrow and wide, with Reduce Motion on and off.
8. **Keep docs in step:** `design-system.md`, the spec and this guide in the same commit as the code.

## 3. Layout

- **Page column:** item pages centre in `Layout.pageColumn`; the sidebar's screens (lists, grids, the Overview), a person
  and a routine in `Layout.pageWideColumn`. The gutter comes from `WidthClass`.
- **Spacing:** only `Spacing` and `Layout` tokens. Groups are `Layout.sectionGap` apart; rows in a group sit tight.
- **Toolbar groups:** a toolbar's own actions are one `ToolbarItemGroup`, so they share one glass capsule with no gap
  (the side pane's tabs and actions too). One order on every page, set by the kit: the filter, the page's actions and controls,
  ⋯; then, each apart, ＋, the side pane's toggle and 🔍. Search is always last, one button in one place, opening the find bar (⌘F). The sidebar has one button, New Chat, so nothing of it is
  pushed behind the toolbar's overflow arrow when the sidebar is hidden; Record is in the composer's + menu. ＋, the side pane's
  toggle and 🔍 are set apart (`ToolbarSpacer(.fixed)`).
- **Toolbars:** title and count (as the window subtitle) on the left, tabs in the centre (a menu where the page is too
  narrow for them, `Layout.tabRoom` a tab), the rest on the right; a page's
  main actions are buttons, the others, Delete always, in its ⋯ menu (`PageSurface.more`).
- **Chrome as data:** every screen declares its subtitle, tabs, actions, search, dock and side pane as its surface
  (`pageSurface`); the kit draws them alike. Create is ＋ in the toolbar; forms and Ask open
  in the side pane from the window's right edge. No screen draws its own toolbar, bottom bar or floating button.
- **Narrow widths:** text wraps rather than clips; a line with an action moves the action under it when the line
  doesn't fit (`ViewThatFits`, as `FailureNote` does).

## 4. Components

- Compose from the kit; the catalogue and each component's rules are in `design-system.md` §5.
- **Buttons:** one role each, through `.action(_:)`: `.primary` (the one main action), `.secondary`.
  One primary per view.
- **Popovers** anchor at the control that opened them (a row's ⓘ owns its details through `RowDetails`); Esc and a
  click outside close them; an action that opens something else closes them first.
- **Menus** for choices; a control shows its current value as text, sized to that value, not to its longest option.
- **Lists:** one shape for every list screen (`ItemRow` under one heading; dates in `DayGroup`s: Today, Yesterday, Previous 7 Days,
  Previous 30 Days, then months). One click or Return opens a row: its page, or its details where it has no page (ⓘ too).
  Nothing in a list needs a double-click. A list reads 60 rows at a time through `PagedList`, the next page two screens before
  its end; a change reads the pages shown again.

## 5. Colour, type and state

- **Toolbar and menu icons** take macOS's own colour (`systemIcons()`), never the accent or a fixed one.
- **Colour:** only `Palette` roles, never literals. Copper (`Palette.accent`) marks the current item, and on the Mac the
  action (`mainAction`; an iPhone's is the text's black or white).
  Red (`Palette.failure`, `Palette.recording`) is for failures, destructive actions and recording only.
- **States are colour-coded the same everywhere:**
  - `StatusBadge` tones: success, active, warning, failure, neutral.
  - `Notice` tones for a page's phase.

  Colour is never the only signal; each state also has a symbol and words.
- **Type:** only `Typography` roles. Body text is the chat's style; figures use `Typography.figure`, with tabular
  digits.
- **Words:** sentence case, headings included; buttons, menus and page titles in title case, as macOS writes them.
  Short, from the screen's copy enum. An error says what happened and what to do, in the app's words or the provider's
  own words, never a log string.

## 6. States and loading

Every surface that loads has the same states. The kit's container owns them; a screen never draws its own.

| State | Shows | When |
|---|---|---|
| Opening a page, first 150 ms | The page before, whole; the sidebar's selection moves at once | A page not read yet. The shell reads its first view, then the two swap once (`ShellViewModel.page`, `Motion.pageHold`); still reading, the new page comes with its placeholders |
| Waiting, first 300 ms | Nothing new: the page frame and header only | Any first load the page before wasn't held for (a tab, a settings pane, a page opened out of Settings); most local loads finish here, so no placeholder ever shows |
| Loading, past 300 ms | The screen's **own layout as placeholders**: its real rows or sections redacted (`.redacted(reason: .placeholder)`), the bars shimmering inline | First load only; once shown it stays at least 400 ms so it never blinks |
| Content | The content; one crossfade from the placeholders | Data arrived |
| Refreshing | The content stays; values change in place, with no placeholder and no animation | A reload of a screen already shown |
| Loading more | The content and a short tail of placeholder rows under it (one row or a few) | Paging |
| Empty / no match | The screen's empty note (`EmptyState`, `ListNote`); an editable Settings table shows its headers and + − | No data |
| Failed | `FailureNote` above what loaded | A load failed; never a placeholder left showing |
| Long work, seconds to minutes | A `Notice` with progress words ("Transcribing 3 of 12") and its spinner | Work Rust runs (transcription, summaries) |

The rules behind the table:
- **A page shows once, complete and in place.** What its first view needs is read together before it shows (a chat: its
  turns, model and code colours; a meeting: its recorder and to-dos too). Nothing arrives late above what is read.
- **A page opens where it was left** (`PagePlace`); a chat with something newer opens at its end. One owner
  sets the scroll position, before the page draws.
- A size that depends on the width is settled by a `Layout`, never measured into state and drawn again. A toolbar has
  no `Layout` of the page's: only how many tabs fit is kept, so it redraws when that changes, not at every width.
- Show something as soon as possible (HIG, Loading), but don't flash a placeholder for a load that finishes at once.
  A placeholder that appears for a moment reads as a glitch.
- Placeholders mirror the real layout, so nothing shifts when content replaces them.
- Already-loaded data shows at once: a screen opened again shows its content, not a placeholder.
- No placeholders for transient UI (menus, popovers, sheets).
- Which state shows comes from data or Rust's phase, so nothing gets stuck; the only timers are the shell's page hold
  and `LoadingGate`'s display delay and minimum, which never decide what the data is.

## 7. Motion

- **Purposeful and brief** (HIG, Motion): motion explains a change; it never decorates. Standard controls keep the
  system's own motion; frequent interactions get none of ours.
- **One animation per change,** scoped to the view that changes, through the kit's `.motion(_:value:)`, keyed to the
  one value that changes. Never a page-wide animation keyed on a state, and never two animations on one change.
- **Content swaps crossfade** (`Motion.standard`): placeholders → content, a phase's body. The meeting's dock morphs
  its one glass shape from pill to player instead. No
  springs or slides for layout swaps; springs only where the user moves something directly. A sent message moving
  into place uses `Motion.messageSend`; small state (hover, toggles) uses `Motion.quick`.
- **Durations and curves come only from `Motion`;** there are no inline `withAnimation` durations.
- **Reduce Motion:** swaps become instant or a dissolve, the shimmer holds still, and nothing moves along an axis
  (HIG, Accessibility).

Every changed screen is checked against this table:

| Kind of change | Motion |
|---|---|
| Opening a screen from the sidebar | None: the pages swap at once, the new one complete (§6) |
| First load, placeholders → content | Crossfade, `Motion.standard` |
| List ↔ empty or no-match note | Crossfade, `Motion.standard` |
| A screen's state swap (a meeting's phase) | Crossfade, `Motion.standard` |
| The meeting's dock morphs (Liquid Glass) from pill to player | One glass shape morphing (`glassEffectID`), `Motion.standard` |
| The live mic mark | Moves with the voice; still under Reduce Motion |
| A sent message moving into place | `Motion.messageSend` |
| Reply text streaming | Words fading in at the end, code too; a table's rows fade in whole, its columns set once. The text can be selected once the reply is done |
| Dictation in the composer | The box closes to the voice row and opens again from its bottom edge (`Motion.Voice.softIn`, `softOut`). Stop: the words drop into the box as its text. Send: they are sent as typed ones are, and the box is back at once. ✕: they fade. Reduce Motion: a short fade in each place, nothing travels |
| Live dictation words (the overlay) | A live text plate: one line, newest word at the end, settled words full and settling ones dimmer; each word is its own view, so a new word comes in at the end and pushes the line along on `Motion.Voice.push`, never crossfaded; a revised word fades in where it stands. Changing sides fades out of one side and into the other, never across the pill |
| The overlay dragged | The system's window drag; on release it settles inside the screen and its words line up with the near edge |
| The work line's words changing (a reply's wait → thinking → a tool) | Slides over with no crossfade: the old moves up and out, the new up in from below (`Rolling`, `Motion.roll`); the line never moves |
| Indexing progress (a sent document's chip, Knowledge's rows) | The ring fills and the percent counts over (`numericText`); the words go once it is read |
| A reply's part arriving (its work, text, a card) | Fades in as the rest make room, `Motion.standard` |
| Paging between images (a swipe, ←→, the ‹ › over its sides) | The system's paging scroll (`scrollTargetBehavior(.paging)`); arrows `Motion.quick` on hover (`PagerArrows`) |
| A page arriving (older messages, more turns or rows) | None: rows insert in place; the view doesn't move |
| Hover and selection | `Motion.quick` |
| The side pane opening or closing | The system inspector's slide; a page change swaps it at once |
| Popovers, menus, sheets, alerts | macOS's own |
| Refresh, or values changing in place | None |
| Reduce Motion | Crossfades instant; nothing moves |

## 8. Interaction

- **Keyboard:**
  - ↑↓ select, Return opens, Esc closes, ⌘C copies, Delete deletes after a confirmation.
  - ⌘F finds; Return and ⌘G go to the next match, ⇧⌘G to the previous.
  - Each command has one shortcut, owned by one menu.
- **Confirmation** only for destructive or irreversible actions, with the action named ("Delete Meeting"). Every delete
  asks through `deleteConfirmation`: its question, what goes, and Delete.
- **Every item's actions are one view** (`TodoActions`, `GalleryActions`, `SessionActions`), used by its context menu,
  its ⋯ menu and its ⓘ alike, so each place offers the same actions, Delete last ("Delete…", it asks first). Anything a
  person sees they can delete; something another item owns says what happens there (a chat's image shows as removed).
- **An overlay over the window** (the search palette) makes the columns under it inert (`inert`): no hover, clicks or VoiceOver; the toolbar stays as it is.
- **A page owns its toolbar:** its ⋯ (a chat's, a meeting's) is built inside the page from shared actions (`SessionActions`), never attached from outside.
- **Copy** says it worked in place: `CopyButton` turns to a ✓, or reads "Copied", for a moment.
- **Feedback** comes from the control's own state (a busy title, a disabled button), not from extra views.

## 9. Accessibility

- Every control has a label, and icon-only buttons have a tooltip (`help`).
- Placeholders are one element labelled "Loading", hidden from VoiceOver as content.
- Text meets contrast in light and dark; nothing relies on colour alone; Reduce Motion is respected (§7).

## 10. Done when

A UI change is done when all of these hold:
- [ ] It builds on an existing kit owner or adds one to the kit, with no screen-local look.
- [ ] Only tokens are used (no literal sizes, colours, fonts or durations), and comments are one line.
- [ ] Every state in §6 is handled and none can stick.
- [ ] Each change has one animation, scoped, from `Motion`, and Reduce Motion is handled.
- [ ] It works in the narrow panel and the full window, in light and dark.
- [ ] It matches the approved spec and mock, and the docs are updated in the same commit.
- [ ] swift-format and SwiftLint pass. The build happens on the owner's go.

## References

- Apple HIG: [Loading](https://developer.apple.com/design/human-interface-guidelines/loading) ·
  [Motion](https://developer.apple.com/design/human-interface-guidelines/motion) ·
  [Progress indicators](https://developer.apple.com/design/human-interface-guidelines/progress-indicators) ·
  [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) ·
  [Reduced Motion criteria](https://developer.apple.com/help/app-store-connect/manage-app-accessibility/reduced-motion-evaluation-criteria/)
- Skeleton timing and placement: [NN/g, Skeleton Screens 101](https://nngroup.com/articles/skeleton-screens/) ·
  [SAP Fiori for iOS, Skeleton loading](https://www.sap.com/design-system/fiori-design-ios/v24-12/components/progress-indicators/skeleton-loading/usage) ·
  [Skeleton loading: the evidence](https://theplusaddons.com/blog/skeleton-loading-screen/)
- SwiftUI placeholders: [`redacted(reason:)`](https://developer.apple.com/documentation/swiftui/redactionreasons/placeholder) ·
  [Swift with Majid, redacted](https://swiftwithmajid.com/2020/10/22/the-magic-of-redacted-modifier-in-swiftui/)
