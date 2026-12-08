extension Array where Element == ChatPart {
    /// A reply's parts with one more of its streamed events: text and thinking join the part of their kind they follow,
    /// a tool call takes its place again as it changes, sources follow. The one way a reply's events become its parts.
    public mutating func apply(_ event: ChatEvent) {
        switch event {
        case .textDelta(let text): add(text, as: ChatPart.text)
        case .reasoningDelta(let text): add(text, as: ChatPart.reasoning)
        case .toolCall(let call):
            if let index = firstIndex(where: { if case .tool(let old) = $0 { old.id == call.id } else { false } }) {
                self[index] = .tool(call)
            } else {
                append(.tool(call))
            }
        case .sourcesFound(let sources): append(contentsOf: sources.map(ChatPart.source))
        // Live only: what the reply waits on is never one of its parts.
        case .modelLoad, .toolCallPreparing, .toolCallPrepared, .proposed, .approvalNeeded, .approvalWithdrawn,
            .finished, .suggestions, .stopped, .failed:
            break
        }
    }

    private mutating func add(_ text: String, as kind: (String) -> ChatPart) {
        guard !text.isEmpty else { return }
        switch (last, kind("")) {
        case (.text(let current)?, .text): self[count - 1] = .text(current + text)
        case (.reasoning(let current)?, .reasoning): self[count - 1] = .reasoning(current + text)
        default: append(kind(text))
        }
    }
}
