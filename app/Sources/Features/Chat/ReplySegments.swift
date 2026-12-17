import Client
import Foundation

/// A step of the model's work before or between its words.
enum ActivityStep: Hashable {
    /// Nothing has come yet: what the reply waits on (live only).
    case waiting(ReplyWait)
    case thinking(String)
    case tool(ToolCall)
    /// A tool call the model is still writing (live only).
    case preparing(PreparingCall)

    /// A tool's step, called or being written: tool activity, which the reply can leave out.
    var isTool: Bool {
        switch self {
        case .waiting, .thinking: false
        case .tool, .preparing: true
        }
    }
}

/// What a reply waits on before its first part: the words, since when (counted beside them), or a load's share.
struct ReplyWait: Hashable {
    let title: String
    let since: Date?
    let percent: Int?
}

/// A step as shown: what it is, the newest part it covers (`index`: the live step while the reply streams), and its
/// key (a tool call's id; thinking's first part), the same live and saved, so its open state holds.
struct IndexedStep: Hashable {
    var step: ActivityStep
    var index: Int
    let key: String
}

/// A reply's parts as the chat lays them out, in order: work done back to back is one run; text blocks back to back are
/// one answer; what a tool showed (a chart, a table, an image) stands after its step.
enum ReplySegment: Hashable, Identifiable {
    case activity([IndexedStep])
    case text(String, key: Int)
    case view(ToolCall, key: Int)
    /// What a tool did in an Apple app.
    case apple(AppleResult, key: Int)
    /// A change a tool proposed, by its call.
    case proposal(Proposal, callId: String, key: Int)
    /// The files a tool made (an image, audio).
    case media([ToolResultMeta.Media], key: Int)

    var id: String {
        switch self {
        case .activity(let steps): "run-\(steps.first?.key ?? "")"
        case .text(_, let key): "text-\(key)"
        case .view(_, let key): "view-\(key)"
        case .apple(_, let key): "apple-\(key)"
        case .proposal(_, _, let key): "proposal-\(key)"
        case .media(_, let key): "media-\(key)"
        }
    }
}

extension ChatTurn {
    /// The reply's segments, then the tool calls still being written (`preparing`, live) as its newest steps; without
    /// tool activity, its tool steps are left out (what they showed stays).
    func segments(showingTools: Bool, preparing: [PreparingCall] = []) -> [ReplySegment] {
        var segments: [ReplySegment] = []
        for (index, part) in parts.enumerated() {
            switch part {
            case .reasoning(let text): Self.addThinking(text, at: index, to: &segments)
            case .text(let text): Self.addText(text, at: index, to: &segments)
            case .tool(let call):
                Self.addStep(IndexedStep(step: .tool(call), index: index, key: call.id), to: &segments)
                if call.output?.meta?.view != nil { segments.append(.view(call, key: index)) }
                if let apple = call.output?.meta?.apple { segments.append(.apple(apple, key: index)) }
                if let proposal = call.output?.meta?.proposal {
                    segments.append(.proposal(proposal, callId: call.id, key: index))
                }
                if let media = call.output?.meta?.media, !media.isEmpty { segments.append(.media(media, key: index)) }
            case .source, .mentions, .file: break
            }
        }
        for (offset, call) in preparing.enumerated() {
            Self.addStep(
                IndexedStep(step: .preparing(call), index: parts.count + offset, key: "preparing-\(call.key)"),
                to: &segments)
        }
        guard !showingTools else { return segments }
        return segments.compactMap { segment in
            guard case .activity(let steps) = segment else { return segment }
            let kept = steps.filter { !$0.step.isTool }
            return kept.isEmpty ? nil : .activity(kept)
        }
    }

    /// The step under way while the reply streams: its newest part, unless what a tool showed closed the step.
    func liveIndex(in segments: [ReplySegment]) -> Int? {
        guard isStreaming, let last = segments.last else { return nil }
        switch last {
        case .activity(let steps): return steps.last?.index
        case .text(_, let key): return key
        case .view, .apple, .proposal, .media: return nil
        }
    }

    private static func addStep(_ step: IndexedStep, to segments: inout [ReplySegment]) {
        if case .activity(var steps) = segments.last {
            steps.append(step)
            segments[segments.count - 1] = .activity(steps)
        } else {
            segments.append(.activity([step]))
        }
    }

    /// Thinking right after thinking is one step, as the model thought it (some providers send a block per summary).
    private static func addThinking(_ text: String, at index: Int, to segments: inout [ReplySegment]) {
        if case .activity(var steps) = segments.last, let previous = steps.last,
            case .thinking(let earlier) = previous.step
        {
            steps[steps.count - 1] = IndexedStep(
                step: .thinking(earlier + "\n\n" + text), index: index, key: previous.key)
            segments[segments.count - 1] = .activity(steps)
        } else {
            addStep(IndexedStep(step: .thinking(text), index: index, key: "thinking-\(index)"), to: &segments)
        }
    }

    /// Text right after text is one answer (a provider may open a block per cited claim).
    private static func addText(_ text: String, at index: Int, to segments: inout [ReplySegment]) {
        if case .text(let earlier, let key) = segments.last {
            segments[segments.count - 1] = .text(earlier + text, key: key)
        } else {
            segments.append(.text(text, key: index))
        }
    }
}
