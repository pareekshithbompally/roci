/// Reads taps as the words they may have been meant for: each tap is weighed against every key near it, and one letter may be
/// missing, extra or swapped with the next.
struct TapReader {
    struct Reading {
        let word: Int
        /// How far the taps are from it, as -ln(p).
        let cost: Double
    }

    /// The words that start as the taps so far do.
    private struct State {
        var words: Range<Int>
        var length: Int
        var cost: Double
        /// It has its one change.
        var isChanged: Bool
    }

    /// How far taps spread round a key's middle, in keys and rows.
    private static let spread = KeyPlace(0.29, 0.26)
    /// A key this unlikely isn't tried.
    private static let farthest = 9.0
    private static let changeCost = 7.0
    private static let swapCost = 5.0
    /// The apostrophe nobody types: "dont".
    private static let apostropheCost = 0.5
    /// How many states go on from each tap.
    private static let width = 64

    let words: WordList

    /// The nearest words, the nearest first.
    func read(_ taps: [KeyPlace], limit: Int) -> [Reading] {
        let choices = taps.map(Self.weigh)
        var states = [[State]](repeating: [], count: taps.count + 2)
        states[0] = [State(words: 0..<words.count, length: 0, cost: 0, isChanged: false)]
        for tap in taps.indices {
            var here = Self.keepBest(states[tap])
            addUntyped(to: &here)
            for state in here { step(state, over: tap, choices, into: &states) }
        }
        var last = states[taps.count]
        addUntyped(to: &last)
        return findWords(in: last, limit: limit)
    }

    /// What it costs to have meant exactly `letters`, a letter for each tap.
    func measure(_ letters: [UInt8], _ taps: [KeyPlace]) -> Double {
        zip(letters, taps).reduce(0) { sum, pair in
            sum + (Self.weigh(pair.1).first { $0.letter == pair.0 }?.cost ?? Self.farthest)
        }
    }

    private typealias Choice = (letter: UInt8, cost: Double)

    /// The keys near a tap, against the nearest.
    private static func weigh(_ tap: KeyPlace) -> [Choice] {
        let all = LetterKeys.letters.compactMap { letter -> Choice? in
            LetterKeys.place(of: letter).map { (letter, (($0 - tap) / spread).squaredLength / 2) }
        }
        let least = all.map(\.cost).min() ?? 0
        return all.map { ($0.letter, $0.cost - least) }.filter { $0.cost <= farthest }
    }

    private static func keepBest(_ states: [State]) -> [State] {
        guard states.count > width else { return states }
        return Array(states.sorted { $0.cost < $1.cost }.prefix(width))
    }

    private func grow(_ state: State, by letter: UInt8, cost: Double, isChanged: Bool? = nil) -> State? {
        let words = words.narrow(state.words, at: state.length, to: letter)
        guard !words.isEmpty else { return nil }
        return State(
            words: words, length: state.length + 1, cost: state.cost + cost, isChanged: isChanged ?? state.isChanged)
    }

    /// Letters the word has and no tap stands for: an apostrophe, or the one that is missing.
    private func addUntyped(to states: inout [State]) {
        var at = 0
        while at < states.count {
            let state = states[at]
            at += 1
            if let next = grow(state, by: LetterKeys.apostrophe, cost: Self.apostropheCost) { states.append(next) }
            guard !state.isChanged else { continue }
            states += LetterKeys.letters.compactMap { grow(state, by: $0, cost: Self.changeCost, isChanged: true) }
        }
    }

    private func step(_ state: State, over tap: Int, _ choices: [[Choice]], into states: inout [[State]]) {
        states[tap + 1] += choices[tap].compactMap { grow(state, by: $0.letter, cost: $0.cost) }
        guard !state.isChanged else { return }
        var skipping = state
        skipping.cost += Self.changeCost
        skipping.isChanged = true
        states[tap + 1].append(skipping)
        guard tap + 1 < choices.count, let first = Self.nearest(choices[tap]),
            let second = Self.nearest(choices[tap + 1]),
            let half = grow(state, by: second, cost: Self.swapCost, isChanged: true),
            let swapped = grow(half, by: first, cost: 0)
        else { return }
        states[tap + 2].append(swapped)
    }

    private static func nearest(_ choices: [Choice]) -> UInt8? { choices.min { $0.cost < $1.cost }?.letter }

    private func findWords(in states: [State], limit: Int) -> [Reading] {
        var found: [Int: Double] = [:]
        for state in states where words.length(state.words.lowerBound) == state.length {
            found[state.words.lowerBound] = min(state.cost, found[state.words.lowerBound] ?? .infinity)
        }
        let readings = found.lazy.filter { !words.unoffered.contains($0.key) }.map {
            Reading(word: $0.key, cost: $0.value)
        }
        return Array(readings.sorted { ($0.cost, $0.word) < ($1.cost, $1.word) }.prefix(limit))
    }
}
