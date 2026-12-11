extension Chat {
    /// The list row for this chat, which holds `messageCount` messages.
    public func summary(messageCount: Int) -> ChatSummary {
        ChatSummary(id: id, title: title, lastMessageAt: lastMessageAt, messageCount: messageCount)
    }
}
