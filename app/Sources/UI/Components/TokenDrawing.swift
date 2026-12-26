import SwiftUI

/// A token's look: its symbol and title on a quiet rounded ground, as high as a line of prose.
struct TokenDrawing {
    let symbol: String
    let title: NSAttributedString
    let titleWidth: CGFloat
    let size: CGSize

    init(_ token: TextToken) {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineBreakMode = .byTruncatingMiddle
        let font = Typography.appKitProse
        symbol = token.systemImage
        title = NSAttributedString(
            string: token.title,
            attributes: [
                .font: font, .foregroundColor: Palette.appKitText, .kern: Typography.tracking,
                .paragraphStyle: paragraph,
            ])
        titleWidth = min(title.size().width.rounded(.up), Layout.chipMaxWidth)
        size = CGSize(
            width: Self.titleStart + titleWidth + Spacing.compact,
            height: font.ascender.rounded(.up) + Self.descent)
    }

    /// Below the baseline, in whole points as the line has it, so the title sits on the line's own baseline.
    static var descent: CGFloat { -Typography.appKitProse.descender.rounded(.down) }
    static var titleStart: CGFloat { Spacing.xSmall + symbolColumn + Spacing.hairline }
}
