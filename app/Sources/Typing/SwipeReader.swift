import Foundation

/// Reads a finger's path over the letters as the words whose own path, from key to key, it is most like.
struct SwipeReader {
    /// Points both paths are laid out in.
    private static let points = 32
    /// How far from where the finger landed and lifted a word's first and last keys may be, in keys.
    private static let startReach = 1.6
    private static let endReach = 2.25
    /// How far from the path any of its keys may be.
    private static let keyReach = 1.95
    /// How long its path may be, as a share of the finger's.
    private static let lengths = 0.34...1.95
    /// What a mean squared key between the paths costs, and between their shapes alone.
    private static let placeWeight = 29.0
    private static let shapeWeight = 50.0
    private static let languageWeight = 1.0
    private static let pairedLanguageWeight = 1.45
    /// How many words are compared closely, and how far along two paths a point may look for its match.
    private static let shortlist = 100
    private static let slack = 5

    private struct Candidate {
        let word: Int
        let path: [KeyPlace]
        let cost: Double
    }

    let words: WordList

    /// The likeliest words, the likeliest first.
    func read(_ path: [KeyPlace], after previous: Int?, limit: Int) -> [Int] {
        guard let start = path.first, let end = path.last else { return [] }
        let finger = Self.layOut(path)
        let shape = Self.normalize(finger)
        let weight = previous == nil ? Self.languageWeight : Self.pairedLanguageWeight
        let near = findKeys(near: path)
        let length = Self.measure(path)
        var candidates: [Candidate] = []
        for first in near where (Self.place(first) - start).length <= Self.startReach {
            for word in words.find(startingWith: [first]) where !words.unoffered.contains(word) {
                guard let keys = findPath(of: word, over: near, endingBy: end, length: length) else { continue }
                let points = Self.layOut(keys)
                let ends = Self.weighEnd(keys[0] - start) + Self.weighEnd(keys[keys.count - 1] - end)
                let language = weight * words.cost(word, after: previous)
                let form = Self.shapeWeight * Self.compare(shape, Self.normalize(points))
                candidates.append(
                    Candidate(
                        word: word, path: points,
                        cost: ends + language + form + Self.placeWeight * Self.compare(finger, points)))
            }
        }
        let close = candidates.sorted { $0.cost < $1.cost }.prefix(Self.shortlist).map { candidate in
            let gain = Self.compare(finger, candidate.path) - Self.align(finger, candidate.path)
            return (word: candidate.word, cost: candidate.cost - Self.placeWeight * gain)
        }
        return close.sorted { $0.cost < $1.cost }.prefix(limit).map(\.word)
    }

    // MARK: Which words

    private static func place(_ letter: UInt8) -> KeyPlace { LetterKeys.place(of: letter) ?? .zero }

    /// The letters the finger passed.
    private func findKeys(near path: [KeyPlace]) -> Set<UInt8> {
        Set(
            LetterKeys.letters.filter { letter in
                let key = Self.place(letter)
                return zip(path, path.dropFirst()).contains { Self.distance(from: key, to: $0, $1) <= Self.keyReach }
            })
    }

    /// The word's keys, one after the other; nil when the finger can't have meant it.
    private func findPath(of word: Int, over near: Set<UInt8>, endingBy end: KeyPlace, length: Double) -> [KeyPlace]? {
        let letters = words.letters(word)
        guard letters.count > 1, let last = letters.last(where: { $0 != LetterKeys.apostrophe }),
            near.contains(last), (Self.place(last) - end).length <= Self.endReach
        else { return nil }
        var path: [KeyPlace] = []
        for letter in letters where letter != LetterKeys.apostrophe {
            guard near.contains(letter) else { return nil }
            let key = Self.place(letter)
            // A double letter is one key.
            if path.last != key { path.append(key) }
        }
        guard path.count > 1, Self.lengths.contains(Self.measure(path) / length) else { return nil }
        return path
    }

    // MARK: Paths

    private static func measure(_ path: [KeyPlace]) -> Double {
        zip(path, path.dropFirst()).reduce(0) { $0 + ($1.1 - $1.0).length }
    }

    private static func distance(from point: KeyPlace, to start: KeyPlace, _ end: KeyPlace) -> Double {
        let line = end - start
        guard line.squaredLength > 0 else { return (point - start).length }
        let along = min(max(((point - start) * line).sum() / line.squaredLength, 0), 1)
        return (point - start - line * along).length
    }

    /// The same path in evenly spaced points.
    private static func layOut(_ path: [KeyPlace]) -> [KeyPlace] {
        let step = measure(path) / Double(points - 1)
        guard step > 0 else { return Array(repeating: path[0], count: points) }
        var (laid, passed, piece) = ([path[0]], 0.0, 1)
        while laid.count < points - 1 {
            let wanted = step * Double(laid.count)
            var length = (path[piece] - path[piece - 1]).length
            while passed + length < wanted, piece < path.count - 1 {
                passed += length
                piece += 1
                length = (path[piece] - path[piece - 1]).length
            }
            let share = length > 0 ? min((wanted - passed) / length, 1) : 0
            laid.append(path[piece - 1] + (path[piece] - path[piece - 1]) * share)
        }
        return laid + [path[path.count - 1]]
    }

    /// The path's shape alone: round its own middle, its longer side 1.
    private static func normalize(_ path: [KeyPlace]) -> [KeyPlace] {
        let middle = path.reduce(.zero, +) / Double(path.count)
        let (low, high) = path.reduce((path[0], path[0])) { (pointwiseMin($0.0, $1), pointwiseMax($0.1, $1)) }
        let size = max((high - low).max(), .ulpOfOne)
        return path.map { ($0 - middle) / size }
    }

    /// The mean squared distance, point by point.
    private static func compare(_ one: [KeyPlace], _ other: [KeyPlace]) -> Double {
        zip(one, other).reduce(0) { $0 + ($1.0 - $1.1).squaredLength } / Double(points)
    }

    /// The same, each point against its best match a little before or after: a finger doesn't keep one speed.
    private static func align(_ one: [KeyPlace], _ other: [KeyPlace]) -> Double {
        var above = [Double](repeating: .infinity, count: points + 1)
        above[0] = 0
        for row in 0..<points {
            var here = [Double](repeating: .infinity, count: points + 1)
            for column in max(0, row - slack)...min(points - 1, row + slack) {
                let least = min(above[column], above[column + 1], here[column])
                here[column + 1] = least + (one[row] - other[column]).squaredLength
            }
            above = here
        }
        return above[points] / Double(points)
    }

    /// What it costs to land or lift `offset` from a key: most do so close by, a few stray.
    private static func weighEnd(_ offset: KeyPlace) -> Double {
        let near = { (spread: Double) in exp(-offset.squaredLength / (2 * spread * spread)) / (spread * spread) }
        let atKey = 0.85 / (0.28 * 0.28) + 0.15 / (0.85 * 0.85)
        return log(atKey / (0.85 * near(0.28) + 0.15 * near(0.85)))
    }
}
