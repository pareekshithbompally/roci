import Foundation

/// How much of a streaming reply to show on each beat: an even flow at the writer's own speed, a little behind it, so the
/// uneven way text arrives never shows. The more waits, the faster it goes (`Motion.Reveal.lead`).
public struct RevealPace: Sendable {
    /// Characters a second now.
    private var rate = Motion.Reveal.rates.lowerBound
    /// Characters that may show; below zero after a word longer than its share, made up on the next beats.
    private var credit = Motion.Reveal.firstShare
    private var last: Date?

    public init() {}

    /// The characters that may show at `now`, `waiting` having arrived; `isWhole` when no more will join them, so what is
    /// left keeps its speed to the end.
    public mutating func share(at now: Date, waiting: Int, isWhole: Bool) -> Double {
        let wanted = Double(waiting) / Motion.Reveal.lead
        rate = min(
            max(isWhole ? max(wanted, rate) : wanted, Motion.Reveal.rates.lowerBound), Motion.Reveal.rates.upperBound)
        credit += rate * (last.map { now.timeIntervalSince($0) } ?? 0)
        // A wait (a tool running) saves nothing up.
        credit = min(credit, Motion.Reveal.chunkMax)
        last = now
        return credit
    }

    /// `count` characters were shown.
    public mutating func spend(_ count: Int) { credit -= Double(count) }

    /// Nothing waits: the next words start afresh.
    public mutating func rest() {
        last = nil
        credit = Motion.Reveal.firstShare
    }
}
