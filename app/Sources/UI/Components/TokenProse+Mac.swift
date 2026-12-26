#if os(macOS)
    import AppKit
    import SwiftUI

    /// Text with tokens, to read: drawn as `TokenField` draws it, to at most `lines` lines; a click on a token opens it.
    struct TokenProse: NSViewRepresentable {
        let text: TokenText
        let lines: Int?
        /// What a click on a token does; nil for one with nothing to open.
        let open: (TextToken) -> (() -> Void)?

        func makeNSView(context: Context) -> ProseTextView {
            let view = ProseTextView.make()
            view.textContainer?.lineBreakMode = .byTruncatingTail
            return view
        }

        func updateNSView(_ view: ProseTextView, context: Context) {
            view.textContainer?.maximumNumberOfLines = lines ?? 0
            view.show(words, heard: nil)
            view.openLink = { url in
                let tokens = text.tokens
                guard let index = tokens.indices.first(where: { Self.link(to: $0) == url }) else { return }
                open(tokens[index].token)?()
            }
        }

        func sizeThatFits(_ proposal: ProposedViewSize, nsView: ProseTextView, context: Context) -> CGSize? {
            let width = proposal.width ?? .infinity
            let tallest = lines.map(TokenWords.height(ofLines:)) ?? .greatestFiniteMagnitude
            let fitted = words.size(fitting: width, tallest: tallest)
            // No wider than its longest line, so a short message's bubble hugs it.
            return CGSize(width: min(words.size(fitting: .infinity).width, width), height: min(fitted.height, tallest))
        }

        /// The text as drawn, each token that opens something a link.
        private var words: NSAttributedString {
            let words = NSMutableAttributedString()
            var index = 0
            for piece in text.pieces {
                let drawn = NSMutableAttributedString(attributedString: TokenWords.draw(piece))
                if case .token(let token) = piece {
                    if open(token) != nil, let link = Self.link(to: index) {
                        drawn.addAttribute(.link, value: link, range: NSRange(location: 0, length: drawn.length))
                    }
                    index += 1
                }
                words.append(drawn)
            }
            return words
        }

        /// The address a token's place in the text has inside the view.
        private static func link(to index: Int) -> URL? { URL(string: "token:\(index)") }
    }
#endif
