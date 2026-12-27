/// What the composer's round button does.
enum ComposerAction: Equatable {
    case stop, talk, send

    /// `canTalk`: this button also starts a voice conversation, as an iPhone's does while its box is empty.
    init(isStreaming: Bool, isEmpty: Bool, canTalk: Bool) {
        self = isStreaming ? .stop : isEmpty && canTalk ? .talk : .send
    }
}
