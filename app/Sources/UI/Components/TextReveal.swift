import Foundation

/// The glide's two rules, the same for a reply streaming in and live dictation (`Motion.Reveal`): how much to release
/// on a beat (up to a chunk, to its last whole word), and how long each released stretch has been showing, for
/// `RevealFade`. The caller keeps the beat and the text.
public struct TextReveal: Sendable {
    /// Each released stretch's length and when it showed, while it still fades in.
    private var released: [(count: Int, at: Date)] = []

    public init() {}

    /// Notes `count` more characters shown at `now`; stretches done fading are let go.
    public mutating func record(_ count: Int, at now: Date) {
        released.removeAll { now.timeIntervalSince($0.at) >= Motion.Reveal.fadeDuration }
        released.append((count, now))
    }

    /// The newest characters' ages at `now`, newest first: those still fading in.
    public func ages(at now: Date) -> [Double] {
        var ages: [Double] = []
        for stretch in released.reversed() {
            let age = now.timeIntervalSince(stretch.at)
            guard age < Motion.Reveal.fadeDuration else { break }
            ages += Array(repeating: age, count: stretch.count)
        }
        return ages
    }

    /// How many characters of `text` to show within `budget`: up to the end of its last whole word, or all of it when
    /// it is `complete` and fits. A first word longer than the budget (a long link) shows whole once it has ended. None
    /// while the first word is still arriving.
    public static func wholeWords(of text: String, within budget: Double, complete: Bool) -> Int {
        guard budget >= 1 else { return 0 }
        if complete, Double(text.count) <= budget { return text.count }
        let window = text.prefix(Int(min(budget, Double(text.count))))
        if let lastSpace = window.lastIndex(where: \.isWhitespace) {
            return window.distance(from: window.startIndex, to: lastSpace) + 1
        }
        if let end = text.firstIndex(where: \.isWhitespace) { return text.distance(from: text.startIndex, to: end) + 1 }
        return complete ? text.count : 0
    }
}
