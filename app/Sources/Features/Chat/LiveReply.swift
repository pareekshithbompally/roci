import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown: what has arrived waits in order, and the display's clock (`advance(to:)`) shows it
/// at a steady reading pace on every provider (`RevealPace`), a whole word at a time, each new word fading in
/// (`ages(of:at:)`). Tool calls and sources show when the text before them has. Only the streaming reply's view reads
/// it, so only that view redraws each frame.
@Observable @MainActor
final class LiveReply {
    /// The reply's parts shown so far.
    private(set) var parts: [ChatPart] = []
    /// Each text part's markdown, by its index in `parts`, parsed as its blocks close.
    private(set) var documents: [Int: MarkdownDocument] = [:]

    /// Arrived and not shown yet, in order.
    @ObservationIgnored private var waiting: [ChatEvent] = []
    @ObservationIgnored private var pace = RevealPace()
    @ObservationIgnored private var lastTick: Date?
    /// Once the reply is done: when what's left must have shown.
    @ObservationIgnored private var deadline: Date?
    @ObservationIgnored private var drained: [CheckedContinuation<Void, Never>] = []
    /// When each text part's characters showed: each step's range of the part, and its time. Only the steps still
    /// fading in are kept.
    @ObservationIgnored private var steps: [Int: [(shown: Range<Int>, at: Date)]] = [:]

    /// Whether anything waits to show or is still fading in: the clock runs only then.
    private(set) var isMoving = false

    func receive(_ event: ChatEvent) {
        waiting.append(event)
        isMoving = true
    }

