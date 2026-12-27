import Foundation
import Testing

@testable import UI

struct KeyTypingTests {
    private let now = Date(timeIntervalSinceReferenceDate: 0)

    /// A sentence starts with a capital, and only its first letter is one.
    @Test func aSentenceStartsWithACapital() {
        var keys = KeyTyping()
        let shift = { (text: String, capitals: KeyTyping.Capitals) in
            keys.follow(text, capitals: capitals)
            return keys.face.shift
        }
        #expect(shift("", .sentences) == .once)
        #expect(shift("Hi", .sentences) == .off)
        #expect(shift("Hi.", .sentences) == .off)
        #expect(shift("Hi. ", .sentences) == .once)
        #expect(shift("Hi\n", .sentences) == .once)
        #expect(shift("Hi there ", .sentences) == .off)
        #expect(shift("Hi there ", .words) == .once)
        #expect(shift("", .never) == .off)
        keys.follow("", capitals: .sentences)
        let typed = keys.type("h") + keys.type("i")
        #expect(typed == "Hi")
    }

    /// Shift pressed off at a sentence's start stays off until the text changes; twice in a row it holds.
    @Test func shiftIsTheUsersToo() {
        var keys = KeyTyping()
        keys.follow("", capitals: .sentences)
        keys.pressShift(at: now)
        keys.follow("", capitals: .sentences)
        #expect(keys.face.shift == .off)
        keys.pressShift(at: now + 0.2)
        keys.follow("A", capitals: .sentences)
        #expect(keys.face.shift == .locked)
        let typed = keys.type("b") + keys.type("c")
        #expect(typed == "BC")
        keys.pressShift(at: now + 5)
        #expect(keys.face.shift == .off)
    }

    /// Two quick spaces end a sentence only after a word; slow ones, or ones after a letter, are spaces.
    @Test func twoSpacesEndASentence() {
        var keys = KeyTyping()
        let press = { (text: String, after: TimeInterval) in
            keys.follow(text, capitals: .sentences)
            return keys.pressSpace(at: now + after)
        }
        #expect(press("Hi", 0) == .insert)
        #expect(press("Hi ", 0.2) == .endSentence)
        #expect(press("Hi. ", 0.4) == .insert)
        #expect(press("Hi.  ", 0.6) == .insert)
        #expect(press("Hi", 5) == .insert)
        #expect(press("Hi ", 9) == .insert)
    }
}
