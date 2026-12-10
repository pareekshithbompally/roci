import Client
import UI

extension SpokenHighlight {
    /// The highlight at the latest of `reached` marks (in time order): its last sentence, and the last word after it.
    static func reached(_ marks: [SpeechMark]) -> SpokenHighlight? {
        guard let sentence = marks.last(where: { $0.unit == .sentence }) else { return nil }
        let word = marks.last { $0.unit == .word && $0.atMs >= sentence.atMs }
        return SpokenHighlight(
            sentence: sentence.text, word: word.map { $0.offset..<$0.offset + $0.text.count })
    }
}
