import AppKit
import Client
import SwiftUI
import UI

/// One message: the user's as a bubble; a reply as its parts in order, then its sources and actions.
struct MessageView: View {
    let turn: ChatTurn
    let showToolActivity: Bool
    var onSpeak: ((String) -> Void)?

    var body: some View {
        if turn.isUser {
            HStack {
                Spacer(minLength: 80)
                VStack(alignment: .trailing, spacing: Spacing.xSmall) {
                    if !turn.mentionIds.isEmpty {
                        HStack {
                            ForEach(turn.mentionIds, id: \.self) { id in
                                if let meeting = turn.mentions.first(where: { $0.id == id }) {
                                    Label(meeting.title, systemImage: "waveform")
                                } else {
                                    Label("Removed meeting", systemImage: "waveform.slash")
                                }
                            }
                        }
                        .font(Typography.caption)
                        .foregroundStyle(Palette.secondaryText)
                    }
                    ForEach(turn.files, id: \.path) { file in
                        Label(file.filename, systemImage: file.isImage ? "photo" : "doc")
                            .font(Typography.caption)
                            .foregroundStyle(Palette.secondaryText)
                    }
                    Text(turn.text)
                        .textSelection(.enabled)
                        .padding(.horizontal, Spacing.medium)
                        .padding(.vertical, Spacing.small)
                        .background(Palette.accent.opacity(0.16), in: .rect(cornerRadius: Radius.large))
                }
            }
            .contextMenu { Button("Copy") { copy(turn.text) } }
        } else {
            reply
        }
    }

    private var reply: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            if let label = turn.modelLabel, !label.isEmpty {
                Label(label, systemImage: "sparkle")
                    .font(Typography.caption)
                    .foregroundStyle(Palette.secondaryText)
            }
            if turn.parts.isEmpty, turn.isStreaming {
                ShimmerText(String(localized: "Working…"))
            }
            ForEach(Array(turn.parts.enumerated()), id: \.offset) { index, part in
                switch part {
                case .text(let text):
                    if turn.isError {
                        Label(text, systemImage: "exclamationmark.triangle")
                            .foregroundStyle(Palette.failure)
                    } else {
                        MarkdownView(text)
                    }
                case .reasoning(let text):
                    ReasoningBlock(text: text, isActive: turn.isStreaming && index == turn.parts.count - 1)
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
            Text("Sources").font(Typography.caption).foregroundStyle(Palette.secondaryText)
            ForEach(turn.sources, id: \.url) { source in
                if let url = URL(string: source.url) {
                    Link(destination: url) {
                        Label(
                            source.title?.isEmpty == false ? source.title ?? "" : url.host() ?? source.url,
                            systemImage: "globe")
                    }
                    .font(Typography.callout)
                }
            }
        }
    }

    private var actions: some View {
        HStack(spacing: Spacing.medium) {
            Button("Copy", systemImage: "doc.on.doc") { copy(turn.text) }
            if let onSpeak {
                Button("Read Aloud", systemImage: "speaker.wave.2") { onSpeak(turn.text) }
            }
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        .foregroundStyle(Palette.secondaryText)
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
