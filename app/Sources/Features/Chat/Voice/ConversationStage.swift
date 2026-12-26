import Client
import SwiftUI
import UI

/// A voice conversation's full view over its chat: what each said, and the chat's own cards, in the kit's stage.
struct ConversationStage: View {
    let conversation: ConversationViewModel
    let chat: ChatViewModel
    let openSettings: (SettingsPane) -> Void
    /// Lines further up than this are past the view's top.
    private static let shownLines = 6

    var body: some View {
        let lines = SpokenLine.list(conversation, in: chat).suffix(Self.shownLines)
        return stage(Array(lines))
    }

    private func stage(_ lines: [SpokenLine]) -> some View {
        VoiceStage(
            stage: conversation.stage, levels: conversation.levels, label: conversation.label,
            actions: [
                conversation.muteAction,
                VoicePill.Action(systemImage: "text.bubble", role: .secondary, help: VoiceCopy.showChat) {
                    conversation.show(full: false)
                },
                conversation.endAction,
            ], onClose: { conversation.show(full: false) }, lines: lines
        ) {
            ForEach(lines) { line in
                if line.turn.isUser {
                    QuestionView(turn: line.turn, given: line.given, share: Layout.voiceBubbleMaxShare)
                } else {
                    SpokenReplyView(turn: line.turn)
                }
            }
        } asked: {
            if conversation.hasChangedVoice {
                Text(VoiceCopy.voiceChanged).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            ComposerRequest(model: chat, openSettings: openSettings)
        }
    }
}

/// One thing said in a conversation. The user's words and the message they become are one line, so it is never drawn anew.
struct SpokenLine: Identifiable, Equatable {
    let id: String
    let turn: ChatTurn
    /// Still being heard, these words of it on show before; nil once it is said.
    var given: String?

    /// All said so far; a reply nobody has heard yet has no line.
    @MainActor static func list(_ conversation: ConversationViewModel, in chat: ChatViewModel) -> [SpokenLine] {
        guard let id = conversation.id else { return [] }
        return list(chat.turns.filter { $0.voice == id }, hearing: conversation.words)
    }

    static func list(_ turns: [ChatTurn], hearing words: String) -> [SpokenLine] {
        var lines: [SpokenLine] = []
        var questions = 0
        for turn in turns where turn.isUser || turn.isHeard {
            if turn.isUser { questions += 1 }
            lines.append(SpokenLine(id: turn.isUser ? "question-\(questions)" : "reply-\(questions)", turn: turn))
        }
        guard !words.isEmpty else { return lines }
        // Until Roci is heard, the user's question goes on: its line says the longer words.
        let asked = lines.last.flatMap { $0.turn.isUser ? $0.turn.text : nil }
        if asked != nil { lines.removeLast() } else { questions += 1 }
        let heard = ChatTurn(id: "hearing", isUser: true, parts: [.text(words)])
        return lines + [SpokenLine(id: "question-\(questions)", turn: heard, given: asked ?? "")]
    }

    /// Alike when they look alike: the same line, words and failure, both heard or both said.
    static func == (lhs: SpokenLine, rhs: SpokenLine) -> Bool {
        guard lhs.id == rhs.id, (lhs.given == nil) == (rhs.given == nil) else { return false }
        return lhs.turn.parts == rhs.turn.parts && lhs.turn.error == rhs.turn.error
    }
}

extension ChatTurn {
    /// Something of it has been said, or why it couldn't be.
    fileprivate var isHeard: Bool { !text.isEmpty || error != nil }
}

/// Roci's words as they are heard, with nothing round them: the chat shows the model and the reply's actions.
private struct SpokenReplyView: View {
    let turn: ChatTurn

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            if !turn.text.isEmpty { MarkdownView(turn.text) }
            if let error = turn.error { FailureNote(error.text) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

extension ConversationViewModel {
    var label: String { VoiceCopy.label(state, isMuted: isMuted) }

    var stage: HorizonView.Stage {
        switch state {
        case .thinking: .thinking
        case .speaking: .speaking
        case .starting, .listening, .needsApproval, .ended: isMuted ? .muted : .recording
        }
    }

    var muteAction: VoicePill.Action {
        VoicePill.Action(
            systemImage: isMuted ? "mic.slash" : "mic", role: .secondary,
            help: isMuted ? VoiceCopy.unmute : VoiceCopy.mute, run: toggleMuted)
    }

    var endAction: VoicePill.Action {
        VoicePill.Action(systemImage: "xmark", role: .cancel, help: VoiceCopy.end, run: end)
    }

    /// The composer's row while the chat shows.
    var row: VoicePill {
        VoicePill(
            conversation: stage, levels: levels, label: label, end: endAction,
            actions: [
                muteAction,
                VoicePill.Action(
                    systemImage: "arrow.up.left.and.arrow.down.right", role: .secondary, help: VoiceCopy.showStage
                ) { [weak self] in self?.show(full: true) },
            ])
    }

    /// The user's words over the row, and what must be said there.
    var spokenWords: SpokenWords? {
        guard !words.isEmpty || hasChangedVoice else { return nil }
        return SpokenWords(
            committed: words, tentative: "", isOver: false,
            notice: hasChangedVoice ? .liveLost(VoiceCopy.voiceChanged) : nil)
    }
}
