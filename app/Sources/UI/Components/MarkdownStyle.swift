import SwiftUI

/// How Markdown reads: a reply's prose, or an aside (the model's thinking) quieter and smaller. The prose's spacing was
/// measured from Claude's desktop app (2026-12-08, `docs/plans/chat-flow.md`): its text size and line height already
/// matched; headings, lists and the room around them were set from it.
public enum MarkdownStyle: Sendable {
    case prose
    case aside

    var font: TextStyle { self == .prose ? Typography.prose : Typography.callout }
    var lineSpacing: CGFloat { self == .prose ? Typography.proseLineSpacing : Typography.asideLineSpacing }
    var color: Color { self == .prose ? Palette.primaryText : Palette.secondaryText }
    /// The gap after a block (paragraph, list, table, code): the old app's 0.75em, 0.5em in an aside.
    var blockSpacing: CGFloat { self == .prose ? Spacing.snug : Spacing.compact }
    /// Between a list's items (Claude: lines 24 pt apart across items).
    var itemSpacing: CGFloat { self == .prose ? Spacing.small : Spacing.hairline }
    /// Above a heading that follows other blocks: roomier than a block gap, so a heading leads its section.
    var headingSpacing: CGFloat { self == .prose ? Spacing.large : Spacing.compact }
    /// Under a heading, before its text (Claude: 14 pt ink to ink).
    var headingGap: CGFloat { self == .prose ? Spacing.medium : Spacing.hairline }
    /// The extra room before and after a list, beyond the block gap (Claude: 18.5 pt before, 29.5 pt after, ink to ink).
    var listLead: CGFloat { self == .prose ? Spacing.xSmall : 0 }
    var listTrail: CGFloat { self == .prose ? Spacing.large : 0 }
    /// Major headings (levels 1 and 2) a step above the text, the rest at the text's own size, all emphasized; an
    /// aside's headings stay its own size, so it never out-shouts the answer.
    func headingFont(level: Int) -> TextStyle {
        guard self == .prose else { return font.weight(Typography.strongWeight) }
        return level <= 2 ? Typography.heading : Typography.proseStrong
    }
}
