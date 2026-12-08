import Client
import SwiftUI
import UI

/// Under a finished reply, after a hairline: on the left its follow-up suggestions' label and its web sources; on the
/// right Copy, Read aloud and its details. The last reply's suggestions follow as rows that send.
struct ReplyActionBar: View {
    let turn: ChatTurn
    let modelTitle: String
    let suggestions: [String]
    let readAloud: ReadAloudState
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void
    @Environment(\.openURL) private var openURL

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
                if !turn.sources.isEmpty { sources }
                Spacer(minLength: 0)
                HStack(spacing: Spacing.xSmall) {
                    CopyButton(turn.text, help: String(localized: "Copy message"))
                    readAloudButton
                    IconMenu("ellipsis", help: String(localized: "Details")) { details }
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

    /// The web pages the reply drew on, in a menu that opens each in the browser.
    private var sources: some View {
        Menu {
            ForEach(turn.sources, id: \.url) { source in
                if let url = URL(string: source.url) {
                    Button(source.title?.isEmpty == false ? source.title ?? "" : url.host() ?? source.url) {
                        openURL(url)
                    }
                }
            }
        } label: {
            Label(
                turn.sources.count == 1
                    ? String(localized: "1 web source") : String(localized: "\(turn.sources.count) web sources"),
                systemImage: "globe")
        }
        .menuStyle(.button)
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
    }

    /// Who wrote it and when, the tokens it read and wrote, and how fast, when it recorded them.
    @ViewBuilder private var details: some View {
        if !modelTitle.isEmpty { Text(modelTitle) }
        Text(turn.createdAt.formatted(date: .abbreviated, time: .shortened))
        if let input = turn.usage?.inputTokens, let output = turn.usage?.outputTokens {
            Text("Tokens: \(input.formatted()) in · \(output.formatted()) out")
        }
        if let speed = turn.tokensPerSecond { Text(ReplyWords.speed(speed)) }
    }
}