    /// The reply is done: what's left shows within `Motion.Reveal.finishWithin`, and at the latest just after it, even
    /// if the clock stopped (the reply went off screen).
    func finish() {
        deadline = (lastTick ?? Date()).addingTimeInterval(Motion.Reveal.finishWithin)
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(Motion.Reveal.finishWithin + Motion.Reveal.longestFrame))
            self?.showAll()
        }
    }

    /// Shows everything at once, without fading (a stop or a failure).
    func showAll() {
        steps = [:]
        reveal(budget: .infinity, finishing: true, at: nil)
        settle(at: nil)
    }

    /// Waits until everything has shown and faded in, while the clock runs; at once when it doesn't (the reply isn't on
    /// screen).
    func waitUntilShown() async {
        guard isMoving, let lastTick, Date().timeIntervalSince(lastTick) < Motion.Reveal.longestFrame else { return }
        await withCheckedContinuation { drained.append($0) }
    }

    /// One frame of the display's clock.
    func advance(to now: Date) {
        let elapsed = min(
            lastTick.map { now.timeIntervalSince($0) } ?? Motion.Reveal.firstFrame, Motion.Reveal.longestFrame)
        lastTick = now
        let budget = pace.budget(
            backlog: Double(backlog), elapsed: elapsed, remaining: deadline.map { max($0.timeIntervalSince(now), 0) })
        pace.spend(reveal(budget: budget, finishing: deadline != nil, at: now))
        settle(at: now)
    }

    /// The newest characters' ages in text part `part` at `now`, newest first: those still fading in.
    func ages(of part: Int, at now: Date) -> [Double] {
        var ages: [Double] = []
        for step in (steps[part] ?? []).reversed() {
            let age = now.timeIntervalSince(step.at)
            guard age < Motion.Reveal.fadeDuration else { break }
            ages += Array(repeating: age, count: step.shown.count)
        }
        return ages
    }

    // MARK: Revealing

    /// Characters of text and thinking waiting.
    private var backlog: Int {
        waiting.reduce(0) { count, event in
            switch event {
            case .textDelta(let text), .reasoningDelta(let text): count + text.count
            default: count
            }
        }
    }

    /// Shows whole words, and the events between them, up to `budget` characters; returns the characters shown. A word
    /// still arriving (no space after it yet) waits for its end unless the reply is finishing.
    @discardableResult
    private func reveal(budget: Double, finishing: Bool, at now: Date?) -> Double {
        var shown = 0
        events: while let event = waiting.first {
            switch event {
            case .textDelta(let text), .reasoningDelta(let text):
                let isReasoning = if case .reasoningDelta = event { true } else { false }
                let more = waiting.count > 1 || finishing
                let take = Self.wholeWords(of: text, within: budget - Double(shown), complete: more)
                guard take > 0 || text.isEmpty else { break events }
                append(String(text.prefix(take)), reasoning: isReasoning, at: now)
                shown += take
                let rest = String(text.dropFirst(take))
                if rest.isEmpty {
                    waiting.removeFirst()
                } else {
                    waiting[0] = isReasoning ? .reasoningDelta(rest) : .textDelta(rest)
                }
                continue
            case .toolCall(let call):
                update(call)
            case .sourcesFound(let sources):
                parts += sources.map(ChatPart.source)
            case .finished, .stopped, .failed:
                break
            }
            waiting.removeFirst()
        }
        return Double(shown)
    }

    /// Once nothing waits and the last words have faded in, the clock may stop and a finished reply may settle.
    private func settle(at now: Date?) {
        var fading = false
        if let now, let newest = steps.values.compactMap({ $0.last?.at }).max() {
            fading = now.timeIntervalSince(newest) < Motion.Reveal.fadeDuration
        }
        guard waiting.isEmpty, !fading else { return }
        isMoving = false
        for continuation in drained { continuation.resume() }
        drained = []
    }

    /// How many characters of `text` to show within `budget`: up to the end of its last whole word, or all of it when
    /// it is `complete` and fits. None when not even one word fits yet.
    static func wholeWords(of text: String, within budget: Double, complete: Bool) -> Int {
        guard budget >= 1 else { return 0 }
        if complete, Double(text.count) <= budget { return text.count }
        let window = text.prefix(Int(min(budget, Double(text.count))))
        guard let lastSpace = window.lastIndex(where: \.isWhitespace) else { return 0 }
        return window.distance(from: window.startIndex, to: lastSpace) + 1
    }

    private func append(_ text: String, reasoning: Bool, at now: Date?) {
        guard !text.isEmpty else { return }
        switch (parts.last, reasoning) {
        case (.text(let current)?, false): parts[parts.count - 1] = .text(current + text)
        case (.reasoning(let current)?, true): parts[parts.count - 1] = .reasoning(current + text)
        default: parts.append(reasoning ? .reasoning(text) : .text(text))
        }
        guard !reasoning, case .text(let shown)? = parts.last else { return }
        let index = parts.count - 1
        documents[index, default: MarkdownDocument()].update(Self.holdingOpenMarks(shown))
        guard let now else { return }
        var log = steps[index, default: []].filter { now.timeIntervalSince($0.at) < Motion.Reveal.fadeDuration }
        log.append((shown: (shown.count - text.count)..<shown.count, at: now))
        steps[index] = log
    }

    private func update(_ call: ToolCall) {
        if let index = parts.firstIndex(where: { if case .tool(let old) = $0 { old.id == call.id } else { false } }) {
            parts[index] = .tool(call)
        } else {
            parts.append(.tool(call))
        }
    }

    /// The text without a bold or code mark still waiting for its pair on the last line, so `**` never shows as stars
    /// before its closing pair arrives and turns the words bold.
    static func holdingOpenMarks(_ text: String) -> String {
        // Inside a code block every mark is the code's own.
        let fences = text.split(separator: "\n").count { $0.trimmingCharacters(in: .whitespaces).hasPrefix("```") }
        guard fences.isMultiple(of: 2) else { return text }
        let lineStart = text.lastIndex(of: "\n").map { text.index(after: $0) } ?? text.startIndex
        var line = String(text[lineStart...])
        guard !line.trimmingCharacters(in: .whitespaces).hasPrefix("```") else { return text }
        for mark in ["**", "`"] where line.components(separatedBy: mark).count.isMultiple(of: 2) {
            if let open = line.range(of: mark, options: .backwards) { line.removeSubrange(open) }
        }
        return String(text[..<lineStart]) + line
    }
}

/// The pace text shows at: a steady reading pace (`Motion.Reveal.rate`) whatever the model's speed, easing toward a
/// short lag behind what has arrived, never slower than the least speed while text waits; a little faster only past a
/// long backlog; once the model is done, what's left catches up by the deadline. The speed eases toward its target, so
/// it never jumps.
struct RevealPace {
    /// Characters a second.
    private(set) var rate: Double = 0
    /// Characters earned and not shown yet (a word waits until it fits).
    private var carry: Double = 0

    /// Characters that may show this frame. `remaining`: seconds until the deadline, once the reply is done.
    mutating func budget(backlog: Double, elapsed: Double, remaining: Double?) -> Double {
        guard backlog > 0 else {
            rate = 0
            carry = 0
            return 0
        }
        let ceiling =
            backlog / Motion.Reveal.rate > Motion.Reveal.catchUpAfter
            ? Motion.Reveal.catchUpRate : Motion.Reveal.rate
        let target = min(max(backlog / Motion.Reveal.targetLag, Motion.Reveal.minRate), ceiling)
        rate += (target - rate) * min(1, elapsed * Motion.Reveal.response)
        rate = max(rate, Motion.Reveal.minRate)
        if let remaining { rate = max(rate, backlog / max(remaining, elapsed)) }
        carry += rate * elapsed
        return carry
    }

    mutating func spend(_ characters: Double) {
        carry = max(carry - characters, 0)
    }
}
