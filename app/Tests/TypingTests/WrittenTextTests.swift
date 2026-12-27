import Testing

@testable import Typing

struct WrittenTextTests {
    private let start = ContinuousClock.now

    /// "He" typed over an empty text, a moment apart.
    private func typeHe() -> WrittenText {
        var text = WrittenText()
        text.write(TextEdit(typing: "H"), over: "", at: start)
        text.write(TextEdit(typing: "e"), over: "H", at: start + .milliseconds(80))
        return text
    }

    @Test func anAppThatIsBehindIsNotBelievedYet() {
        var text = typeHe()
        let soon = start + .milliseconds(100)
        #expect(text.read(.init(), at: soon) == "He")
        #expect(text.read(.init(before: "H", hasText: true), at: soon) == "He")
        #expect(text.read(.init(before: "He", hasText: true), at: soon) == "He")
    }

    @Test func whatTheAppChangedItselfCounts() {
        var text = typeHe()
        #expect(text.read(.init(before: "Hey there", hasText: true), at: start + .milliseconds(100)) == "Hey there")
        // Sent: the field is empty again.
        #expect(text.read(.init(), at: start + .seconds(2)).isEmpty)
        // The cursor went to the start.
        #expect(text.read(.init(after: "He", hasText: true), at: start + .seconds(2)).isEmpty)
    }

    /// A blank line of an app that shows its text is a blank line.
    @Test func aBlankLineIsBelieved() {
        var text = typeHe()
        #expect(text.read(.init(before: "He", hasText: true), at: start + .seconds(1)) == "He")
        #expect(text.read(.init(hasText: true), at: start + .seconds(2)).isEmpty)
    }

    @Test func anAppThatNeverShowsItsTextIsWrittenInAllTheSame() {
        var text = typeHe()
        let later = start + .seconds(5)
        #expect(text.read(.init(hasText: true), at: later) == "He")
        text.write(TextEdit(deleting: 1, typing: "i"), over: "He", at: later)
        #expect(text.read(.init(hasText: true), at: later) == "Hi")
    }
}
