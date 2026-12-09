import AppKit
import SwiftUI

/// Text styles: the old app's macOS scale (docs/design-system.md §3), weighted as macOS weights its own text styles
/// (`NSFont.preferredFont(forTextStyle:)`): a style is regular, and emphasis takes the style's emphasized weight
/// (semibold for body sizes and Title 3). Titles and headings are emphasis; reading text and the greeting are not.
/// Every style is one size from `Size` and one weight below; line spacing is
/// the extra space that brings a style to its line height.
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

    /// A small label that must hold its own at its size (a badge, a code block's language).
    public static let mediumWeight = Font.Weight.medium
    /// Emphasis, headings and titles: semibold, macOS's emphasized weight at body sizes and Title 3, as Claude draws
    /// `**strong**` text and its headings; the system's bold reads too heavy at these sizes.
    public static let strongWeight = Font.Weight.semibold
    /// A search's matched words (`HighlightedText`): strong, as the old app's ⌘K set them.
    public static let matchWeight = strongWeight

    // MARK: Interface

    public static let caption = TextStyle(Size.caption)
    /// A caption that heads a group (a page's uppercase section label).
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
    /// A heading that leads a group of content (a card, a table's columns, a reply's major heading): Title 3
    /// emphasized, as Claude's are.
    public static let heading = TextStyle(Size.title3, weight: strongWeight)
    /// Titles head a screen or a thing (a pane, a sheet, an empty state, a model): emphasized, as macOS's own panes
    /// title themselves (System Settings draws its pane titles bold).
    public static let title3 = TextStyle(Size.title3, weight: strongWeight)
    public static let title2 = TextStyle(Size.title2, weight: strongWeight)
    public static let title1 = TextStyle(Size.title1, weight: strongWeight)
    /// The landing greeting: macOS's Large Title, 26 on a 32 line, regular as macOS draws it (it greets; it isn't a
    /// heading).
    public static let greeting = TextStyle(Size.largeTitle)

    // MARK: Reading

    public static let proseSize = Size.prose
    /// 14 on a 22 line.
    public static let prose = TextStyle(Size.prose)
    public static let proseLineSpacing: CGFloat = 5
    /// Strong text at the prose size: a table's header row, a reply's minor heading.
    public static let proseStrong = TextStyle(Size.prose, weight: strongWeight)

    /// Prose and its heading for an AppKit text view (notes): the same sizes and weights.
    public static var appKitProse: NSFont { NSFont.systemFont(ofSize: Size.prose) }
    public static var appKitHeading: NSFont { NSFont.systemFont(ofSize: Size.title3, weight: .semibold) }
    /// Thinking and other asides: callout at about 1.45.
    public static let asideLineSpacing: CGFloat = 3
    /// A formula on its own line: Title 2's size.
    public static let displayMathSize = Size.title2

    // MARK: Code

    /// Code in a reply (blocks, inline, a tool's output) and code-like values in the interface (a path, a repository):
    /// one monospaced size, the callout step, on a 16 line.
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

    /// A narrow place's text scale (a corner panel's chat): about a point smaller at reading sizes.
    public static let compactScale: CGFloat = 0.9
}

/// One text style: a size from `Typography.Size`, a weight, a design. Set with `.font(_:)`, it takes the environment's
/// `textScale`, so a narrow place (a corner panel's chat) scales every style inside it at once.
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

    /// The style's font at `scale`.
    public func font(scale: CGFloat = 1) -> Font {
        let font = Font.system(size: size * scale, weight: weight, design: design)
        return evenDigits ? font.monospacedDigit() : font
    }

    public func weight(_ weight: Font.Weight) -> TextStyle {
        TextStyle(size, weight: weight, design: design, evenDigits: evenDigits)
    }

    public func monospaced() -> TextStyle {
        TextStyle(size, weight: weight, design: .monospaced, evenDigits: evenDigits)
    }

    public func monospacedDigit() -> TextStyle { TextStyle(size, weight: weight, design: design, evenDigits: true) }
}

extension EnvironmentValues {
    /// How much text is scaled here: 1, or `Typography.compactScale` in a compact place (`WidthClass`).
    @Entry public var textScale: CGFloat = 1
}

extension View {
    /// Sets `style` at the environment's `textScale`.
    public func font(_ style: TextStyle) -> some View { modifier(ScaledFont(style: style)) }
}

private struct ScaledFont: ViewModifier {
    let style: TextStyle
    @Environment(\.textScale) private var scale

    func body(content: Content) -> some View {
        content.font(style.font(scale: scale)).tracking(style.design == .monospaced ? 0 : Typography.tracking * scale)
    }
}
