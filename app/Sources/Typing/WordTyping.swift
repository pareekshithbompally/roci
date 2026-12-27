/// The word being typed: put right as it ends, read from a swipe, and offered in other ways over the keys.
public struct WordTyping: Sendable {
    public struct Suggestion: Equatable, Sendable {
        public enum Kind: Sendable {
            /// The letters as typed, where they are no word.
            case typed
            /// What the word becomes as it ends.
            case correction
            case word
            /// What was typed before it was put right.
            case undo
        }

        public let text: String
        public let kind: Kind
    }

    private struct Tap: Sendable {
        let letter: Character
        let place: KeyPlace
    }

    /// What the last act left at the cursor, which the next one may change.
    private enum Last: Sendable {
        case corrected(typed: String, to: String)
        /// The word with the space before it, and the other readings of its path.
        case swiped(String, others: [String])
        /// A suggestion with the space after it, which is not the user's own.
        case picked(String)
    }

    /// How much likelier than the letters typed a word must be to replace them: where they are no word, and where they are.
    private static let margin = 2.0
    private static let wordMargin = 7.0
    /// What letters that are no word in the list cost: known to the iPhone, or to nobody.
    private static let knownCost = 15.0
    private static let unknownCost = 22.0
    private static let languageWeight = 1.5
    /// The space nobody typed: "thankyou".
    private static let missedSpaceCost = 6.0
    /// How many of the nearest words are weighed by the words around them.
    private static let nearest = 5
    private static let offered = 3
    /// Marks that end a word, and those before which a suggestion's space goes.
    private static let endings: Set<Character> = [" ", "\n", ",", ".", "!", "?", ";", ":", ")"]
    private static let closings: Set<Character> = [",", ".", "!", "?", ";", ":", ")"]
    private static let sentenceEndings: Set<Character> = [".", "!", "?"]
    private static let openings: Set<Character> = ["(", "[", "{", "“", "‘", "\"", "@", "#", "/", "-"]
    /// Before a word they make it part of an address, a tag or a name in code.
    private static let joints: Set<Character> = ["@", "#", "/", "\\", "_", "-", ".", ":", "&"]

    private let words: WordList
    /// Where each letter of the word was tapped.
    private var taps: [Tap] = []
    private var last: Last?
    /// Words the user chose over their correction.
    private var kept: Set<String> = []

    /// Nil without its list of words.
    public init?() {
        guard let words = WordList.english else { return nil }
        self.words = words
    }

    // MARK: Typing

    /// `before`: the text before the cursor, here and below.
    public mutating func type(_ letter: Character, at place: KeyPlace, after before: String) -> TextEdit {
        let followsSwipe = isAfterSwipe(before)
        last = nil
        if followsSwipe || Self.lastWord(in: before).isEmpty { taps = [] }
        taps.append(Tap(letter: letter, place: place))
        return TextEdit(typing: followsSwipe ? " \(letter)" : String(letter))
    }

    /// Any other character; `corrects`: the word it ends may be put right; `isKnown`: the iPhone knows a word.
    public mutating func end(
        with mark: Character, after before: String, corrects: Bool, isKnown: (String) -> Bool
    ) -> TextEdit {
        defer { taps = [] }
        if case .picked(let word) = last, before.hasSuffix(word) {
            last = nil
            if mark == " " { return TextEdit() }
            if Self.closings.contains(mark) { return TextEdit(deleting: 1, typing: String(mark)) }
        }
        last = nil
        guard corrects, Self.endings.contains(mark), let right = findCorrection(in: before, isKnown: isKnown) else {
            return TextEdit(typing: String(mark))
        }
        let typed = Self.lastWord(in: before)
        last = .corrected(typed: typed, to: right)
        return TextEdit(from: typed, to: right + String(mark))
    }

    /// A swiped word goes whole.
    public mutating func delete(after before: String) -> TextEdit {
        if case .swiped(let word, _) = last, before.hasSuffix(word) {
            last = nil
            return TextEdit(deleting: word.count)
        }
        _ = taps.popLast()
        // A correction's offer to undo it stays.
        if case .corrected = last { return TextEdit(deleting: 1) }
        last = nil
        return TextEdit(deleting: 1)
    }

