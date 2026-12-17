import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown: its text a whole line at a time (a paragraph, a list item, a line of code), laid out
/// where it stays, then its words swept in (`ages(of:at:)`, `RevealFade`), so nothing on screen wraps again. Tool calls
/// and sources show when the text before them has. Only the streaming reply's view reads it.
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
    /// The last beat that released something, and when the newest line's sweep ends: the next line's starts there.
    @ObservationIgnored private var lastRelease: Date?
    @ObservationIgnored private var sweptBy: Date = .distantPast
    /// Something arrived since the last beat, and when that last was: a line with nothing after it for a while is whole.
    @ObservationIgnored private var hasArrived = false
    @ObservationIgnored private var lastArrival: Date?
    /// The model is done: its last line is whole.
    @ObservationIgnored private var finished = false
    /// How each run of text's words come in, by the index of its first part, while they still do.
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

    /// The model is done: what's left shows on the next beats, its last line included.
    func finish() {
        finished = true
        keepTime()
    }

    /// Shows everything at once, without fading (a stop or a failure).
    func showAll() {
        beat?.cancel()
        beat = nil
        steps = [:]
        reveal(finishing: true, at: nil)
        load = nil
        preparing = []
        prepared = []
        isMoving = false
    }

    /// Waits until everything has shown and faded in.
    func waitUntilShown() async {
        await beat?.value
    }

    /// One beat: the whole lines that have arrived are released, each once the sweep before it is done; the reply stops
    /// moving once nothing waits and its last words are in place.
    func advance(to now: Date) {
        let onBeat =
            lastRelease.map { now.timeIntervalSince($0) >= Motion.Reveal.chunkInterval - Motion.Reveal.beatSlack }
            ?? true
        if onBeat, !waiting.isEmpty {
            if hasArrived { lastArrival = now }
            hasArrived = false
            let rested = lastArrival.map { now.timeIntervalSince($0) >= Motion.Reveal.lineRest } ?? false
            reveal(finishing: finished || rested, at: now)
            lastRelease = now
        }
        isMoving = !waiting.isEmpty || now.timeIntervalSince(sweptBy) < Motion.Reveal.riseDuration
    }

    /// The newest characters' ages in text run `run` at `now`, newest first: those still fading in.
    func ages(of run: Int, at now: Date) -> [Double] {
        steps[run]?.ages(at: now) ?? []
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

    /// Shows what waits, in order, until a line still arriving (unless the reply is `finishing`) or one still being swept
    /// in; all of it at once with no `now`.
    private func reveal(finishing: Bool, at now: Date?) {
        while let event = waiting.first {
            if let now, sweptBy > now + Motion.Reveal.chunkInterval { return }
            switch event {
            case .textDelta:
                guard finishing || hasWholeLine else { return }
                revealLine(at: now)
                continue
            case .reasoningDelta(let text):
                guard revealThinking(text, finishing: finishing, at: now) else { return }
                continue
            default:
                show(event)
            }
            waiting.removeFirst()
        }
        // Over, not just resting: a table's last row may still be coming.
        if finished || now == nil { settleText() }
    }

    /// Whether the text waiting first has its line's end, or the reply has moved on from it; sources don't end a line.
    private var hasWholeLine: Bool {
        var line = ""
        for event in waiting {
            switch event {
            case .textDelta(let text):
                if Self.lineEnd(in: text, after: line) != nil { return true }
                line += text
            case .sourcesFound: continue
            default: return true
            }
        }
        return false
    }

    /// Where the line begun with `line` ends in `text`. Blank lines go with the line after them: shown alone, they would
    /// take the place of what the reply waits on, with nothing to see.
    private static func lineEnd(in text: String, after line: String) -> String.Index? {
        let isBlank = line.allSatisfy(\.isWhitespace)
        guard let start = isBlank ? text.firstIndex(where: { !$0.isWhitespace }) : text.startIndex else { return nil }
        return text[start...].firstIndex(where: \.isNewline)
    }

    /// Shows the text waiting first up to its line's end, with the sources found along it.
    private func revealLine(at now: Date?) {
        var line = ""
        var words = ""
        loop: while let event = waiting.first {
            switch event {
            case .textDelta(let text):
                waiting.removeFirst()
                let end = Self.lineEnd(in: text, after: line)
                let part = end.map { String(text[...$0]) } ?? text
                line += part
                words += part
                guard end != nil else { continue }
                if part.count < text.count { waiting.insert(.textDelta(String(text.dropFirst(part.count))), at: 0) }
                break loop
            case .sourcesFound:
                append(words, reasoning: false, at: now)
                words = ""
                show(waiting.removeFirst())
            default:
                break loop
            }
        }
        append(words, reasoning: false, at: now)
    }

    /// Shows thinking's whole words as they arrive; false when its last word is still arriving.
    private func revealThinking(_ text: String, finishing: Bool, at now: Date?) -> Bool {
        let take = TextReveal.wholeWords(of: text, complete: waiting.count > 1 || finishing)
        append(String(text.prefix(take)), reasoning: true, at: now)
        guard take < text.count else {
            waiting.removeFirst()
            return true
        }
        waiting[0] = .reasoningDelta(String(text.dropFirst(take)))
        return false
    }

    /// Shows an event that isn't words.
    private func show(_ event: ChatEvent) {
        switch event {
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
        case .textDelta, .reasoningDelta, .modelLoad, .proposed, .approvalNeeded, .approvalWithdrawn, .finished,
            .stopped, .failed:
            break
        }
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
        // Only what shows is swept in: a table's rows and text held back would sweep the words above them again.
        let arrived = document.shownCount - before
        guard let now, arrived > 0 else { return }
        sweptBy = steps[run, default: TextReveal()].sweep(arrived, from: max(now, sweptBy))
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

/// A tool call the model is still writing: its key within the reply, and its tool.
struct PreparingCall: Hashable {
    let key: String
    let name: String
    let activity: ToolCall.Activity
}
