import Testing

@testable import Typing

struct WordTypingTests {
    /// A field that is typed into; the iPhone's own dictionary knows a few names.
    private struct Field {
        var words: WordTyping
        var text = ""
        private let known: Set<String> = ["Monday", "Priya"]

        init() throws { words = try #require(WordTyping()) }

        func isKnown(_ word: String) -> Bool { known.contains(word) }

        mutating func apply(_ edit: TextEdit) { text = text.dropLast(edit.deleting) + edit.typing }

        /// Taps the middle of each key.
        mutating func type(_ characters: String) throws {
            for character in characters {
                guard let letter = character.lowercased().utf8.first, let place = LetterKeys.place(of: letter) else {
                    apply(words.end(with: character, after: text, corrects: true, isKnown: isKnown))
                    continue
                }
                apply(words.type(character, at: place, after: text))
            }
        }

        /// Drags from key to key, as straight as a ruler.
        mutating func swipe(_ word: String) throws {
            let keys = word.utf8.compactMap(LetterKeys.place)
            let path = zip(keys, keys.dropFirst()).flatMap { from, to in
                (0..<8).map { from + (to - from) * (Double($0) / 8) }
            }
            let edit = words.swipe(
                path + keys.suffix(1), after: text, isCapital: false, isLocked: false, startsSentences: true,
                isKnown: isKnown)
            apply(try #require(edit))
        }

        var suggestions: [WordTyping.Suggestion] { words.suggest(after: text, corrects: true, isKnown: isKnown) }
    }

    @Test(arguments: [
        ("teh ", "the "), ("dont ", "don't "), ("i ", "I "), ("thankyou ", "thank you "), ("monday ", "Monday "),
        ("Helllo, ", "Hello, "), ("tomorow ", "tomorrow "),
    ])
    func aSlipIsPutRight(typed: String, right: String) throws {
        var field = try Field()
        try field.type(typed)
        #expect(field.text == right)
    }

    /// Words, names, codes and addresses are the user's.
    @Test(arguments: ["the ", "form ", "Priya ", "NASA ", "@teh ", "src/teh "])
    func whatWasMeantStays(typed: String) throws {
        var field = try Field()
        try field.type(typed)
        #expect(field.text == typed)
    }

    /// Delete after a correction offers what was typed, which then stays.
    @Test func aCorrectionCanBeUndone() throws {
        var field = try Field()
        try field.type("teh ")
        field.apply(field.words.delete(after: field.text))
        let undo = try #require(field.suggestions.first)
        #expect(undo == .init(text: "teh", kind: .undo))
        field.apply(field.words.pick(undo, after: field.text))
        try field.type(" ")
        #expect(field.text == "teh ")
    }

    @Test func aPickedWordHasItsSpace() throws {
        var field = try Field()
        try field.type("tomorr")
        let word = try #require(field.suggestions.first { $0.text == "tomorrow" })
        field.apply(field.words.pick(word, after: field.text))
        try field.type(" ")
        #expect(field.text == "tomorrow ")
        try field.type(",")
        #expect(field.text == "tomorrow ,")
    }

    @Test(arguments: ["hello", "world", "keyboard", "meeting", "tomorrow", "because"])
    func aSwipeIsReadAsItsWord(word: String) throws {
        var field = try Field()
        try field.swipe(word)
        #expect(field.text == word)
    }

    /// Spaces go between swiped words by themselves, and delete takes a swiped word whole.
    @Test func swipedWordsStandApart() throws {
        var field = try Field()
        try field.swipe("hello")
        try field.swipe("world")
        #expect(field.text == "hello world")
        field.apply(field.words.delete(after: field.text))
        #expect(field.text == "hello")
        try field.type(".")
        #expect(field.text == "hello.")
    }

    /// Swear words stay as they are typed, and are never offered, put in a word's place or read from a swipe.
    @Test func swearWordsAreTheUsersAlone() throws {
        var field = try Field()
        try field.type("shit ")
        #expect(field.text == "shit ")
        field = try Field()
        try field.type("shi")
        #expect(!field.suggestions.contains { $0.text.lowercased().hasPrefix("shit") })
        field = try Field()
        try field.swipe("shit")
        #expect(field.text != "shit")
    }
}
