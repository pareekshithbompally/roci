import AppKit
import Client
import SwiftUI
import UI

/// One message: the user's as a bubble on the right; a reply as its model's line, its parts in order (its work folded,
/// its words, what its tools showed), then its action bar.
struct MessageView: View {
    let turn: ChatTurn
    /// The chat's last message: its follow-ups show, and its text's newest words fade in as they arrive.
    let isLast: Bool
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

    /// The reply in one tree from its first word to saved. While it streams, its parts come from the live reply, which
    /// the display's clock advances; the clock pauses whenever nothing waits to show.
    private var reply: some View {
        let live = turn.isStreaming ? model.live : nil
        return TimelineView(.animation(paused: !(live?.isRevealing ?? false))) { timeline in
            replyContent(live: live)
                .onChange(of: timeline.date) { _, date in live?.advance(to: date) }
        }
    }

    private func replyContent(live: LiveReply?) -> some View {
        var shown = turn
        if let live { shown.parts = live.parts }
        let segments = shown.segments(showingTools: showToolActivity)
        let liveIndex = shown.liveIndex(in: segments)
        let identity = model.replyModel(of: turn)
        return VStack(alignment: .leading, spacing: Spacing.small) {
            header(identity, waiting: turn.isStreaming && segments.isEmpty)
            ForEach(segments) { segment in
                switch segment {
                case .activity(let steps):
                    ActivityRun(steps: steps, liveIndex: liveIndex, isOpen: isOpen)
                case .text(let text, let key):
                    MarkdownView(
                        live?.documents[key] ?? MarkdownDocument(text),
                        edge: isLast ? MarkdownView.LiveEdge(growing: live != nil) : nil)
                case .view(let call, _):
                    if let view = call.output?.meta?.view { ResultViewCard(view: view) }
                }
            }
            // A failed reply shows what it did, then why it stopped: the same live and reloaded.
            if let error = turn.error { FailureNote(error) }
            if !turn.isStreaming, turn.error == nil, !turn.text.isEmpty {
                ReplyActionBar(
                    turn: turn, modelTitle: identity.title, suggestions: isLast ? model.suggestions : [],
                    readAloud: readAloud,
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

    private var readAloud: ReplyActionBar.ReadAloudState {
        guard model.readingAloud == turn.id else { return .idle }
        return model.preparingSpeech ? .preparing : .speaking
    }

    private func isOpen(_ step: String) -> Binding<Bool> {
        let key = ChatViewModel.thoughtKey(turn: turn.id, step: step)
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
