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
    /// What Read Aloud is saying now in this reply, lit in its text.
    let spoken: SpokenHighlight?
    let model: ModelIdentity
    /// Its follow-ups: the chat's last reply's, none on earlier ones.
    let suggestions: [String]
    let readAloud: ReplyActionBar.ReadAloudState
    let showToolActivity: Bool
    /// An app path (a file a tool made) as the file on disk.
    let fileURL: (String) -> URL
    /// A work section's open state, by its key in the reply.
    let isOpen: (String) -> Binding<Bool>
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void
    /// Continues a reply that stopped at a limit: the chat's last reply only, nil on earlier ones.
    let onContinue: (() -> Void)?
    /// What a failed reply's error offers, as its button (open its Settings pane, or ask again); nil offers none.
    let recoveryAction: (Recovery) -> (title: String, run: () -> Void)?

    var body: some View {
        var shown = turn
        if let live { shown.parts = live.parts }
        let segments = shown.segments(showingTools: showToolActivity, preparing: live?.preparing ?? [])
        let liveIndex = shown.liveIndex(in: segments)
        return VStack(alignment: .leading, spacing: Spacing.small) {
            header(waiting: turn.isStreaming && segments.isEmpty)
            ForEach(segments) { segment in
                switch segment {
                case .activity(let steps):
                    ActivityRun(steps: steps, liveIndex: liveIndex, isOpen: isOpen)
                case .text(let text, let run):
                    if let live {
                        LiveText(live: live, run: run)
                    } else {
                        MarkdownView(text, highlight: spoken, anchor: Outline.id(turn.id, run))
                    }
                case .view(let call, _):
                    if let view = call.output?.meta?.view { ResultViewCard(view: view) }
                case .media(let files, _):
                    ForEach(files, id: \.path) { ReplyMedia(media: $0, url: fileURL($0.path)) }
                }
            }
            // A part arriving eases in and the rest make room, rather than jumping.
            .transition(.opacity)
            // A failed reply shows what it did, then why it stopped: the same live and reloaded.
            if let error = turn.error {
                FailureNote(error.text, action: recoveryAction(error.recovery))
            }
            if !turn.isStreaming, let stop = limitReached {
                LimitNote(reason: stop, onContinue: onContinue)
            }
            if !turn.isStreaming, turn.error == nil, !turn.text.isEmpty {
                ReplyActionBar(
                    turn: turn, modelTitle: model.title, suggestions: suggestions, readAloud: readAloud,
                    onReadAloud: onReadAloud, onSuggestion: onSuggestion)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .motion(Motion.standard, value: segments.map(\.id))
    }

    /// Why the reply stopped short, when it hit a limit.
    private var limitReached: String? {
        if turn.callLimitReached { return ReplyWords.callLimitReached }
        if turn.lengthLimitReached { return ReplyWords.lengthLimitReached }
        return nil
    }

    /// The model's logo (a light running round it while it works) and its name; before anything of the reply shows,
    /// what it waits on.
    private func header(waiting: Bool) -> some View {
        HStack(spacing: Spacing.small) {
            LogoTile(model.logo, size: IconSize.small, working: turn.isStreaming)
                .frame(width: IconSize.rowGlyph)
            // What it waits on, then the model's name once the reply starts: one line rolling over.
            Rolling(waiting) {
                if waiting {
                    HStack(spacing: Spacing.small) { status }
                } else {
                    Text(model.title).lineLimit(1)
                }
            }
        }
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
    }

    /// A local model loading, with its share when the runtime gives one; else the wait on the provider, counted.
    @ViewBuilder private var status: some View {
        if let load = live?.load {
            Text(ReplyWords.loading(load.stage)).lineLimit(1)
            if let percent = load.percent { ProgressRing(Double(percent) / 100) }
        } else {
            TimelineView(.periodic(from: turn.createdAt, by: Motion.clockTick)) { context in
                Text(ReplyWords.waiting(for: model.provider, since: turn.createdAt, at: context.date)).lineLimit(1)
            }
        }
    }
}

/// Under a reply that stopped at a limit (its tool calls, the model's output): why, and on the last reply a way on.
private struct LimitNote: View {
    let reason: String
    let onContinue: (() -> Void)?

    var body: some View {
        HStack(spacing: Spacing.small) {
            Label(reason, systemImage: "hand.raised")
                .font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
            if let onContinue {
                Button(ReplyWords.continueLabel, action: onContinue).buttonStyle(.chip)
            }
        }
        .padding(.horizontal, Spacing.xSmall)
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
