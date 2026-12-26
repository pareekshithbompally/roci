#if os(iOS)
    import UIKit

    extension UITextView {
        /// Draws the text again when the light or dark look, or the text size, changes: a token is a picture.
        func redrawsTokens() {
            registerForTraitChanges([UITraitUserInterfaceStyle.self, UITraitPreferredContentSizeCategory.self]) {
                (view: Self, _: UITraitCollection) in
                view.redrawTokens()
            }
        }

        /// `text` as it looks here, in this view's own light or dark look and text size.
        func draw(_ text: TokenText) -> NSAttributedString {
            var words = NSAttributedString()
            traitCollection.performAsCurrent { words = TokenWords.draw(text) }
            return words
        }

        private func redrawTokens() {
            guard markedTextRange == nil else { return }
            let all = NSRange(location: 0, length: textStorage.length)
            let selected = selectedRange
            let words = NSMutableAttributedString(attributedString: textStorage)
            words.addAttributes([.font: Typography.appKitProse], range: all)
            textStorage.enumerateAttribute(.attachment, in: all) { found, run, _ in
                guard let attachment = found as? TokenAttachment else { return }
                words.addAttribute(.attachment, value: TokenAttachment(attachment.token), range: run)
            }
            textStorage.setAttributedString(words)
            selectedRange = selected
            typingAttributes = TokenWords.attributes
            invalidateIntrinsicContentSize()
        }

        /// The character at `point`, and the rect it is drawn in; nil where there is none.
        func character(at point: CGPoint) -> (index: Int, rect: CGRect)? {
            guard let place = characterRange(at: point) else { return nil }
            let rect = firstRect(for: place)
            guard rect.contains(point) else { return nil }
            return (offset(from: beginningOfDocument, to: place.start), rect)
        }
    }
#endif
