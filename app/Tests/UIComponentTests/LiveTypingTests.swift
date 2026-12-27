import Testing

@testable import UI

struct LiveTypingTests {
    /// Types into `text` as a field would.
    private func apply(_ edit: LiveTyping.Edit?, to text: inout String) {
        guard let edit else { return }
        text = text.dropLast(edit.deleting) + edit.typing
    }

    /// Words appear as heard, change where the model changes its mind, and leave what was there alone.
    @Test func wordsFollowWhatIsHeard() {
        var (live, text) = (LiveTyping(), "Hello.")
        for heard in ["I", "I can sea", "I can see it"] { apply(live.show(heard, after: text), to: &text) }
        #expect(text == "Hello. I can see it")
        apply(live.finish("I can see it.", after: text), to: &text)
        #expect(text == "Hello. I can see it.")
    }

    @Test func callingItOffTakesBackOnlyItsWords() {
        var (live, text) = (LiveTyping(), "Hello.")
        apply(live.show("never mind", after: text), to: &text)
        apply(live.takeBack(after: text), to: &text)
        #expect(text == "Hello.")
        #expect(live.show("never mind that", after: text) == nil)
    }

    /// Sent, or edited, while still talking: nothing more is taken back, and what was said since comes at the end.
    @Test func aTextThatWasLeftOnlyGetsTheRest() {
        var (live, text) = (LiveTyping(), "")
        apply(live.show("See you at five", after: text), to: &text)
        text = ""
        #expect(live.show("See you at five or six", after: text) == nil)
        apply(live.finish("See you at five or six", after: text), to: &text)
        #expect(text == "or six")
    }

    /// The field curls quotes, and iOS gives only the end of a long text.
    @Test func itKnowsItsWordsAsTheFieldHasThem() {
        var live = LiveTyping()
        _ = live.show("Fine. I don't", after: "")
        #expect(live.show("Fine. I don't know", after: "I don’t") == .init(deleting: 0, typing: " know"))
    }
}
