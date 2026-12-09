# Type and colour tuning

The app feels congested next to Claude. This plan fixes it in the design system's own values, so every screen changes at once.

## What the audit found

**The kit is already disciplined.** Features and kit components use no system colours, no opacity literals, no raw spacing numbers, and no direct `Font.system` for text (one stray in `ProvidersSettingsView`, for a symbol). All text goes through `.font(TextStyle)`, all colour through `Palette` roles, all reading columns through `Layout.chatColumn` / `pageColumn`. So the fix is in the token values, not in screens.

**The values are the problem.** Measured from a Claude and a Roci screenshot (same body paragraph, dark mode):

| | Claude | Roci | Cause |
|---|---|---|---|
| Ink coverage | 13.7% | 16.3% | Roci is about 18% denser |
| Char width ÷ line height | 0.324 | 0.304 | Roci's letters sit closer |
| Text on ground | `#F2F2F2` on `#212121` | `#FAFAFA` on `#1C1C1C` | Roci's text glows brighter |
| Chars per line | ~98 | ~114 | Roci's column reads wide |

1. **macOS tightens SF Pro by itself.** `Font.system` applies Apple's tracking table: −0.08 pt at 13, −0.15 pt at 14, −0.23 pt at 15 (HIG, Typography › macOS tracking values). Claude ships its own font and doesn't get this.
2. **Light text on dark looks bolder** (irradiation). Near-white text makes it worse. The usual fix is slightly dimmer text and slightly looser tracking.
3. **The 768 pt reading column** holds about 114 characters at 14 pt. Readability guidance is 45–75, WCAG 1.4.8 caps at 80, and Claude sits near 98.

## The change: three values, three files

| # | File | Change | Reaches |
|---|---|---|---|
| 1 | `UI/Theme/Typography.swift` | Add `Typography.tracking` (start +0.2 pt). `ScaledFont` applies it with `.tracking(_:)` to every style except monospaced. | All text in the app |
| 2 | `UI/Theme/Palette.swift` | Dark `primaryText` from `#FAFAFA` to a new `Grey.g150` near `#EFEFEF`. Light mode unchanged. | All primary text in dark mode |
| 3 | `UI/Theme/Layout.swift` | `chatColumn` 768 → about 680 pt (~95 characters with the new tracking). `pageColumn` follows it. | Chat, meeting pages, every item page |

No new components, no screen edits. `ProvidersSettingsView`'s symbol font stays as it is.

## Not in this plan

- **Weight.** SwiftUI offers only fixed weights; `.light` is too thin. Revisit with SF Pro's variable weight axis only if 1–3 aren't enough.
- **Line height.** Prose is 14 on 22 (1.57), already Claude's.
- **Curly quotes.** Claude's come from its own text, not the renderer; not a design-system value.

## Steps

1. Make the three changes. Update `docs/design-system.md` §2 (colour), §3 (type: tracking) and §4 (column width) to match.
2. Build once, in the background.
3. Screenshot the same meeting summary in dark and light mode. Re-run the pixel measurements against Claude's screenshot.
   - Done when ink coverage is about 14% or below and a line holds 90–100 characters.
   - Check light mode separately: the tracking change applies there too.
4. Tune `Typography.tracking` (+0.1 to +0.3) and the grey if the numbers miss. Nothing else.
5. Glance through chat, lists, settings and the dictation HUD for anything that now wraps or truncates badly.

## Sources

- [Apple HIG: Typography](https://developer.apple.com/design/human-interface-guidelines/typography): macOS text styles and tracking values
- [SwiftUI `tracking(_:)`](https://developer.apple.com/documentation/swiftui/view/tracking(_:))
- [nerdy.dev: perceived weight in dark mode](https://nerdy.dev/adjust-perceived-typepace-weight-for-dark-mode-without-layout-shift), [Material: grade for mode](https://material.io/blog/readability-research)
- [Baymard: line length](https://baymard.com/blog/line-length-readability), [Wikipedia: Line length](https://en.wikipedia.org/wiki/Line_length)
