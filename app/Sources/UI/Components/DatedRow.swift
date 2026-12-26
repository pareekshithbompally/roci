#if os(iOS)
    import SwiftUI

    /// An iPhone list's row: what it is, on one line, and when, quiet at its end. A search's words are marked.
    public struct DatedRow: View {
        /// The words round a match, under a title.
        public struct Excerpt {
            let text: String
            let ranges: [Range<Int>]

            public init(_ text: String, ranges: [Range<Int>]) {
                self.text = text
                self.ranges = ranges
            }
        }

        private let title: String
        private let ranges: [Range<Int>]
        private let excerpt: Excerpt?
        private let when: String

        /// `ranges`: the matched words in `title`, as UTF-8 byte ranges.
        public init(_ title: String, ranges: [Range<Int>] = [], excerpt: Excerpt? = nil, when: String) {
            self.title = title
            self.ranges = ranges
            self.excerpt = excerpt
            self.when = when
        }

        public var body: some View {
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                    line(title, ranges)
                        .font(Typography.body)
                        .foregroundStyle(Palette.primaryText)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Text(when)
                        .font(Typography.callout.monospacedDigit())
                        .foregroundStyle(Palette.secondaryText)
                        .fixedSize()
                }
                if let excerpt {
                    line(excerpt.text, excerpt.ranges)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
        }

        private func line(_ text: String, _ ranges: [Range<Int>]) -> some View {
            HighlightedText(text: text, ranges: ranges).lineLimit(1).truncationMode(.tail)
        }
    }

    #Preview("Dated row") {
        List {
            DatedRow("Launch checklist", when: "14:05")
            DatedRow(String(repeating: "Ask Priya about the beta invite before Friday. ", count: 4), when: "Yesterday")
            DatedRow(
                "Launch review", ranges: [0..<6], excerpt: .init("What is open for the launch?", ranges: [21..<27]),
                when: "Fri")
        }
        .groupedCards()
    }
#endif
