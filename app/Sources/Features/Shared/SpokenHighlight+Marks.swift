import Client
import Foundation
import UI

extension SpokenHighlight {
    /// The highlight at the latest of `reached` marks (in time order): its last sentence, and the last word after it.
    static func reached(_ marks: [SpeechMark]) -> SpokenHighlight? {
        guard let sentence = marks.last(where: { $0.unit == .sentence }) else { return nil }
        let word = marks.last { $0.unit == .word && $0.atMs >= sentence.atMs }
        return SpokenHighlight(sentence: sentence.text, word: word.flatMap { $0.characters(in: sentence.text) })
    }
}

extension SpeechMark {
    /// The word's characters in `sentence`: Rust counts scalars, of which a letter with its vowel sign has two.
    fileprivate func characters(in sentence: String) -> Range<Int>? {
        guard let range = sentence.range(ofScalars: offset..<offset + text.unicodeScalars.count) else { return nil }
        let start = sentence.distance(from: sentence.startIndex, to: range.lowerBound)
        return start..<start + sentence.distance(from: range.lowerBound, to: range.upperBound)
    }
}

extension GalleryItem {
    /// A recording's words with when each is said; nil when it has none.
    var track: SpokenTrack? {
        guard let text, !text.isEmpty else { return nil }
        return SpokenTrack(
            text,
            marks: marks.map {
                .init($0.text, offset: $0.unit == .word ? $0.offset : nil, start: TimeInterval($0.atMs) / 1000)
            })
    }
}
