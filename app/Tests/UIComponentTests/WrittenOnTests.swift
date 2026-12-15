import Testing

@testable import UI

struct WrittenOnTests {
    /// Words go straight on from one line to the next, a word's letters together, and all have faded in by the end.
    @Test func linesAreWrittenOneAfterAnother() {
        let pace = WrittenPace(["Draft the beta invite", "Why?"])
        #expect(pace.start(of: 0) == 0)
        #expect(pace.start(of: 1) == Motion.Reveal.chunkInterval * 2)
        let ages = pace.ages(of: 0, at: 0)
        #expect(ages.count == "Draft the beta invite".count)
        #expect(ages.last == 0 && ages.first! < 0)
        #expect(pace.ages(of: 1, at: pace.end).isEmpty)
    }
}
