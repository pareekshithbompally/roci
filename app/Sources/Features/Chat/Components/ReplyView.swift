import Client
import SwiftUI
import UI

/// A reply: its model's line, its parts in order (its work folded, its words, what its tools showed), then its action
/// bar. One tree from its first word to saved: while it streams its parts come from the live reply, and only the
/// paragraph being written redraws as its words fade in (`LiveText`).
struct ReplyView: View {
    let turn: ChatTurn
    /// The reply as it streams in; nil once it is saved.
    let live: LiveReply?
    let model: ModelIdentity
    /// Its follow-ups: the chat's last reply's, none on earlier ones.
    let suggestions: [String]
    let readAloud: ReplyActionBar.ReadAloudState
    let showToolActivity: Bool
    /// A work section's open state, by its key in the reply.
    let isOpen: (String) -> Binding<Bool>
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void

    var body: some View {
        var shown = turn
        if let live { shown.parts = live.parts }
        let segments = shown.segments(showingTools: showToolActivity)
        let liveIndex = shown.liveIndex(in: segments)
        return VStack(alignment: .leading, spacing: Spacing.small) {
            header(waiting: turn.isStreaming && segments.isEmpty && live?.preparing.isEmpty != false)
            ForEach(segments) { segment in
                switch segment {
                case .activity(let steps):
                    ActivityRun(steps: steps, liveIndex: liveIndex, isOpen: isOpen)
                case .text(let text, let run):
                    if let live { LiveText(live: live, run: run) } else { MarkdownView(text) }
                case .view(let call, _):
                    if let view = call.output?.meta?.view { ResultViewCard(view: view) }
                }
            }
            // A call the model has begun shows at once, before its arguments are in.
            ForEach(Array((live?.preparing ?? []).enumerated()), id: \.offset) { _, name in
                let preparing = ToolCallTitle.preparing(name)
                ActivityLabel(preparing.title, glyph: .symbol(preparing.symbol), running: true)
            }
            // A failed reply shows what it did, then why it stopped: the same live and reloaded.
            if let error = turn.error { FailureNote(error) }
            if !turn.isStreaming, turn.error == nil, !turn.text.isEmpty {
                ReplyActionBar(
                    turn: turn, modelTitle: model.title, suggestions: suggestions, readAloud: readAloud,
                    onReadAloud: onReadAloud, onSuggestion: onSuggestion)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The model's logo (a light running round it while it works) and its name; before anything of the reply shows,
    /// what it waits on.
    private func header(waiting: Bool) -> some View {
        HStack(spacing: Spacing.small) {
            LogoTile(model.logo, size: IconSize.small, working: turn.isStreaming)
                .frame(width: IconSize.rowGlyph)
            if waiting {
                status
            } else {
                Text(model.title).lineLimit(1)
            }
        }
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
    }

    /// A local model loading, with its share when the runtime gives one; else the wait on the provider, counted.
    @ViewBuilder private var status: some View {
        if let progress = live?.progress {
            Text(ReplyWords.loading(progress.stage)).lineLimit(1)
            if let percent = progress.percent { ProgressRing(Double(percent) / 100) }
        } else {
            TimelineView(.periodic(from: turn.createdAt, by: Motion.clockTick)) { context in
                Text(ReplyWords.waiting(for: model.provider, since: turn.createdAt, at: context.date)).lineLimit(1)
            }
        }
    }
}

/// The paragraph being written: its blocks as they close, its newest words fading in. The fade's drawing clock runs only
/// while words move, and only this text redraws with it.
private struct LiveText: View {
    let live: LiveReply
    let run: Int

    var body: some View {
        TimelineView(.animation(paused: !live.isMoving)) { timeline in
            MarkdownView(
                live.documents[run] ?? MarkdownDocument(),
                edge: MarkdownView.LiveEdge(ages: live.ages(of: run, at: timeline.date)))
        }
    }
}
