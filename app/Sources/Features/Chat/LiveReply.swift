import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown, the way Claude's desktop app shows it (measured from a screen recording): what has
/// arrived is released on an even beat (`Motion.Reveal.chunkInterval`) of its own, up to its last whole word, and each
/// chunk brightens evenly from faint to full (`ages(of:at:)`, `RevealFade`) while what is on screen holds still. Tool
/// calls and sources show when the text before them has. Only the streaming reply's view reads it.
@Observable @MainActor
final class LiveReply {
    /// The reply's parts shown so far.
    private(set) var parts: [ChatPart] = []
    /// Each run of text's markdown (text parts with only sources between them, one segment on screen), by the index of
    /// its first part, parsed as its blocks close.
    private(set) var documents: [Int: MarkdownDocument] = [:]
    /// Whether anything waits to show or is still fading in: the fade's drawing clock runs only then.
    private(set) var isMoving = false
    /// The local model's load, until the reply's first part shows.
    private(set) var load: ModelLoad?
    /// The tool calls the model is writing, in order, each until it is fully written.
    private(set) var preparing: [PreparingCall] = []

    /// Arrived and not shown yet, in order.
    @ObservationIgnored private var waiting: [ChatEvent] = []
    /// When the last chunk was released.
    @ObservationIgnored private var lastRelease: Date?
    /// The model is done: a word still arriving may show whole.
    @ObservationIgnored private var finished = false
    /// When each run of text's words showed: each step's range of the run, and when it showed. Only the steps still
    /// fading in are kept.
    @ObservationIgnored private var steps: [Int: [(shown: Range<Int>, at: Date)]] = [:]
    /// The beat, while anything moves; none when the caller advances it (tests).
    @ObservationIgnored private var beat: Task<Void, Never>?
    @ObservationIgnored private let keepsTime: Bool

    /// `keepsTime`: the reply keeps its own beat. Off, the caller advances it (`advance(to:)`).
    init(keepsTime: Bool = true) {
        self.keepsTime = keepsTime
    }

    func receive(_ event: ChatEvent) {
        // What the reply waits on shows at once: it is status, not words to pace. A call stops preparing in order with
        // what was written before it.
        switch event {
        case .modelLoad(let load):
            self.load = load
            return
        case .toolCallPreparing(let key, let name, let activity):
            preparing.append(PreparingCall(key: key, name: name, activity: activity))
            return
        default:
            break
        }
        waiting.append(event)
        isMoving = true
        keepTime()
    }

    /// The model is done: what's left shows on the next beats, a word still arriving included.
    func finish() {
        finished = true
        keepTime()
    }

    /// Shows everything at once, without fading (a stop or a failure).
    func showAll() {
        beat?.cancel()
        beat = nil
        steps = [:]
        reveal(budget: .infinity, finishing: true, at: nil)
        load = nil
        preparing = []
        isMoving = false
    }

    /// Waits until everything has shown and faded in.
    func waitUntilShown() async {
        await beat?.value
    }

    /// One beat: what has arrived is released, up to a chunk's worth, to its last whole word (a burst waits for the next
    /// beats); the reply stops moving once nothing waits and the last chunk has faded in.
    func advance(to now: Date) {
        let onBeat = lastRelease.map { now.timeIntervalSince($0) >= Motion.Reveal.chunkInterval } ?? true
        if onBeat, !waiting.isEmpty {
            reveal(budget: Motion.Reveal.chunkMax, finishing: finished, at: now)
            lastRelease = now
        }
        let fading = lastRelease.map { now.timeIntervalSince($0) < Motion.Reveal.fadeDuration } ?? false
        isMoving = !waiting.isEmpty || fading
    }

    /// The newest characters' ages in text run `run` at `now`, newest first: those still fading in.
    func ages(of run: Int, at now: Date) -> [Double] {
        var ages: [Double] = []
        for step in (steps[run] ?? []).reversed() {
            let age = now.timeIntervalSince(step.at)
            guard age < Motion.Reveal.fadeDuration else { break }
            ages += Array(repeating: age, count: step.shown.count)
        }
        return ages
    }

    // MARK: Revealing

    /// Runs the beat while anything moves; it ends by itself once everything has shown and faded in.
    private func keepTime() {
        guard keepsTime, beat == nil else { return }
        beat = Task { [weak self] in
            while let self, !Task.isCancelled {
                self.advance(to: Date())
                guard self.isMoving else { break }
                try? await Task.sleep(for: .seconds(Motion.Reveal.chunkInterval))
            }
            self?.beat = nil
        }
    }

    /// Shows whole words, and the events between them, up to `budget` characters. A word still arriving (no space after
    /// it yet) waits for its end unless the reply is finishing.
    private func reveal(budget: Double, finishing: Bool, at now: Date?) {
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
                load = nil
                parts.apply(event)
            case .toolCallPrepared(let key):
                preparing.removeAll { $0.key == key }
            case .modelLoad, .toolCallPreparing, .proposed, .approvalNeeded, .approvalWithdrawn, .finished,
                .suggestions, .stopped,
                .failed:
                break
            }
            waiting.removeFirst()
        }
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
        load = nil
        parts.apply(reasoning ? .reasoningDelta(text) : .textDelta(text))
        guard !reasoning else { return }
        let run = runStart(of: parts.count - 1)
        let shown = runText(from: run)
        documents[run, default: MarkdownDocument()].update(shown, streaming: true)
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
}

/// A tool call the model is still writing: its key within the reply, and its tool.
struct PreparingCall: Hashable {
    let key: String
    let name: String
    let activity: ToolCall.Activity
}
