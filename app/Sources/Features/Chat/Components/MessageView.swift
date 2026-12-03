import AppKit
import Client
import SwiftUI
import UI

/// One message: the user's as a bubble on the right; a reply as its parts in order, then its sources and actions.
struct MessageView: View {
    let turn: ChatTurn
    let showToolActivity: Bool
    let isThoughtOpen: (Int) -> Binding<Bool>

    var body: some View {
        if turn.isUser { question } else { reply }
    }

    private var question: some View {
        HStack {
            Spacer(minLength: Layout.bubbleInset)
            VStack(alignment: .trailing, spacing: Spacing.xSmall) {
                if !turn.mentionIds.isEmpty || !turn.files.isEmpty { chips }
                Text(turn.text)
                    .font(Typography.prose)
                    .lineSpacing(Typography.proseLineSpacing)
                    .textSelection(.enabled)
                    .padding(.horizontal, Spacing.large)
                    .padding(.vertical, Spacing.small + Spacing.hairline)
                    .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
            }
        }
        .contextMenu { Button("Copy") { copy(turn.text) } }
    }

    private var chips: some View {
        HStack(spacing: Spacing.small) {
            ForEach(turn.mentionIds, id: \.self) { id in
                if let meeting = turn.mentions.first(where: { $0.id == id }) {
                    Label(meeting.title, systemImage: "waveform")
                } else {
                    Label("Removed meeting", systemImage: "waveform.slash")
                }
            }
            ForEach(turn.files, id: \.path) { file in
                Label(file.filename, systemImage: file.isImage ? "photo" : "doc")
            }
        }
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
    }

    private var reply: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            if let label = turn.modelLabel, !label.isEmpty {
                Label(label, systemImage: "sparkle")
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
            }
            if turn.parts.isEmpty, turn.isStreaming {
                ShimmerText(String(localized: "Working…")).font(Typography.body)
            }
            ForEach(Array(turn.parts.enumerated()), id: \.offset) { index, part in
                switch part {
                case .text(let text):
                    if turn.isError {
                        Label(text, systemImage: "exclamationmark.triangle")
                            .font(Typography.body)
                            .foregroundStyle(Palette.failure)
                    } else {
                        MarkdownView(text)
                    }
                case .reasoning(let text):
                    ReasoningBlock(
                        text: text, isActive: turn.isStreaming && index == turn.parts.count - 1,
                        isOpen: isThoughtOpen(index))
                case .tool(let call):
                    if showToolActivity || call.output?.meta?.view != nil { ToolCallRow(call: call) }
                case .source, .stepStart, .mentions, .file:
                    EmptyView()
                }
            }
            if !turn.sources.isEmpty { sources }
            if !turn.isStreaming, !turn.text.isEmpty { actions }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var sources: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            Text("Sources").font(Typography.callout).foregroundStyle(Palette.secondaryText)
            ForEach(turn.sources, id: \.url) { source in
                if let url = URL(string: source.url) {
                    Link(destination: url) {
                        Label(
                            source.title?.isEmpty == false ? source.title ?? "" : url.host() ?? source.url,
                            systemImage: "globe")
                    }
                    .font(Typography.body)
                }
            }
        }
    }

    private var actions: some View {
        HStack(spacing: Spacing.medium) {
            Button("Copy", systemImage: "doc.on.doc") { copy(turn.text) }
                .help("Copy")
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        .font(Typography.body)
        .foregroundStyle(Palette.secondaryText)
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
