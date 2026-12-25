import Client
import SwiftUI
import UI

/// A voice conversation's full view over its chat: the chat's own turns and its own cards, in the kit's stage.
struct ConversationStage: View {
    let conversation: ConversationViewModel
    let chat: ChatViewModel
    let showToolActivity: Bool
    let openSettings: (SettingsPane) -> Void
    /// Turns further up than this are past the view's top.
    private static let shownTurns = 6

    var body: some View {
        VoiceStage(
            stage: conversation.stage, levels: conversation.levels, label: conversation.label,
            actions: [
                conversation.muteAction,
                VoicePill.Action(systemImage: "text.bubble", role: .secondary, help: VoiceCopy.showChat) {
                    conversation.show(full: false)
                },
                conversation.endAction,
            ], onClose: { conversation.show(full: false) }
        ) {
            ForEach(turns) { turn in
                TurnRow(
                    turn: turn, isLast: false, showToolActivity: showToolActivity, model: chat,
                    openSettings: openSettings
                )
                .equatable()
            }
            // The user's words, where their message will stand.
            if !conversation.words.isEmpty {
                QuestionView(turn: ChatTurn(id: "hearing", isUser: true, parts: [.text(conversation.words)]))
            }
        } asked: {
            if conversation.hasChangedVoice {
                Text(VoiceCopy.voiceChanged).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            ComposerRequest(model: chat, openSettings: openSettings)
        }
    }

    private var turns: ArraySlice<ChatTurn> {
        guard let id = conversation.id else { return [] }
        return chat.turns.filter { $0.voice == id }.suffix(Self.shownTurns)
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
