extension Chat {
    /// The list row for this chat.
    public var summary: ChatSummary {
        ChatSummary(id: id, title: title, lastMessageAt: lastMessageAt, messageCount: messages.count)
    }
}
