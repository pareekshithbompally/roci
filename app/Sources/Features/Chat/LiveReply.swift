import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown, the way Claude's desktop app shows it (measured from a screen recording): what has
/// arrived is released on an even beat (`Motion.Reveal.chunkInterval`), up to its last whole word, and each chunk
/// brightens evenly from faint to full (`ages(of:at:)`, `RevealFade`) while what is on screen holds still. Tool calls
/// and sources show when the text before them has. Only the streaming reply's view reads it, so only that view redraws.
@Observable @MainActor
final class LiveReply {
    /// The reply's parts shown so far.
    private(set) var parts: [ChatPart] = []
    /// Each run of text's markdown (text parts with only sources between them, one segment on screen), by the index of
    /// its first part, parsed as its blocks close.
    private(set) var documents: [Int: MarkdownDocument] = [:]
    /// Whether anything waits to show or is still fading in: the display's clock runs only then.
    private(set) var isMoving = false

    /// Arrived and not shown yet, in order.
    @ObservationIgnored private var waiting: [ChatEvent] = []
    @ObservationIgnored private var lastTick: Date?
    /// When the last chunk was released.
    @ObservationIgnored private var lastRelease: Date?
    /// The model is done: a word still arriving may show whole.
    @ObservationIgnored private var finished = false
    @ObservationIgnored private var drained: [CheckedContinuation<Void, Never>] = []
    /// When each run of text's words showed: each step's range of the run, and when it showed. Only the steps still
    /// fading in are kept.
    @ObservationIgnored private var steps: [Int: [(shown: Range<Int>, at: Date)]] = [:]

    func receive(_ event: ChatEvent) {
        waiting.append(event)
        isMoving = true
    }

    /// The model is done: what's left shows on the next beat, a word still arriving included. When the clock has stopped
    /// (the reply went off screen) it all shows at once.
    func finish() {
        finished = true
        Task { [weak self] in
            while let self, self.isMoving {
                try? await Task.sleep(for: .seconds(Motion.Reveal.longestFrame))
                let stopped = self.lastTick.map { Date().timeIntervalSince($0) > Motion.Reveal.longestFrame } ?? true
                if stopped { self.showAll() }
            }
        }
    }

    /// Shows everything at once, without fading (a stop, a failure, a reply off screen).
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

    /// One frame of the display's clock: on each beat, what has arrived is released, up to a chunk's worth, to its last
    /// whole word; a burst waits for the next beats.
    func advance(to now: Date) {
        lastTick = now
        let onBeat = lastRelease.map { now.timeIntervalSince($0) >= Motion.Reveal.chunkInterval } ?? true
        if onBeat, !waiting.isEmpty {
            reveal(budget: Motion.Reveal.chunkMax, finishing: finished, at: now)
            lastRelease = now
        }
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
            case .toolCall, .sourcesFound:
                parts.apply(event)
            case .finished, .suggestions, .stopped, .failed:
                break
            }
            waiting.removeFirst()
        }
        return Double(shown)
    }

    /// Once nothing waits and the last word has faded in, the clock may stop and a finished reply may settle.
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
    /// it is `complete` and fits. A first word longer than the budget (a long link) shows whole once it has ended. None
    /// while the first word is still arriving.
    static func wholeWords(of text: String, within budget: Double, complete: Bool) -> Int {
        guard budget >= 1 else { return 0 }
        if complete, Double(text.count) <= budget { return text.count }
        let window = text.prefix(Int(min(budget, Double(text.count))))
        if let lastSpace = window.lastIndex(where: \.isWhitespace) {
            return window.distance(from: window.startIndex, to: lastSpace) + 1
        }
        if let end = text.firstIndex(where: \.isWhitespace) { return text.distance(from: text.startIndex, to: end) + 1 }
        return complete ? text.count : 0
    }

    private func append(_ text: String, reasoning: Bool, at now: Date?) {
        guard !text.isEmpty else { return }
        parts.apply(reasoning ? .reasoningDelta(text) : .textDelta(text))
        guard !reasoning else { return }
        let run = runStart(of: parts.count - 1)
        let shown = runText(from: run)
        documents[run, default: MarkdownDocument()].update(Self.healingOpenMarks(shown))
        guard let now else { return }
        var log = steps[run, default: []].filter { now.timeIntervalSince($0.at) < Motion.Reveal.fadeDuration }
        log.append((shown: (shown.count - text.count)..<shown.count, at: now))
        steps[run] = log
    }

    /// The first part of the run of text ending at `index`: text parts with only sources between them.
    private func runStart(of index: Int) -> Int {
        var before = index - 1
        while before >= 0, case .source = parts[before] { before -= 1 }
        if before >= 0, case .text = parts[before] { return runStart(of: before) }
        return index
    }

    /// The run's words, from its first part to the end.
    private func runText(from start: Int) -> String {
        parts[start...].compactMap { if case .text(let text) = $0 { text } else { nil } }.joined()
    }

    /// The text with a bold or code mark still waiting for its pair on the last line closed for now (OpenCode's
    /// healing), so bold words show bold as they're written, never as stars. A mark with nothing after it yet waits.
    static func healingOpenMarks(_ text: String) -> String {
        // Inside a code block every mark is the code's own.
        let fences = text.split(separator: "\n").count { $0.trimmingCharacters(in: .whitespaces).hasPrefix("```") }
        guard fences.isMultiple(of: 2) else { return text }
        let lineStart = text.lastIndex(of: "\n").map { text.index(after: $0) } ?? text.startIndex
        var line = String(text[lineStart...])
        guard !line.trimmingCharacters(in: .whitespaces).hasPrefix("```") else { return text }
        for mark in ["**", "`"] where line.components(separatedBy: mark).count.isMultiple(of: 2) {
            guard let open = line.range(of: mark, options: .backwards) else { continue }
            if line[open.upperBound...].trimmingCharacters(in: .whitespaces).isEmpty {
                line.removeSubrange(open)
            } else {
                // A closing mark may not follow a space, so it goes right after the last letter.
                while line.last?.isWhitespace == true { line.removeLast() }
                line += mark
            }
        }
        return String(text[..<lineStart]) + line
    }
}
