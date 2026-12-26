#if os(macOS)
    import Foundation

    /// A word read from a scanned page's picture: the line it is on, and its box in the page's points.
    public struct ScannedWord: Sendable, Equatable {
        let text: String
        let line: Int
        let box: CGRect

        public init(text: String, line: Int, box: CGRect) {
            self.text = text
            self.line = line
            self.box = box
        }
    }

    extension DocumentPlace {
        /// Where the quote stands among a scanned page's `words`, one box to a line; empty when it isn't there.
        func lines(in words: [ScannedWord]) -> [CGRect] {
            var text = ""
            var spans: [NSRange] = []
            var end = 0
            for word in words {
                let length = word.text.utf16.count
                spans.append(NSRange(location: end, length: length))
                text += word.text + " "
                end += length + 1
            }
            guard let quoted = quoteRange(in: text) else { return [] }
            var lines: [(number: Int, box: CGRect)] = []
            for (word, span) in zip(words, spans) where NSIntersectionRange(span, quoted).length > 0 {
                if let last = lines.last, last.number == word.line {
                    lines[lines.count - 1].box = last.box.union(word.box)
                } else {
                    lines.append((word.line, word.box))
                }
            }
            return lines.map(\.box)
        }
    }
#endif
