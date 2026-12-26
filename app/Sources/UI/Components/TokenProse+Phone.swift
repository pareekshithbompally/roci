#if os(iOS)
    import SwiftUI
    import UIKit

    /// Text with tokens, to read: drawn as `TokenField` draws it, to at most `lines` lines; a tap on a token opens it.
    struct TokenProse: UIViewRepresentable {
        let text: TokenText
        let lines: Int?
        /// What a tap on a token does; nil for one with nothing to open.
        let open: (TextToken) -> (() -> Void)?

        func makeUIView(context: Context) -> TokenProseView { TokenProseView.make() }

        func updateUIView(_ view: TokenProseView, context: Context) {
            view.textContainer.maximumNumberOfLines = lines ?? 0
            view.show(text)
            view.open = open
        }

        func sizeThatFits(_ proposal: ProposedViewSize, uiView: TokenProseView, context: Context) -> CGSize? {
            let words = TokenWords.draw(text)
            let width = proposal.width ?? .infinity
            let tallest = lines.map(TokenWords.height(ofLines:)) ?? .greatestFiniteMagnitude
            let fitted = words.size(fitting: width, tallest: tallest)
            // No wider than its longest line, so a short message's bubble hugs it.
            return CGSize(width: min(words.size(fitting: .infinity).width, width), height: min(fitted.height, tallest))
        }
    }

    /// The text view under `TokenProse`. Its words aren't selected: a long press is the bubble's own menu.
    final class TokenProseView: UITextView {
        var open: (TextToken) -> (() -> Void)? = { _ in nil }

        static func make() -> TokenProseView {
            let view = TokenProseView(usingTextLayoutManager: true)
            view.isEditable = false
            view.isSelectable = false
            view.isScrollEnabled = false
            view.backgroundColor = .clear
            view.textContainerInset = .zero
            view.textContainer.lineFragmentPadding = 0
            view.textContainer.lineBreakMode = .byTruncatingTail
            view.addGestureRecognizer(UITapGestureRecognizer(target: view, action: #selector(takeTap)))
            view.redrawsTokens()
            return view
        }

        func show(_ text: TokenText) {
            let all = NSRange(location: 0, length: textStorage.length)
            guard TokenWords.read(textStorage, in: all) != text else { return }
            textStorage.setAttributedString(draw(text))
        }

        @objc private func takeTap(_ tap: UITapGestureRecognizer) {
            guard let index = character(at: tap.location(in: self))?.index,
                let found = textStorage.attribute(.attachment, at: index, effectiveRange: nil) as? TokenAttachment
            else { return }
            open(found.token)?()
        }

        /// VoiceOver reads the words with each token's title, and offers the tokens that open something as actions.
        override var isAccessibilityElement: Bool {
            get { true }
            set {}
        }

        override var accessibilityLabel: String? {
            get { value.plain }
            set {}
        }

        override var accessibilityCustomActions: [UIAccessibilityCustomAction]? {
            get {
                value.tokens.compactMap { token, _ in
                    open(token).map { run in
                        UIAccessibilityCustomAction(name: token.title) { _ in
                            run()
                            return true
                        }
                    }
                }
            }
            set {}
        }

        private var value: TokenText {
            TokenWords.read(textStorage, in: NSRange(location: 0, length: textStorage.length))
        }
    }
#endif
