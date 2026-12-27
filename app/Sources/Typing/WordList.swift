import Foundation

/// English words, how often each is used and how often after another; read in place from its file, so it takes no memory
/// that iOS counts against a keyboard. Costs are -ln(p): the lower, the commoner.
///
/// The file, little-endian: "WRDS", the counts of words, pairs and letters; where each word starts; its cost in eighths;
/// where its pairs start; their second words; their costs; then the letters, a-z and ', of all the words in order.
final class WordList: @unchecked Sendable {
    static let english = Bundle.module.url(forResource: "English", withExtension: "words").flatMap(WordList.init)

    let count: Int
    /// Keeps the file mapped; nothing changes it.
    private let file: NSData
    private let costs: UnsafeRawPointer
    private let starts: UnsafeRawPointer
    private let firstPairs: UnsafeRawPointer
    private let seconds: UnsafeRawPointer
    private let pairCosts: UnsafeRawPointer
    private let letters: UnsafeRawPointer
    /// Swear words and slurs: left as typed, never offered or put in a word's place.
    private(set) var unoffered: Set<Int> = []

    private static let headerSize = 16
    private static let costSteps = 8.0
    /// What a pair the file doesn't have costs over the second word alone.
    private static let unpairedCost = 0.9

    init?(url: URL) {
        guard let file = try? NSData(contentsOf: url, options: .alwaysMapped), file.length > Self.headerSize else {
            return nil
        }
        let base = file.bytes
        let number = { (at: Int) in Int(base.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
        guard Data(bytes: base, count: 4) == Data("WRDS".utf8) else { return nil }
        let (count, pairs, size) = (number(4), number(8), number(12))
        let offsets = 4 * (count + 1)
        starts = base + Self.headerSize
        costs = starts + offsets
        firstPairs = costs + (count + 3) / 4 * 4
        seconds = firstPairs + offsets
        pairCosts = seconds + 4 * pairs
        letters = pairCosts + pairs
        guard letters + size == base + file.length else { return nil }
        self.count = count
        self.file = file
        unoffered = Self.readUnoffered().reduce(into: []) { places, word in
            if let place = find(word) { places.insert(place) }
        }
    }

    private static func readUnoffered() -> [String] {
        let url = Bundle.module.url(forResource: "Unoffered", withExtension: "txt")
        let text = url.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
        return text.split(separator: "\n").map(String.init)
    }

    // MARK: A word

    func length(_ word: Int) -> Int { number(starts, word + 1) - number(starts, word) }

    func letters(_ word: Int) -> UnsafeRawBufferPointer {
        UnsafeRawBufferPointer(start: letters + number(starts, word), count: length(word))
    }

    func text(_ word: Int) -> String { String(decoding: letters(word), as: UTF8.self) }

    func find(_ text: String) -> Int? {
        let letters = Array(text.utf8)
        let found = find(startingWith: letters)
        guard let first = found.first, length(first) == letters.count else { return nil }
        return first
    }

    /// The words that start with `letters`; one that is just those letters is the first.
    func find(startingWith letters: [UInt8]) -> Range<Int> {
        var found = 0..<count
        for (place, letter) in letters.enumerated() { found = narrow(found, at: place, to: letter) }
        return found
    }

    /// Those of `words` with `letter` at `place`; they must share all the letters before it.
    func narrow(_ words: Range<Int>, at place: Int, to letter: UInt8) -> Range<Int> {
        let first = search(words) { self.letter($0, at: place) >= Int(letter) }
        return first..<search(first..<words.upperBound) { self.letter($0, at: place) > Int(letter) }
    }

    /// -1 past its end, so a word stands before those that go on from it.
    private func letter(_ word: Int, at place: Int) -> Int {
        let start = number(starts, word)
        guard start + place < number(starts, word + 1) else { return -1 }
        return Int(letters.load(fromByteOffset: start + place, as: UInt8.self))
    }

    // MARK: How common

    func cost(_ word: Int, after previous: Int?) -> Double {
        let alone = Self.unpairedCost + cost(costs, word)
        guard let previous else { return alone }
        let pairs = pairs(of: previous)
        let at = search(pairs) { number(seconds, $0) >= word }
        guard at < pairs.upperBound, number(seconds, at) == word else { return alone }
        return min(alone, cost(pairCosts, at))
    }

    /// The likeliest words after `previous`.
    func findNext(after previous: Int, limit: Int) -> [Int] {
        rank(pairs(of: previous), limit: limit) { pair in
            unoffered.contains(number(seconds, pair)) ? .infinity : cost(pairCosts, pair)
        }.map { number(seconds, $0) }
    }

    /// The likeliest of `words` after `previous`.
    func rank(_ words: Range<Int>, after previous: Int?, limit: Int) -> [Int] {
        rank(words, limit: limit) { unoffered.contains($0) ? .infinity : cost($0, after: previous) }
    }

    private func rank(_ items: Range<Int>, limit: Int, by cost: (Int) -> Double) -> [Int] {
        var best: [(item: Int, cost: Double)] = []
        for item in items {
            let cost = cost(item)
            guard cost < .infinity else { continue }
            if best.count == limit, let last = best.last, cost >= last.cost { continue }
            best.insert((item, cost), at: best.firstIndex { cost < $0.cost } ?? best.count)
            if best.count > limit { best.removeLast() }
        }
        return best.map(\.item)
    }

    // MARK: Reading the file

    private func pairs(of word: Int) -> Range<Int> { number(firstPairs, word)..<number(firstPairs, word + 1) }

    private func number(_ table: UnsafeRawPointer, _ at: Int) -> Int {
        Int(table.loadUnaligned(fromByteOffset: 4 * at, as: UInt32.self))
    }

    private func cost(_ table: UnsafeRawPointer, _ at: Int) -> Double {
        Double(table.load(fromByteOffset: at, as: UInt8.self)) / Self.costSteps
    }

    /// The first of `items`, which are in order, that `isReached`; their end when none is.
    private func search(_ items: Range<Int>, _ isReached: (Int) -> Bool) -> Int {
        var (low, high) = (items.lowerBound, items.upperBound)
        while low < high {
            let middle = (low + high) / 2
            if isReached(middle) { high = middle } else { low = middle + 1 }
        }
        return low
    }
}
