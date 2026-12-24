import AppKit
import SwiftUI

/// The words `ProseText` shows, in the kit's styles for the system text view.
@MainActor enum ProseWords {
    /// Every word in `style`, `color` and the line spacing given.
    static func attributes(
        _ style: TextStyle, color: Color, lineSpacing: CGFloat = 0
    ) -> [NSAttributedString.Key: Any] {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineSpacing = lineSpacing
        return [
            .font: style.appKitFont(), .foregroundColor: Palette.appKit(color), .paragraphStyle: paragraph,
            .kern: style.design == .monospaced ? 0 : Typography.tracking,
        ]
    }

    /// Plain text with a search's `matches` marked, and all but the stretch being heard stepped back (`HighlightedText`).
    static func plain(
        _ text: String, style: TextStyle, color: Color, matches: [NSRange], heard: NSRange?
    ) -> NSAttributedString {
        let words = NSMutableAttributedString(string: text, attributes: attributes(style, color: color))
        if let heard {
            let all = NSRange(location: 0, length: words.length)
            words.addAttribute(.foregroundColor, value: Palette.appKitSecondaryText, range: all)
            words.addAttribute(.foregroundColor, value: Palette.appKit(Palette.heardText), range: heard)
        }
        for match in matches {
            words.addAttributes(
                [
                    .font: style.weight(Typography.matchWeight).appKitFont(),
                    .foregroundColor: Palette.appKit(Palette.matchText), .backgroundColor: Palette.noteHighlight,
                ], range: match)
        }
        return words
    }

    /// Inline Markdown in the kit's styles, as `InlineMarkdown.text` sets them; nil with a formula, which stays SwiftUI's.
    static func markdown(
        _ line: InlineMarkdown, style: TextStyle, color: Color, lineSpacing: CGFloat
    ) -> NSAttributedString? {
        let base = attributes(style, color: color, lineSpacing: lineSpacing)
        let words = NSMutableAttributedString()
        for piece in line.pieces {
            guard case .text(let text) = piece else { return nil }
            for run in text.runs {
                let marks = marks(run.inlinePresentationIntent ?? [], link: run.link, style: style)
                words.append(
                    NSAttributedString(
                        string: String(text[run.range].characters), attributes: base.merging(marks) { $1 }))
            }
        }
        return words
    }

    private static func marks(
        _ intent: InlinePresentationIntent, link: URL?, style: TextStyle
    ) -> [NSAttributedString.Key: Any] {
        let isCode = intent.contains(.code)
        var type = isCode ? Typography.inlineCode : style
        if intent.contains(.stronglyEmphasized) { type = type.weight(Typography.strongWeight) }
        var marks: [NSAttributedString.Key: Any] = [.font: type.appKitFont(isItalic: intent.contains(.emphasized))]
        if isCode { marks[.backgroundColor] = Palette.appKit(Palette.layer2) }
        if intent.contains(.strikethrough) { marks[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        if let link { marks[.link] = link }
        return marks
    }
}
