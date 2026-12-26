import SwiftUI

/// The words a `TokenField` and a `TokenProse` show: the composer's prose, each token one attachment in it.
@MainActor enum TokenWords {
    /// The composer's prose, as SwiftUI sets it.
    static var attributes: [NSAttributedString.Key: Any] {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineSpacing = Typography.proseLineSpacing
        return [
            .font: Typography.appKitProse, .foregroundColor: Palette.appKitText, .kern: Typography.tracking,
            .paragraphStyle: paragraph,
        ]
    }

    static func draw(_ text: TokenText) -> NSAttributedString {
        let words = NSMutableAttributedString()
        for piece in text.pieces { words.append(draw(piece)) }
        return words
    }

    static func draw(_ piece: TokenText.Piece) -> NSAttributedString {
        switch piece {
        case .text(let text): return NSAttributedString(string: text, attributes: attributes)
        case .token(let token):
            let drawn = NSMutableAttributedString(attachment: TokenAttachment(token))
            let whole = NSRange(location: 0, length: drawn.length)
            drawn.addAttributes(attributes, range: whole)
            #if os(macOS)
                drawn.addAttributes([.cursor: NSCursor.arrow, .toolTip: token.note ?? token.title], range: whole)
            #endif
            return drawn
        }
    }

    /// What the text view holds in `range`, its attachments as the tokens they are.
    static func read(_ words: NSAttributedString, in range: NSRange) -> TokenText {
        var pieces: [TokenText.Piece] = []
        words.enumerateAttribute(.attachment, in: range) { found, run, _ in
            if let attachment = found as? TokenAttachment {
                pieces.append(.token(attachment.token))
            } else {
                pieces.append(.text((words.string as NSString).substring(with: run)))
            }
        }
        return TokenText(pieces)
    }

    /// How tall `lines` lines of the prose are.
    static func height(ofLines lines: Int) -> CGFloat {
        let font = Typography.appKitProse
        let line = (font.ascender - font.descender + font.leading).rounded(.up)
        return CGFloat(lines) * (line + Typography.proseLineSpacing) - Typography.proseLineSpacing
    }

    /// A field's height: as tall as its text in `width`, from one line to `Layout.composerMaxLines`.
    static func height(of text: NSAttributedString, fitting width: CGFloat) -> CGFloat {
        let tallest = height(ofLines: Layout.composerMaxLines)
        let words = NSMutableAttributedString(attributedString: text)
        // An empty last line is measured only once something is on it.
        if text.string.isEmpty || text.string.last?.isNewline == true {
            words.append(NSAttributedString(string: " ", attributes: attributes))
        }
        return min(max(words.size(fitting: width, tallest: tallest).height, height(ofLines: 1)), tallest)
    }
}
