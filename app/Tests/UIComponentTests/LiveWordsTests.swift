import Foundation
import Testing

@testable import UI

/// The live words, ten points a character and room for twenty.
@MainActor struct LiveWordsTests {
    private func line() -> LiveWordsLine { LiveWordsLine(room: 200) { CGFloat($0.count) * 10 } }

    /// However the words come, one that shows keeps its line and place.
    @Test func aShownWordNeverMoves() {
        let said = "Ask Priya whether the meter shipment can move to Thursday because the warehouse is closed"
        var line = line()
        var places: [Int: LiveWordsLine.Word] = [:]
        let ends = said.indices.filter { said[$0] == " " }
        for (firm, end) in zip([said.startIndex] + ends, ends) {
            line.hear(committed: String(said[..<firm]), tentative: String(said[firm..<end]))
            line.showNext()
            for word in line.words {
                #expect(places[word.index].map { $0.line == word.line && $0.x == word.x } ?? true)
                places[word.index] = word
            }
        }
        line.hear(committed: said, tentative: "")
        line.showAll()
        #expect(line.words.map(\.text).joined(separator: " ") == said)
        #expect(line.current > 1)
        #expect(line.drawn.allSatisfy { $0.line >= line.current - 1 })
    }

    /// A better hearing changes the word in place, moving only what follows it on the line; fewer words take the last away.
    @Test func aBetterHearingChangesInPlace() {
        var line = line()
        line.hear(committed: "the", tentative: " meters ship")
        line.showAll()
        line.hear(committed: "the meter", tentative: " ship")
        #expect(line.words.map(\.text) == ["the", "meter", "ship"])
        #expect(line.words.map(\.x) == [0, 34, 88])
        #expect(line.words.map(\.isSettled) == [true, true, false])
        line.hear(committed: "the meter", tentative: "")
        #expect(line.words.map(\.text) == ["the", "meter"])
    }

    /// Words stand as far apart as the text that replaces them: measured in the font they are drawn in.
    @Test func wordsAreMeasuredAsTheyAreDrawn() {
        let look = LiveWords.Look.composer(width: 300)
        let drawn = NSAttributedString(
            string: "shipment", attributes: [.font: look.text.appKitFont(), .kern: Typography.tracking])
        #expect(look.makeRuler()("shipment") == drawn.size().width)
    }

    /// With every line on show, a better hearing or a new width wraps the words again, none over another.
    @Test func wordsOnShowWrapAgain() {
        var line = LiveWordsLine(room: 100, gap: 10, showsAllLines: true) { CGFloat($0.count) * 10 }
        line.hear(committed: "the ship can move now", tentative: "")
        line.showAll()
        #expect(line.words.map(\.line) == [0, 0, 1, 1, 2])
        #expect(line.extent == 80, "a bubble is as wide as its widest line")
        line.hear(committed: "the shipment can move now", tentative: "")
        #expect(line.words.map(\.line) == [0, 1, 2, 2, 3])
        #expect(line.words.map(\.x) == [0, 0, 0, 40, 0])
        line.fit(room: 300)
        #expect(line.words.allSatisfy { $0.line == 0 })
        #expect(line.drawn.count == 5)
    }

    /// A word still being heard waits: it shows once the next one starts, or once it has rested.
    @Test func aWordShowsOnlyWhole() {
        var line = line()
        line.hear(committed: "the", tentative: " ship")
        line.showNext()
        line.showNext()
        #expect(line.words.map(\.text) == ["the"])
        line.hear(committed: "the", tentative: " shipment can")
        line.showNext()
        #expect(line.words.map(\.text) == ["the", "shipment"])
        #expect(line.waiting == 0)
        line.endNewest()
        line.showNext()
        #expect(line.words.map(\.text) == ["the", "shipment", "can"])
    }

    /// A word going on from firm into tentative text is one word; text without spaces and long links break across lines.
    @Test func wordsAreWholeAndAlwaysFit() {
        var line = line()
        line.hear(committed: "the ship", tentative: "ment")
        line.showAll()
        #expect(line.words.map(\.text) == ["the", "shipment"])
        #expect(line.words.map(\.isSettled) == [true, false])
        line.hear(committed: String(repeating: "木", count: 30), tentative: "")
        line.showAll()
        #expect(line.words.count == 30)
        #expect(line.words.allSatisfy { $0.x + 10 <= 200 })
    }

    /// A burst comes out one word at a time, whole within a second.
    @Test func aBurstComesOutAsAStream() {
        var pace = LiveWordsPace()
        var now = ContinuousClock.now
        var waiting = 6
        var shown: [Int] = []
        for frame in 0..<60 where waiting > 0 {
            if pace.isDue(at: now, waiting: waiting) {
                waiting -= 1
                shown.append(frame)
            }
            now += .seconds(1.0 / 60)
        }
        #expect(waiting == 0)
        #expect(zip(shown, shown.dropFirst()).allSatisfy { $1 - $0 >= 3 })
    }
}
