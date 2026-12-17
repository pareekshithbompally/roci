import Foundation

/// The sweep of a reply's newest lines (`Motion.Reveal`): when each of their characters shows, for `RevealFade`. The
/// caller keeps the beat and the text.
public struct TextReveal: Sendable {
    /// Each released line's length and when its sweep starts, while its words still come in.
    private var released: [(count: Int, at: Date)] = []

    public init() {}

    /// Sweeps in `count` more characters from `start`; lines done coming in are let go. Returns when the sweep ends.
    public mutating func sweep(_ count: Int, from start: Date) -> Date {
        released.removeAll { Self.end(of: $0) + Motion.Reveal.riseDuration <= start }
        released.append((count, start))
        return Self.end(of: (count, start))
    }

    /// The newest characters' ages at `now`, newest first, below zero before they show: those still coming in.
    public func ages(at now: Date) -> [Double] {
        var ages: [Double] = []
        for line in released.reversed() {
            guard now.timeIntervalSince(Self.end(of: line)) < Motion.Reveal.riseDuration else { break }
            let age = now.timeIntervalSince(line.at)
            ages += (0..<line.count).reversed().map { age - Double($0) / Motion.Reveal.sweepRate }
        }
        return ages
    }

    private static func end(of line: (count: Int, at: Date)) -> Date {
        line.at + Double(line.count) / Motion.Reveal.sweepRate
    }

    /// How many characters of `text` to show: up to the end of its last whole word, or all of it when it is `complete`.
    public static func wholeWords(of text: String, complete: Bool) -> Int {
        if complete { return text.count }
        guard let lastSpace = text.lastIndex(where: \.isWhitespace) else { return 0 }
        return text.distance(from: text.startIndex, to: lastSpace) + 1
    }
}
