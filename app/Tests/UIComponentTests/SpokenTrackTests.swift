import Testing

@testable import UI

struct SpokenTrackTests {
    private func words(_ range: Range<Int>?, in track: SpokenTrack) -> String? {
        range.map { String(decoding: Array(track.text.utf8)[$0], as: UTF8.self) }
    }

    /// A sentence said twice lights where it is said, its word with it, and a word pressed plays from its own time.
    @Test func aRepeatedSentenceIsFollowedWhereItIsSaid() {
        let track = SpokenTrack(
            "Call Priya. Then rest. Call Priya.",
            marks: [
                .init("Call Priya.", start: 0), .init("Priya.", offset: 5, start: 0.5),
                .init("Then rest.", start: 1),
                .init("Call Priya.", start: 2), .init("Priya.", offset: 5, start: 2.5),
            ])
        #expect(track.heard(at: 0.6) == .init(sentence: 0..<11, word: 5..<11))
        #expect(track.heard(at: 1.2) == .init(sentence: 12..<22, word: nil), "no word left lit from the one before")
        #expect(track.heard(at: 2.6) == .init(sentence: 23..<34, word: 28..<34))
        #expect(track.start(at: 30) == 2.5 && track.start(at: 14) == 1)
    }

    /// Rust counts a letter and its vowel sign as two: the word after them is still the one lit.
    @Test func wordsAreCountedInScalars() {
        let sentence = "नमस्ते दुनिया आज"
        let track = SpokenTrack(
            sentence, marks: [.init(sentence, start: 0), .init("दुनिया", offset: 7, start: 1)])
        #expect(words(track.heard(at: 1)?.word, in: track) == "दुनिया")
    }
}
