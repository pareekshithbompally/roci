import AppKit
import SwiftUI

/// Text styles, weighted as macOS weights its own: regular for reading, its emphasized weight for titles and headings.
public enum Typography {
    /// The scale's sizes, points: macOS's text-style sizes, and prose, the reading size between Body and Title 3.
    public enum Size {
        /// macOS Subheadline.
        public static let caption: CGFloat = 11
        public static let callout: CGFloat = 12
        public static let body: CGFloat = 13
        /// Replies, the composer, user bubbles.
        public static let prose: CGFloat = 14
        public static let title3: CGFloat = 15
        public static let title2: CGFloat = 17
        public static let title1: CGFloat = 22
        public static let largeTitle: CGFloat = 26
    }

    /// Text beside a heavier title that stays as it is (a row's second line).
    public static let regularWeight = Font.Weight.regular
    /// A small label that must hold its own at its size (a badge, a code block's language).
    public static let mediumWeight = Font.Weight.medium
    /// Emphasis, headings and titles: semibold, macOS's emphasized weight at body sizes and Title 3.
    public static let strongWeight = Font.Weight.semibold
    /// A search's matched words (`HighlightedText`): strong, as the old app's ⌘K set them.
    public static let matchWeight = strongWeight

    // MARK: Interface

    public static let caption = TextStyle(Size.caption)
    /// A caption that must stand out at its size (an event on the week grid).
    public static let captionStrong = TextStyle(Size.caption, weight: strongWeight)
    /// A status badge's words.
    public static let badge = TextStyle(Size.caption, weight: mediumWeight)
    public static let callout = TextStyle(Size.callout)
    /// A small label over content (a code block's language, a tool's Output).
    public static let label = TextStyle(Size.callout, weight: mediumWeight)
    /// Figures beside a control (dictation's clock): callout with even-width digits.
    public static let figure = callout.monospacedDigit()
    public static let body = TextStyle(Size.body)
    /// Figures in a column that must line up.
    public static let monospacedDigits = body.monospacedDigit()
    /// A group's heading above its card: Body emphasized.
    public static let section = TextStyle(Size.body, weight: strongWeight)
    /// A heading that leads a group of content: Title 3 emphasized, as Claude's are.
    public static let heading = TextStyle(Size.title3, weight: strongWeight)
    /// Titles head a screen or a thing: emphasized, as macOS's own panes title themselves.
    public static let title3 = TextStyle(Size.title3, weight: strongWeight)
    public static let title2 = TextStyle(Size.title2, weight: strongWeight)
    public static let title1 = TextStyle(Size.title1, weight: strongWeight)
    /// The landing greeting: macOS's Large Title, 26 on a 32 line, regular as macOS draws it.
    public static let greeting = TextStyle(Size.largeTitle)

    // MARK: Reading

    public static let proseSize = Size.prose
    /// 14 on a 22 line.
    public static let prose = TextStyle(Size.prose)
    public static let proseLineSpacing: CGFloat = 5
    /// Strong text at the prose size: a table's header row, a reply's minor heading.
    public static let proseStrong = TextStyle(Size.prose, weight: strongWeight)

    /// Prose for the system text view (Markdown pages): the same size.
    public static var appKitProse: NSFont { NSFont.systemFont(ofSize: Size.prose) }
    /// Thinking and other asides: callout at about 1.45.
    public static let asideLineSpacing: CGFloat = 3
    /// A formula on its own line: Title 2's size.
    public static let displayMathSize = Size.title2

    // MARK: Code

    /// Code in a reply and code-like values in the interface: one monospaced size, the callout step, on a 16 line.
    public static let code = TextStyle(Size.callout, design: .monospaced)
    public static let codeLineSpacing: CGFloat = 2
    /// Code inside a line of prose.
    public static let inlineCode = code

    // MARK: Dictation

    /// The words as they're spoken, larger than the reply they'll become: Title 2's size, regular, 17 on 26.
    public static let spoken = TextStyle(Size.title2)
    public static let spokenLineHeight: CGFloat = 26
    public static let spokenLineSpacing: CGFloat = 6

    /// Letter spacing on every non-code style: offsets macOS's SF Pro tightening (−0.15 pt at 14).
    public static let tracking: CGFloat = 0.2
}

/// One text style: a size from `Typography.Size`, a weight, a design.
public struct TextStyle: Sendable, Hashable {
    public let size: CGFloat
    public let weight: Font.Weight
    public let design: Font.Design
    public let evenDigits: Bool

    public init(
        _ size: CGFloat, weight: Font.Weight = .regular, design: Font.Design = .default, evenDigits: Bool = false
    ) {
        self.size = size
        self.weight = weight
        self.design = design
        self.evenDigits = evenDigits
    }

    /// The style's font.
    public func font() -> Font {
        let font = Font.system(size: size, weight: weight, design: design)
        return evenDigits ? font.monospacedDigit() : font
    }

    /// The style's font for the system text view (`ProseText`).
    @MainActor func appKitFont(isItalic: Bool = false) -> NSFont {
        let sized = NSFont.systemFont(ofSize: size, weight: appKitWeight)
        let designed = design == .monospaced ? NSFont.monospacedSystemFont(ofSize: size, weight: appKitWeight) : sized
        guard isItalic else { return designed }
        return NSFontManager.shared.convert(designed, toHaveTrait: .italicFontMask)
    }

    private var appKitWeight: NSFont.Weight {
        switch weight {
        case .medium: .medium
        case .semibold: .semibold
        default: .regular
        }
    }

    public func weight(_ weight: Font.Weight) -> TextStyle {
        TextStyle(size, weight: weight, design: design, evenDigits: evenDigits)
    }

    public func monospaced() -> TextStyle {
        TextStyle(size, weight: weight, design: .monospaced, evenDigits: evenDigits)
    }

    public func monospacedDigit() -> TextStyle { TextStyle(size, weight: weight, design: design, evenDigits: true) }
}

extension View {
    /// Sets `style`'s font and tracking.
    public func font(_ style: TextStyle) -> some View {
        font(style.font()).tracking(style.design == .monospaced ? 0 : Typography.tracking)
    }
}