    // MARK: Swiping

    /// `isCapital`, `isLocked`: how shift stands; `startsSentences`: a capital follows a full stop.
    public mutating func swipe(
        _ path: [KeyPlace], after before: String, isCapital: Bool, isLocked: Bool, startsSentences: Bool,
        isKnown: (String) -> Bool
    ) -> TextEdit? {
        let previous = words.find(Self.plain(Self.previousWord(in: before)))
        let found = SwipeReader(words: words).read(path, after: previous, limit: Self.offered + 1)
        guard !found.isEmpty else { return nil }
        let touches = before.last.map { !$0.isWhitespace && !Self.openings.contains($0) } ?? false
        let startsSentence = startsSentences && touches && before.last.map(Self.sentenceEndings.contains) == true
        let readings = found.map { word in
            let text = spell(words.text(word), isCapital: isCapital || startsSentence, isKnown: isKnown)
            return isLocked ? text.uppercased() : text
        }
        let word = (touches ? " " : "") + readings[0]
        taps = []
        last = .swiped(word, others: Array(readings.dropFirst()))
        return TextEdit(typing: word)
    }

    private func isAfterSwipe(_ before: String) -> Bool {
        guard case .swiped(let word, _) = last else { return false }
        return before.hasSuffix(word)
    }

    // MARK: Suggesting

    public func suggest(after before: String, corrects: Bool, isKnown: (String) -> Bool) -> [Suggestion] {
        switch last {
        case .corrected(let typed, let right) where before.hasSuffix(right):
            return [Suggestion(text: typed, kind: .undo)]
        case .swiped(let word, let others) where before.hasSuffix(word):
            return others.map { Suggestion(text: $0, kind: .word) }
        default: break
        }
        let typed = Self.lastWord(in: before)
        let previous = words.find(Self.plain(Self.previousWord(in: String(before.dropLast(typed.count)))))
        guard !typed.isEmpty else {
            let next = previous.map { words.findNext(after: $0, limit: Self.offered) } ?? []
            return next.map { offer($0, isCapital: false, isKnown) }
        }
        let started = words.find(startingWith: Array(Self.plain(typed).utf8))
        let isCapital = typed.first?.isUppercase == true
        let longer = words.rank(started, after: previous, limit: Self.offered).map {
            offer($0, isCapital: isCapital, isKnown)
        }
        guard corrects, let right = findCorrection(in: before, isKnown: isKnown) else {
            return longer
        }
        let first = [Suggestion(text: typed, kind: .typed), Suggestion(text: right, kind: .correction)]
        return first + longer.filter { $0.text != right && $0.text != typed }.prefix(Self.offered - first.count)
    }

    private func offer(_ word: Int, isCapital: Bool, _ isKnown: (String) -> Bool) -> Suggestion {
        Suggestion(text: spell(words.text(word), isCapital: isCapital, isKnown: isKnown), kind: .word)
    }

    /// Puts `suggestion` in the word's place.
    public mutating func pick(_ suggestion: Suggestion, after before: String) -> TextEdit {
        let typed = Self.lastWord(in: before)
        defer { taps = [] }
        switch (suggestion.kind, last) {
        case (.undo, .corrected(_, let right)):
            last = nil
            kept.insert(suggestion.text)
            return TextEdit(from: right, to: suggestion.text)
        case (_, .swiped(let word, let others)) where before.hasSuffix(word):
            let lead = word.hasPrefix(" ") ? " " : ""
            let rest = others.map { $0 == suggestion.text ? String(word.dropFirst(lead.count)) : $0 }
            last = .swiped(lead + suggestion.text, others: rest)
            return TextEdit(from: word, to: lead + suggestion.text)
        default:
            if suggestion.kind == .typed { kept.insert(suggestion.text) }
            let word = suggestion.text + " "
            last = .picked(word)
            return TextEdit(from: typed, to: word)
        }
    }

    // MARK: Putting right

