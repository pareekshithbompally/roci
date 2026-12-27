import Client
import Foundation
import Observation
import UI

/// The open voice conversation: the chat it is in, what is heard of it, and its full view. Rust owns the talking.
@Observable @MainActor
public final class ConversationViewModel {
    public private(set) var state: ConversationState = .ended
    /// The user's words not answered yet, as they are heard.
    private(set) var words = ""
    private(set) var isMuted = false
    /// The chosen voice failed and a Mac voice speaks.
    private(set) var hasChangedVoice = false
    /// The full view is up; else the conversation goes on in the chat, its row in the composer.
    private(set) var isFull = false
    /// What marks its messages (`ChatTurn.voice`).
    private(set) var id: String?
    /// How loud whoever speaks is, for the form to read as it draws: never observed.
    @ObservationIgnored let levels = HorizonLevels()
    private var chat: ChatViewModel?
    private var conversation: VoiceConversation?
    private var reading: Task<Void, Never>?

    /// One is on, whichever chat it is in.
    var isOn: Bool { chat != nil }

    /// It is `chat`'s, from the press of its button until it is over and saved.
    func isOn(in chat: ChatViewModel) -> Bool { self.chat === chat }

    /// Claims the conversation for `chat` and shows the full view; false while another is still ending.
    func begin(in chat: ChatViewModel) -> Bool {
        guard self.chat == nil else { return false }
        self.chat = chat
        (state, words, isMuted, hasChangedVoice, isFull, id) = (.starting, "", false, false, true, nil)
        levels.bands = []
        return true
    }

    /// It didn't start: the chat is as it was.
    func withdraw() {
        (chat, conversation, state, isFull) = (nil, nil, .ended, false)
    }

    /// Follows the conversation that started, to its end.
    func follow(_ conversation: VoiceConversation) {
        self.conversation = conversation
        id = conversation.id
        // Muted before it had started.
        if isMuted { conversation.setMuted(true) }
        // Ended before it had started.
        if state == .ended { conversation.end() }
        let hearing = Task { [weak self] in
            for await frame in conversation.levels { self?.levels.bands = [frame.low, frame.middle, frame.high] }
        }
        reading = Task { [weak self] in
            for await event in conversation.events { await self?.take(event) }
            hearing.cancel()
            self?.withdraw()
        }
    }

    // MARK: Commands

    func toggleMuted() {
        isMuted.toggle()
        conversation?.setMuted(isMuted)
    }

    func show(full: Bool) { isFull = full }

    /// Ends it, if one is on; what was heard is saved.
    public func end() {
        guard chat != nil else { return }
        state = .ended
        conversation?.end()
    }

    /// Ends it, and waits until it is saved and the microphone is free.
    func close() async {
        end()
        await reading?.value
    }

    /// `chat`'s page has gone.
    func leave(_ chat: ChatViewModel) {
        if isOn(in: chat) { end() }
    }

    // MARK: Events

    private func take(_ event: ConversationEvent) async {
        switch event {
        case .stateChanged(let state):
            guard self.state != .ended else { return }
            self.state = state
        case .wordsHeard(let text): words = text
        case .asked(let sessionId, let question, let reply, let text):
            // In one update with their message, which takes their place.
            words = ""
            await chat?.takeSpoken(text, question: question, reply: reply, in: sessionId, voice: id ?? "")
        case .voiceAwaited(let reply): chat?.awaitVoice(of: reply)
        case .replyHeard(let reply, let text): chat?.showHeard(text, of: reply)
        case .approvalNeeded(let request): chat?.askApproval(request)
        case .approvalWithdrawn(let callId): chat?.withdrawApproval(callId)
        case .replyEnded(let reply): await chat?.restSpokenReply(reply)
        case .voiceChanged: hasChangedVoice = true
        case .ended(let error): await chat?.endSpoken(error)
        }
    }
}
