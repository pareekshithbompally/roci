import AppKit
import Client
import SwiftUI
import UI

/// One message: the user's as a bubble on the right; a reply as its model's line, its parts in order (its work folded,
/// its words, what its tools showed), then its action bar.
struct MessageView: View {
    let turn: ChatTurn
    /// The turn's position, for its sections' open state.
    let index: Int
    let model: ChatViewModel
    let showToolActivity: Bool
    @State private var columnWidth: CGFloat = 0

    var body: some View {
        if turn.isUser { question } else { reply }
    }

    // MARK: Question

    private var question: some View {
        VStack(alignment: .trailing, spacing: Spacing.compact) {
            if !turn.mentionIds.isEmpty || !turn.files.isEmpty { chips }
            Text(turn.text)
                .font(Typography.prose)
                .lineSpacing(Typography.proseLineSpacing)
                .textSelection(.enabled)
                .padding(.horizontal, Layout.bubblePadding)
                .padding(.vertical, Spacing.small)
                .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
                .contextMenu { Button("Copy") { copy(turn.text) } }
        }
        .frame(maxWidth: columnWidth > 0 ? columnWidth * Layout.bubbleMaxShare : .infinity, alignment: .trailing)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .onGeometryChange(for: CGFloat.self) {
            $0.size.width
        } action: {
            columnWidth = $0
        }
    }

    private var chips: some View {
        HStack(spacing: Spacing.compact) {
            ForEach(turn.mentionIds, id: \.self) { id in
                if let meeting = turn.mentions.first(where: { $0.id == id }) {
                    ContextChip(meeting.title, systemImage: SessionSymbol.meeting)
                } else {
                    ContextChip(String(localized: "Removed meeting"), systemImage: "waveform.slash")
                }
            }
            ForEach(turn.files, id: \.path) { file in
                ContextChip(file.filename, systemImage: file.isImage ? "photo" : "doc")
            }
        }
    }

    // MARK: Reply

    private var reply: some View {
        let segments = turn.segments(showingTools: showToolActivity)
        let liveIndex = turn.liveIndex(in: segments)
        let identity = model.replyModel(of: turn)
        return VStack(alignment: .leading, spacing: Spacing.small) {
            header(identity, waiting: turn.isStreaming && segments.isEmpty)
            if turn.isError {
                FailureNote(turn.text)
            } else {
                ForEach(segments) { segment in
                    switch segment {
                    case .activity(let steps):
                        ActivityRun(steps: steps, liveIndex: liveIndex, isOpen: isOpen)
                    case .text(let text, _):
                        MarkdownView(text)
                    case .view(let call, _):
                        if let view = call.output?.meta?.view { ResultViewCard(view: view) }
                    }
                }
            }
            if !turn.isStreaming, !turn.isError, !turn.text.isEmpty {
                ReplyActionBar(
                    turn: turn, modelTitle: identity.title, suggestions: suggestions, readAloud: readAloud,
                    onReadAloud: { model.toggleReadAloud(turn) }, onSuggestion: model.send(suggestion:))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The model's logo (a light running round it while it works) and its name; before the first word, what it's doing.
    private func header(_ identity: (logo: String, title: String), waiting: Bool) -> some View {
        HStack(spacing: Spacing.small) {
            LogoTile(identity.logo, size: IconSize.small, working: turn.isStreaming)
                .frame(width: IconSize.rowGlyph)
            Text(waiting ? status : identity.title)
                .foregroundStyle(Palette.secondaryText)
                .lineLimit(1)
        }
        .font(Typography.callout)
    }

    private var status: String {
        model.loadingModel ? String(localized: "Loading the model…") : String(localized: "Working…")
    }

    /// The last reply's follow-ups; none on earlier replies.
    private var suggestions: [String] {
        model.turns.last?.id == turn.id ? model.suggestions : []
    }

    private var readAloud: ReplyActionBar.ReadAloudState {
        guard model.readingAloud == turn.id else { return .idle }
        return model.preparingSpeech ? .preparing : .speaking
    }

    private func isOpen(_ step: String) -> Binding<Bool> {
        let key = ChatViewModel.thoughtKey(turn: index, step: step)
        return Binding(
            get: { model.openThoughts.contains(key) },
            set: { open in
                if open { model.openThoughts.insert(key) } else { model.openThoughts.remove(key) }
            })
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