    /// Nil where the word stays as it is.
    private func findCorrection(in before: String, isKnown: (String) -> Bool) -> String? {
        let typed = Self.lastWord(in: before)
        let ahead = before.dropLast(typed.count)
        guard !typed.isEmpty, typed == String(taps.map(\.letter)), !kept.contains(typed),
            typed.dropFirst().allSatisfy(\.isLowercase), ahead.last.map(Self.joints.contains) != true
        else { return nil }
        let isCapital = typed.first?.isUppercase == true
        let letters = Array(typed.lowercased().utf8)
        let right = letters.count > 1 ? findLikelier(than: letters, after: ahead, isKnown: isKnown) : nil
        let text = spell(right ?? typed.lowercased(), isCapital: isCapital, isKnown: isKnown)
        return text == typed ? nil : text
    }

    /// What the taps more likely meant than `letters`; nil when nothing is likelier by enough.
    private func findLikelier(
        than letters: [UInt8], after ahead: Substring, isKnown: (String) -> Bool
    ) -> String? {
        let previous = words.find(Self.plain(Self.previousWord(in: String(ahead))))
        let typed = String(decoding: letters, as: UTF8.self)
        let word = words.find(typed)
        if let word, words.unoffered.contains(word) { return nil }
        let isWord = word != nil || isKnown(typed) || isKnown(typed.capitalized)
        let reader = TapReader(words: words)
        let places = taps.map(\.place)
        let language = word.map { words.cost($0, after: previous) } ?? (isWord ? Self.knownCost : Self.unknownCost)
        let asTyped = reader.measure(letters, places)
        let wanted = asTyped + Self.languageWeight * language - (isWord ? Self.wordMargin : Self.margin)

        let near = reader.read(places, limit: Self.nearest).filter { $0.word != word }.map { reading in
            (
                text: words.text(reading.word),
                cost: reading.cost + Self.languageWeight * words.cost(reading.word, after: previous)
            )
        }
        let split =
            isWord
            ? nil : findMissedSpace(in: letters, after: previous).map { (text: $0.text, cost: asTyped + $0.cost) }
        let best = (near + [split].compactMap(\.self)).min { $0.cost < $1.cost }
        return best.flatMap { $0.cost <= wanted ? $0.text : nil }
    }

    /// `letters` as two words.
    private func findMissedSpace(in letters: [UInt8], after previous: Int?) -> (text: String, cost: Double)? {
        let texts = letters.indices.dropFirst().map { cut in
            (String(decoding: letters[..<cut], as: UTF8.self), String(decoding: letters[cut...], as: UTF8.self))
        }
        let splits = texts.compactMap { first, second -> (text: String, cost: Double)? in
            guard Self.standsAlone(first), Self.standsAlone(second), let one = words.find(first),
                let two = words.find(second), words.unoffered.isDisjoint(with: [one, two])
            else { return nil }
            let language = words.cost(one, after: previous) + words.cost(two, after: one)
            return ("\(first) \(second)", Self.missedSpaceCost + Self.languageWeight * language)
        }
        return splits.min { $0.cost < $1.cost }
    }

    private static func standsAlone(_ word: String) -> Bool { word.count > 1 || word == "a" || word == "i" }

    /// A word of the list as it is written: I, and the names the iPhone knows only with a capital, have theirs.
    private func spell(_ word: String, isCapital: Bool, isKnown: (String) -> Bool) -> String {
        let isI = word == "i" || word.hasPrefix("i'") || word.hasPrefix("i ")
        let hasCapital = isCapital || isI || (word.count > 1 && !isKnown(word) && isKnown(word.capitalized))
        guard hasCapital, let first = word.first else { return word }
        return first.uppercased() + word.dropFirst()
    }

    // MARK: Reading the text

    private static func isInWord(_ character: Character) -> Bool {
        character.isLetter || character == "'" || character == "’"
    }

    /// The word the cursor is at the end of; empty after anything else.
    private static func lastWord(in text: String) -> String {
        String(text.reversed().prefix(while: isInWord).reversed())
    }

    /// The word a new one follows in the same sentence; empty at its start.
    private static func previousWord(in text: String) -> String {
        lastWord(in: String(text.reversed().drop { $0 == " " }.reversed()))
    }

    /// As the list writes it.
    private static func plain(_ word: String) -> String { word.lowercased().replacing("’", with: "'") }
}
