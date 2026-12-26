import Client
import SwiftUI
import UI

/// A reply: its model's line, its parts in order, then its action bar.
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
    /// The artifact at an app path, once read.
    let artifact: (String) -> Artifact?
    /// Reads the artifact at an app path.
    let loadArtifact: (String) async -> Void
    /// Makes the artifact at an app path the one its pane shows.
    let selectArtifact: (String) async -> Void
    /// A work section's open state, by its key in the reply.
    let isOpen: (String) -> Binding<Bool>
    /// What became of a proposal answered here, by its call's id.
    let proposalAnswer: (String) -> ProposalAnswer?
    /// A proposal the composer is asking about: it shows here once answered.
    let isAskedAtComposer: (_ proposal: Proposal, _ callId: String) -> Bool
    let onAnswer: (_ callId: String, _ approved: Bool, _ edits: ProposalEdits) -> Void
    let onUndo: (_ callId: String) -> Void
    let openSettings: (SettingsPane) -> Void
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
            header
            ForEach(rows(of: segments)) { row in
                switch row.segment {
                case .activity(let steps):
                    ActivityRun(steps: steps, liveIndex: liveIndex, isOpen: isOpen)
                case .text(let text, let run):
                    if let live {
                        LiveText(live: live, run: run)
                    } else {
                        MarkdownView(text, highlight: spoken)
                    }
                case .view(let call, _):
                    if let view = call.output?.meta?.view { ResultViewCard(view: view) }
                case .apple(let result, _):
                    AppleResultCard(result: result, onAsk: onSuggestion)
                case .proposal(let proposal, let callId, _):
                    if !isAskedAtComposer(proposal, callId) {
                        ProposalCard(
                            proposal: proposal, answer: proposalAnswer(callId), openSettings: openSettings,
                            onAnswer: { onAnswer(callId, $0, $1) }, onUndo: { onUndo(callId) })
                    }
                case .media(let files, _):
                    ForEach(files, id: \.path) { file in
                        ReplyMedia(
                            media: file, url: fileURL(file.path), artifact: artifact(file.path),
                            loadArtifact: { await loadArtifact(file.path) },
                            selectArtifact: { await selectArtifact(file.path) })
                    }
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
        .motion(Motion.standard, value: rows(of: segments).map(\.id))
    }

    /// Why the reply stopped short, when it hit a limit.
    private var limitReached: String? {
        if turn.callLimitReached { return ReplyWords.callLimitReached }
        if turn.lengthLimitReached { return ReplyWords.lengthLimitReached }
        return nil
    }

    /// A segment in its place: a run of work is known by its order, so it stays one line as its first step changes.
    private struct PlacedSegment: Identifiable {
        let id: String
        let segment: ReplySegment
    }

    /// What shows under the header: the reply's segments; before any, what it waits on as the first line of its work.
    private func rows(of segments: [ReplySegment]) -> [PlacedSegment] {
        let shown = segments.isEmpty && turn.isStreaming ? [waiting] : segments
        var runs = 0
        return shown.map { segment in
            guard case .activity = segment else { return PlacedSegment(id: segment.id, segment: segment) }
            defer { runs += 1 }
            return PlacedSegment(id: "run-\(runs)", segment: segment)
        }
    }

    /// A local model loading, with its share when the runtime gives one; else the wait on the provider or the voice, counted.
    private var waiting: ReplySegment {
        let wait =
            live?.load.map { ReplyWait(title: ReplyWords.loading($0.stage), since: nil, percent: $0.percent) }
            ?? ReplyWait(spoken: turn)
            ?? ReplyWait(title: ReplyWords.waiting(for: model.provider), since: turn.createdAt, percent: nil)
        return .activity([IndexedStep(step: .waiting(wait), index: 0, key: "waiting")])
    }

    /// The model's logo (a light running round it while it works) and its name, still from the first moment.
    private var header: some View {
        HStack(spacing: Spacing.small) {
            LogoTile(model.logo, size: IconSize.small, working: turn.isStreaming)
                .frame(width: IconSize.rowGlyph)
            Text(model.title).lineLimit(1)
        }
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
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

/// The paragraph being written: its blocks as they close, its newest words fading in.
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
