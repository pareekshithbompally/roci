import Testing

@testable import UI

struct OutlineTests {
    /// Reading a long reply, its question is the current one, whichever way the reader came to it.
    @Test func aQuestionStaysCurrentWhileItsReplyIsRead() {
        let outline = Outline([
            .init(id: "q1", level: 1, title: "First", body: ["r1"]),
            .init(id: "q2", level: 1, title: "Second", body: ["r2"]),
        ])
        #expect(outline.current(shown: ["r1"]) == "q1")
        #expect(outline.current(shown: ["r1", "q2", "r2"]) == "q2")
        #expect(outline.current(shown: ["r2"]) == "q2")
        #expect(outline.current(shown: []) == nil)
    }
}
