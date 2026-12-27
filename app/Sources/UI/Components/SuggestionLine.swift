#if os(iOS)
    import SwiftUI

    /// The words offered over the iPhone keyboard's keys, each an equal share of the line.
    public struct SuggestionLine: View {
        public struct Word: Equatable, Sendable {
            let text: String
            let isTyped: Bool
            let isChosen: Bool

            /// `isTyped`: the letters as they are, shown in quotes; `isChosen`: what the word becomes by itself.
            public init(_ text: String, isTyped: Bool = false, isChosen: Bool = false) {
                self.text = text
                self.isTyped = isTyped
                self.isChosen = isChosen
            }
        }

        private let words: [Word]
        private let onPick: (Int) -> Void

        init(_ words: [Word], onPick: @escaping (Int) -> Void) {
            self.words = words
            self.onPick = onPick
        }

        public var body: some View {
            HStack(spacing: .zero) {
                ForEach(Array(words.enumerated()), id: \.offset) { place, word in
                    if place > 0 { Divider().padding(.vertical, Spacing.small) }
                    Button {
                        onPick(place)
                    } label: {
                        Text(verbatim: word.isTyped ? "“\(word.text)”" : word.text)
                            .font(Typography.body)
                            .foregroundStyle(word.isChosen ? Palette.primaryText : Palette.secondaryText)
                            .lineLimit(1)
                            .padding(.horizontal, Spacing.small)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .background(word.isChosen ? Palette.key : .clear, in: .capsule)
                            .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(word.text)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .padding(.vertical, Spacing.xSmall)
        }
    }

    #Preview("Suggestions") {
        VStack(spacing: Spacing.large) {
            SuggestionLine([.init("teh", isTyped: true), .init("the", isChosen: true), .init("then")]) { _ in }
            SuggestionLine([.init("you"), .init("the"), .init("him")]) { _ in }
        }
        .fixedSize(horizontal: false, vertical: true)
        .background(Palette.layer2)
    }
#endif
