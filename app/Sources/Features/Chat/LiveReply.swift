import Client
import Foundation
import Observation
import UI

/// The reply streaming in, as shown, OpenCode's way: what arrives shows at once, and each new word fades in once
/// (`ages(of:at:)`, `RevealFade`) while what is already on screen holds still. A word whose letters arrive in pieces
/// fades from when it first showed. Tool calls and sources show in their place. Only the streaming reply's view reads
/// it, so only that view redraws.
@Observable @MainActor
final class LiveReply {
    /// The reply's parts shown so far.
    private(set) var parts: [ChatPart] = []
    /// Each text part's markdown, by its index in `parts`, parsed as its blocks close.
    private(set) var documents: [Int: MarkdownDocument] = [:]
    /// Whether a word is still fading in: the display's clock runs only then.
    private(set) var isMoving = false

    /// When each text part's words showed: each step's range of the part, and when it showed. Only the steps still
    /// fading in are kept.
    @ObservationIgnored private var steps: [Int: [(shown: Range<Int>, at: Date)]] = [:]
    @ObservationIgnored private let clock: () -> Date

    init(clock: @escaping () -> Date = Date.init) {
        self.clock = clock
    }

    func receive(_ event: ChatEvent) {
        switch event {
        case .textDelta(let text): append(text, reasoning: false)
        case .reasoningDelta(let text): append(text, reasoning: true)
        case .toolCall(let call): update(call)
        case .sourcesFound(let sources): parts += sources.map(ChatPart.source)
        case .finished, .stopped, .failed: break
        }
    }

    /// One frame of the display's clock: the clock stops once the last word has faded in.
    func advance(to now: Date) {
        isMoving = newestStep.map { now.timeIntervalSince($0) < Motion.Reveal.fadeDuration } ?? false
    }

    /// Waits for the last word to finish fading in, so a finished reply settles without a jump.
    func waitUntilFaded() async {
        guard let newest = newestStep else { return }
        let left = Motion.Reveal.fadeDuration - clock().timeIntervalSince(newest)
        if left > 0 { try? await Task.sleep(for: .seconds(left)) }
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

    private var newestStep: Date? {
        steps.values.compactMap { $0.last?.at }.max()
    }

    private func append(_ text: String, reasoning: Bool) {
        guard !text.isEmpty else { return }
        switch (parts.last, reasoning) {
        case (.text(let current)?, false): parts[parts.count - 1] = .text(current + text)
        case (.reasoning(let current)?, true): parts[parts.count - 1] = .reasoning(current + text)
        default: parts.append(reasoning ? .reasoning(text) : .text(text))
        }
        guard !reasoning, case .text(let shown)? = parts.last else { return }
        let index = parts.count - 1
        documents[index, default: MarkdownDocument()].update(Self.healingOpenMarks(shown))
        logStep(of: index, adding: text, to: shown)
        isMoving = true
    }

    /// Records when `text` showed at the end of `shown`. Letters that finish a word already on screen take that word's
    /// time, so a word fades in once however its letters arrive.
    private func logStep(of part: Int, adding text: String, to shown: String) {
        let now = clock()
        var log = steps[part, default: []].filter { now.timeIntervalSince($0.at) < Motion.Reveal.fadeDuration }
        let start = shown.count - text.count
        let finishing = text.prefix { !$0.isWhitespace }.count
        let midWord = shown.prefix(start).last.map { !$0.isWhitespace } ?? false
        if finishing > 0 {
            if midWord {
                // The word's own step, still fading, grows; a word that has faded in shows its last letters at once.
                if let last = log.last, last.shown.upperBound == start {
                    log[log.count - 1].shown = last.shown.lowerBound..<(start + finishing)
                }
            } else {
                log.append((shown: start..<(start + finishing), at: now))
            }
        }
        if finishing < text.count {
            log.append((shown: (start + finishing)..<shown.count, at: now))
        }
        steps[part] = log
    }

    private func update(_ call: ToolCall) {
        if let index = parts.firstIndex(where: { if case .tool(let old) = $0 { old.id == call.id } else { false } }) {
            parts[index] = .tool(call)
        } else {
            parts.append(.tool(call))
        }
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
