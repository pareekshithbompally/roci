import SwiftUI

/// Text styles: the old app's macOS scale (docs/design-system.md §3), weighted as macOS weights its own text styles
/// (`NSFont.preferredFont(forTextStyle:)`): a style is regular, and emphasis takes the style's emphasized weight
/// (semibold for body sizes and Title 3). Line spacing is the extra space that brings a style to its line height.
public enum Typography {
    /// A small label that must hold its own at its size (a badge, a code block's language).
    public static let mediumWeight = Font.Weight.medium
    /// Emphasis, headings and titles: semibold, as Claude draws `**strong**` text and its headings; the system's bold
    /// reads too heavy at body size.
    public static let strongWeight = Font.Weight.semibold

    public static let caption = Font.system(size: 11)
    /// A caption that heads a group (a page's uppercase section label).
    public static let captionStrong = Font.system(size: 11, weight: strongWeight)
    public static let callout = Font.system(size: 12)
    public static let body = Font.system(size: 13)
    public static let section = Font.system(size: 13, weight: strongWeight)
    public static let proseSize: CGFloat = 14
    /// Replies, the composer, user bubbles: 14 on a 22 line.
    public static let prose = Font.system(size: proseSize)
    /// Strong text at the prose size: a table's header row, a reply's minor heading.
    public static let proseStrong = Font.system(size: proseSize, weight: strongWeight)
    /// A reply's major heading: Title 3 emphasized (15, semibold), one step above the prose, as Claude's are.
    public static let proseHeading = Font.system(size: 15, weight: strongWeight)
    public static let proseLineSpacing: CGFloat = 5
    /// Thinking and other asides: 12 at about 1.45.
    public static let asideLineSpacing: CGFloat = 3
    public static let title3 = Font.system(size: 15, weight: strongWeight)
    public static let title2 = Font.system(size: 17, weight: strongWeight)
    public static let title1 = Font.system(size: 22, weight: strongWeight)
    /// The landing greeting: macOS's Large Title, 26 on a 32 line, regular as macOS draws it (it greets; it isn't a
    /// heading).
    public static let greeting = Font.system(size: 26)
    /// Live dictation: the words as they're spoken, larger than the reply they'll become (title2 regular, 17 on 26).
    public static let spoken = Font.system(size: 17)
    public static let spokenLineHeight: CGFloat = 26
    public static let spokenLineSpacing: CGFloat = 6
    /// Figures beside a control (dictation's clock): callout with even-width digits.
    public static let figure = callout.monospacedDigit()
    public static let monospaced = Font.system(size: 12.5, design: .monospaced)
    /// Code in a reply (blocks, inline, a tool's output): one size, the callout step, on a 16 line.
    public static let code = Font.system(size: 12, design: .monospaced)
    public static let codeLineSpacing: CGFloat = 2
    /// Code inside a line of prose.
    public static let inlineCode = code
    /// A small label over content (a code block's language, a tool's Output): callout, medium.
    public static let label = Font.system(size: 12, weight: mediumWeight)
    /// A status badge's words: caption, medium.
    public static let badge = Font.system(size: 11, weight: mediumWeight)
    public static let monospacedDigits = Font.system(size: 13).monospacedDigit()
    public static let displayMathSize: CGFloat = 17

    public static let heading = title3
    public static let title = title2
    public static let largeTitle = greeting
}
