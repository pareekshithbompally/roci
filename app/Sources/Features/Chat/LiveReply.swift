import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown, the way Claude's desktop app shows it (measured from a screen recording): what has
/// arrived is released on an even beat (`Motion.Reveal.chunkInterval`) at an even pace (`RevealPace`), whole words only,
/// and each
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

    /// The calls in `preparing` already written: each leaves as its call starts, or once the reply moves on without it.
    @ObservationIgnored private var prepared: Set<String> = []
    /// Arrived and not shown yet, in order.
    @ObservationIgnored private var waiting: [ChatEvent] = []
    /// The run of text being written, until the reply moves on from it.
    @ObservationIgnored private var openRun: Int?
    /// When the last chunk was released.
    @ObservationIgnored private var lastRelease: Date?
    @ObservationIgnored private var pace = RevealPace()
    /// Something arrived since the last beat, and when that last was: a word with nothing after it for a while is whole.
    @ObservationIgnored private var hasArrived = false
    @ObservationIgnored private var lastArrival: Date?
    /// The model is done: a word still arriving may show whole.
    @ObservationIgnored private var finished = false
    /// When each run of text's words showed, by the index of its first part, while they still fade in.
    @ObservationIgnored private var steps: [Int: TextReveal] = [:]
    /// The beat, while anything moves; none when the caller advances it (tests).
    @ObservationIgnored private var beat: Task<Void, Never>?
    @ObservationIgnored private let keepsTime: Bool

    /// `keepsTime`: the reply keeps its own beat. Off, the caller advances it (`advance(to:)`).
    init(keepsTime: Bool = true) {
        self.keepsTime = keepsTime
    }

    func receive(_ event: ChatEvent) {
        // What the reply waits on shows at once: it is status, not words to pace. A call being written shows after the
        // words before it, so it never moves as they arrive.
        switch event {
        case .modelLoad(let load):
            self.load = load
            return
        case .toolCallPreparing where waiting.isEmpty:
            prepare(event)
            return
        default:
            break
        }
        waiting.append(event)
        hasArrived = true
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
        _ = reveal(budget: .infinity, finishing: true, at: nil)
        load = nil
        preparing = []
        prepared = []
        isMoving = false
    }

    /// Waits until everything has shown and faded in.
    func waitUntilShown() async {
        await beat?.value
    }

    /// One beat: the pace's share of what has arrived is released, whole words only (the rest waits for the next beats);
    /// the reply stops moving once nothing waits and the last chunk has faded in.
    func advance(to now: Date) {
        let onBeat =
            lastRelease.map { now.timeIntervalSince($0) >= Motion.Reveal.chunkInterval - Motion.Reveal.beatSlack }
            ?? true
        if onBeat, !waiting.isEmpty {
            release(at: now)
            lastRelease = now
        }
        if waiting.isEmpty { pace.rest() }
        let fading = lastRelease.map { now.timeIntervalSince($0) < Motion.Reveal.fadeDuration } ?? false
        isMoving = !waiting.isEmpty || fading
    }

    /// The newest characters' ages in text run `run` at `now`, newest first: those still fading in.
    func ages(of run: Int, at now: Date) -> [Double] {
        steps[run]?.ages(at: now) ?? []
    }

    // MARK: Revealing

    private func release(at now: Date) {
        if hasArrived { lastArrival = now }
        hasArrived = false
        let rested = lastArrival.map { now.timeIntervalSince($0) >= Motion.Reveal.wordRest } ?? false
        let characters = waiting.reduce(0) { $0 + $1.writtenCount }
        let isWhole = finished || rested || waiting.last?.writtenCount == 0
        let share = pace.share(at: now, waiting: characters, isWhole: isWhole)
        pace.spend(reveal(budget: share, finishing: finished || rested, at: now))
    }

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
    /// it yet) waits for its end unless the reply is finishing. Returns how many characters showed.
    private func reveal(budget: Double, finishing: Bool, at now: Date?) -> Int {
        var shown = 0
        events: while let event = waiting.first {
            switch event {
            case .textDelta(let text), .reasoningDelta(let text):
                let isReasoning = if case .reasoningDelta = event { true } else { false }
                let more = waiting.count > 1 || finishing
                let take = TextReveal.wholeWords(of: text, within: budget - Double(shown), complete: more)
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
                load = nil
                settleText()
                start(call)
                parts.apply(event)
            case .sourcesFound:
                load = nil
                parts.apply(event)
            case .toolCallPreparing:
                prepare(event)
            case .toolCallPrepared(let key):
                prepared.insert(key)
            case .modelLoad, .proposed, .approvalNeeded, .approvalWithdrawn, .finished, .stopped,
                .failed:
                break
            }
            waiting.removeFirst()
        }
        // Over, not just resting: a table's last row may still be coming.
        if finished || now == nil, waiting.isEmpty { settleText() }
        return shown
    }

    private func prepare(_ event: ChatEvent) {
        guard case .toolCallPreparing(let key, let name, let activity) = event else { return }
        settleText()
        // A key comes again after a step whose calls never started: that line has gone.
        preparing.removeAll { $0.key == key }
        prepared.remove(key)
        preparing.append(PreparingCall(key: key, name: name, activity: activity))
    }

    /// A call takes its own preparing line's place the first time it shows. Calls start in the order they were written, so
    /// a line still before it is a call that was skipped, and goes too.
    private func start(_ call: ToolCall) {
        let isNew = !parts.contains { if case .tool(let old) = $0 { old.id == call.id } else { false } }
        guard isNew, let index = preparing.firstIndex(where: { $0.name == call.name }) else { return }
        prepared.subtract(preparing[...index].map(\.key))
        preparing.removeSubrange(...index)
    }

    /// The reply has moved on from its text, or ended: what was held back as still arriving (a table's last row) shows.
    private func settleText() {
        guard let run = openRun else { return }
        documents[run]?.update(runText(from: run))
        openRun = nil
    }

    private func append(_ text: String, reasoning: Bool, at now: Date?) {
        guard !text.isEmpty else { return }
        load = nil
        preparing.removeAll { prepared.contains($0.key) }
        prepared = []
        parts.apply(reasoning ? .reasoningDelta(text) : .textDelta(text))
        guard !reasoning else { return settleText() }
        let run = runStart(of: parts.count - 1)
        openRun = run
        var document = documents[run] ?? MarkdownDocument()
        let before = document.shownCount
        document.update(runText(from: run), streaming: true)
        documents[run] = document
        // Only what shows fades in: a table's rows and text held back would fade the words above them again.
        let arrived = document.shownCount - before
        guard let now, arrived > 0 else { return }
        steps[run, default: TextReveal()].record(arrived, at: now)
    }

    /// The first part of the run of text ending at `index`: text parts with only sources between them.
    private func runStart(of index: Int) -> Int {
        var before = index - 1
        while before >= 0, case .source = parts[before] { before -= 1 }
        if before >= 0, case .text = parts[before] { return runStart(of: before) }
        return index
    }

    /// The run's words, from its first part to the first that isn't text or a source.
    private func runText(from start: Int) -> String {
        var words = ""
        for part in parts[start...] {
            switch part {
            case .text(let text): words += text
            case .source: continue
            default: return words
            }
        }
        return words
    }
}

extension ChatEvent {
    /// The characters it writes; none for anything but words.
    fileprivate var writtenCount: Int {
        switch self {
        case .textDelta(let text), .reasoningDelta(let text): text.count
        default: 0
        }
    }
}

/// A tool call the model is still writing: its key within the reply, and its tool.
struct PreparingCall: Hashable {
    let key: String
    let name: String
    let activity: ToolCall.Activity
}
