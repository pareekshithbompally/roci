import Client
import SwiftUI
import UI

/// One turn of the conversation; equal turns aren't drawn again, so a send redraws its own turns, not the whole chat.
struct TurnRow: View, Equatable {
    let turn: ChatTurn
    /// The conversation's last turn: its reply offers follow-ups and Continue.
    let isLast: Bool
    let showToolActivity: Bool
    /// The chat: each row reads only what it shows of it, so a change there redraws only the rows that show it.
    let model: ChatViewModel
    /// Left out of `==`: the chat's one way to Settings, the same for every row.
    let openSettings: (SettingsPane) -> Void

    nonisolated static func == (lhs: TurnRow, rhs: TurnRow) -> Bool {
        lhs.turn == rhs.turn && lhs.isLast == rhs.isLast && lhs.showToolActivity == rhs.showToolActivity
            && lhs.model === rhs.model
    }

    var body: some View {
        if turn.isRunTask {
            // Part of the work, shown with it.
            if showToolActivity { runTask }
        } else if turn.isUser {
            question
        } else {
            reply
        }
    }

    private var runTask: some View {
        #if os(iOS)
            ActivitySheetLine(title: RoutinesCopy.instructionsGiven, isOpen: openBinding(step: "task")) {
                runTaskLabel
            } content: {
                ScrollView { runTaskText.padding(Spacing.large) }
            }
        #else
            DisclosureGroup(isExpanded: openBinding(step: "task")) {
                runTaskText
            } label: {
                runTaskLabel
            }
            .disclosureGroupStyle(ActivityDisclosureStyle(.inline))
        #endif
    }

    private var runTaskText: some View {
        Text(turn.text)
            .font(Typography.callout)
            .foregroundStyle(Palette.secondaryText)
            .textSelection(.enabled)
    }

    private var runTaskLabel: some View {
        ActivityLabel(RoutinesCopy.instructionsGiven, glyph: .symbol(SessionSymbol.document))
    }

    /// The reply; a failed run's reason is in the notice over the composer, not here too.
    private var shown: ChatTurn {
        guard isLast, model.run?.status == .failed else { return turn }
        var shown = turn
        shown.error = nil
        return shown
    }

    /// A question reads its documents' index states only when it sent some.
    private var question: some View {
        let sentFiles = !turn.files.isEmpty
        return QuestionView(
            turn: turn, fileStates: sentFiles ? model.fileStates : [:],
            fileProgress: sentFiles ? model.fileProgress : IndexProgress())
    }

    private var reply: some View {
        ReplyView(
            turn: shown, live: turn.isStreaming ? model.live : nil,
            spoken: model.readingAloud == turn.id ? model.spoken : nil, model: model.replyModel(of: turn),
            suggestions: isLast ? model.suggestions : [], readAloud: readAloud, showToolActivity: showToolActivity,
            fileURL: model.fileURL(path:), readRecording: model.readRecording(path:),
            artifact: model.artifacts.artifact(path:),
            loadArtifact: model.loadArtifact(path:), selectArtifact: model.artifacts.select(path:),
            isOpen: openBinding(step:),
            proposalAnswer: { model.proposalAnswers[ChatViewModel.stepKey(turn: turn.id, step: $0)] },
            isAskedAtComposer: { model.isAskedAtComposer($0, callId: $1, of: turn) },
            onAnswer: { callId, approved, edits in
                Task { await model.answer(callId, of: turn, approved: approved, edits: edits) }
            },
            onUndo: { callId in Task { await model.undo(callId, of: turn) } }, openSettings: openSettings,
            onReadAloud: { model.toggleReadAloud(turn) }, onSuggestion: model.send(suggestion:),
            onContinue: isLast && model.canAskNow ? { model.send(suggestion: ReplyWords.continueRequest) } : nil,
            recoveryAction: { model.recoveryAction($0, retrying: turn, openSettings: openSettings) }
        )
        .environment(\.toolsAwaitingApproval, turn.isStreaming ? model.toolsAwaitingApproval : [])
    }

    private var readAloud: ReplyActionBar.ReadAloudState {
        guard model.readingAloud == turn.id else { return .idle }
        if model.hasChangedVoice { return .speakingInBackup }
        return model.preparingSpeech ? .preparing : .speaking
    }

    /// A work section's open state, kept by the chat so it outlives the reply's view.
    private func openBinding(step: String) -> Binding<Bool> {
        let key = ChatViewModel.stepKey(turn: turn.id, step: step)
        return Binding(
            get: { model.openThoughts.contains(key) },
            set: { open in
                if open { model.openThoughts.insert(key) } else { model.openThoughts.remove(key) }
            })
    }
}
