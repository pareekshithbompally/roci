import SwiftUI

/// How Markdown reads: a reply's prose, or an aside (the model's thinking) quieter and smaller.
public enum MarkdownStyle: Sendable {
    case prose
    case aside

    var font: Font { self == .prose ? Typography.prose : Typography.callout }
    var lineSpacing: CGFloat { self == .prose ? Typography.proseLineSpacing : Typography.asideLineSpacing }
    var color: Color { self == .prose ? Palette.primaryText : Palette.secondaryText }
    var blockSpacing: CGFloat { self == .prose ? Spacing.medium : Spacing.small }
    /// An aside's headings stay its own size: it never out-shouts the answer.
    func headingFont(level: Int) -> Font {
        guard self == .prose else { return font.weight(.semibold) }
        return level <= 2 ? Typography.heading : Typography.prose.weight(.semibold)
    }
}
