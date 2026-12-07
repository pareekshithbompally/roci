import SwiftUI

/// How Markdown reads: a reply's prose, or an aside (the model's thinking) quieter and smaller.
public enum MarkdownStyle: Sendable {
    case prose
    case aside

    var font: Font { self == .prose ? Typography.prose : Typography.callout }
    var lineSpacing: CGFloat { self == .prose ? Typography.proseLineSpacing : Typography.asideLineSpacing }
    var color: Color { self == .prose ? Palette.primaryText : Palette.secondaryText }
    /// The gap after a block (paragraph, list, table, code): the old app's 0.75em, 0.5em in an aside.
    var blockSpacing: CGFloat { self == .prose ? Spacing.snug : Spacing.compact }
    /// Between a list's items, and under a heading.
    var itemSpacing: CGFloat { self == .prose ? Spacing.xSmall : Spacing.hairline }
    /// Above a heading that follows other blocks: roomier than a block gap, so a heading leads its section.
    var headingSpacing: CGFloat { self == .prose ? Spacing.large : Spacing.compact }
    /// An aside's headings stay its own size: it never out-shouts the answer.
    func headingFont(level: Int) -> Font {
        guard self == .prose else { return font.weight(.semibold) }
        return level <= 2 ? Typography.heading : Typography.prose.weight(.semibold)
    }
}
