#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Under a finished reply on the iPhone: Copy and ⋯, which holds the rest, then the next questions.
    struct PhoneReplyBar: View {
        let turn: ChatTurn
        let usage: [FactSection]
        let suggestions: [String]
        let onSuggestion: (String) -> Void
        @State private var showsSources = false
        @State private var showsUsage = false
        @ScaledSize(limit: Layout.controlGrowth) private var iconInset = Control.iconInset

        var body: some View {
            VStack(alignment: .leading, spacing: Spacing.small) {
                HStack(spacing: Spacing.small) {
                    CopyButton(turn.plainText, help: ReplyWords.copy)
                    more
                }
                // The last symbol, not its clear edge, ends on the text's line.
                .padding(.trailing, -iconInset)
                .frame(maxWidth: .infinity, alignment: .trailing)
                if !suggestions.isEmpty { suggestionList }
            }
            .bottomSheet(ReplyWords.sources(turn.sources.count), isPresented: $showsSources) {
                SourcesList(sources: turn.sources)
            }
            .bottomSheet(ReplyWords.turnUsage, isPresented: $showsUsage) {
                List { FactListRows(sections: usage) }.groupedCards()
            }
        }

        private var more: some View {
            Menu {
                ShareLink(item: turn.plainText)
                if !turn.sources.isEmpty {
                    Button(ReplyWords.sources(turn.sources.count), systemImage: "text.book.closed") {
                        showsSources = true
                    }
                }
                Button(ReplyWords.turnUsage, systemImage: "gauge.with.dots.needle.33percent") { showsUsage = true }
            } label: {
                BoxedSymbol("ellipsis")
            }
            .menuStyle(.button)
            .buttonStyle(.icon)
            .accessibilityLabel(ReplyWords.more)
        }

        /// The next questions as plain lines with room round them; a tap sends one.
        private var suggestionList: some View {
            WrittenOn(suggestions, since: turn.suggestedAt) { suggestion in
                Button {
                    onSuggestion(suggestion)
                } label: {
                    HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                        Image(systemName: "arrow.turn.down.right")
                            .font(Typography.callout)
                            .foregroundStyle(Palette.tertiaryText)
                        Text(suggestion)
                            .font(Typography.body)
                            .foregroundStyle(Palette.secondaryText)
                            .multilineTextAlignment(.leading)
                    }
                    .padding(.vertical, Spacing.small)
                    .frame(maxWidth: .infinity, minHeight: Control.touch, alignment: .leading)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
    }
#endif
