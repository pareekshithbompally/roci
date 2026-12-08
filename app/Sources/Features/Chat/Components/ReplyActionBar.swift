import Client
import SwiftUI
import UI

/// Under a finished reply: its sources and suggestions' label, then Copy, Read aloud and details; suggestions below.
struct ReplyActionBar: View {
    let turn: ChatTurn
    let modelTitle: String
    let suggestions: [String]
    let readAloud: ReadAloudState
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void
    @State private var showsDetails = false

    enum ReadAloudState {
        case idle, preparing, speaking
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            Divider().padding(.top, Spacing.small).padding(.bottom, Spacing.xSmall)
            HStack(spacing: Spacing.small) {
                if !suggestions.isEmpty {
                    Text("Suggestions").font(Typography.label).foregroundStyle(Palette.tertiaryText)
                }
                if !turn.sources.isEmpty { SourcesBar(sources: turn.sources) }
                Spacer(minLength: 0)
                HStack(spacing: Spacing.xSmall) {
                    CopyButton(turn.text, help: String(localized: "Copy message"))
                    readAloudButton
                    IconButton("ellipsis", help: String(localized: "Details")) { showsDetails.toggle() }
                        .factsPopover(isPresented: $showsDetails, sections: details)
                }
            }
            if !suggestions.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(suggestions, id: \.self) { suggestion in
                        Button {
                            onSuggestion(suggestion)
                        } label: {
                            Row(
                                suggestion, systemImage: "arrow.right", tint: Palette.tertiaryText, size: .compact,
                                lines: 2)
                        }
                        .buttonStyle(.plain)
                    }
                }
                // The rows' text sits on the column's edge; their hover ground hangs outside it.
                .padding(.horizontal, -Spacing.snug)
            }
        }
    }

    @ViewBuilder private var readAloudButton: some View {
        switch readAloud {
        case .idle:
            IconButton("speaker.wave.2", help: String(localized: "Read aloud"), action: onReadAloud)
        case .preparing:
            ProgressView()
                .controlSize(.small)
                .frame(width: Control.small, height: Control.small)
                .help(String(localized: "Getting the voice ready"))
        case .speaking:
            IconButton("stop.fill", help: String(localized: "Stop reading"), action: onReadAloud)
        }
    }

    /// Who wrote it and when, the tokens it read and wrote, and how fast, when it recorded them.
    private var details: [FactSection] {
        var facts = [Fact(String(localized: "Sent"), turn.createdAt.formatted(date: .abbreviated, time: .shortened))]
        if !modelTitle.isEmpty { facts.insert(Fact(String(localized: "Model"), modelTitle), at: 0) }
        if let input = turn.usage?.inputTokens { facts.append(Fact(String(localized: "Tokens in"), input.formatted())) }
        if let output = turn.usage?.outputTokens {
            facts.append(Fact(String(localized: "Tokens out"), output.formatted()))
        }
        if let speed = turn.tokensPerSecond { facts.append(Fact(String(localized: "Speed"), ReplyWords.speed(speed))) }
        return [FactSection(facts: facts)]
    }
}
