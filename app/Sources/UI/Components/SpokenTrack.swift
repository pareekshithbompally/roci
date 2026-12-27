import Foundation

/// A recording's words with when each is said, placed in its text once: following it, or playing from a word, only looks up.
public struct SpokenTrack: Hashable, Sendable {
    /// What a voice said when: a sentence, or a word of the sentence before it.
    public struct Mark: Sendable {
        let text: String
        /// Where a word starts in its sentence, in Unicode scalars, as Rust counts; nil for a sentence.
        let offset: Int?
        let start: TimeInterval

        public init(_ text: String, offset: Int? = nil, start: TimeInterval) {
            self.text = text
            self.offset = offset
            self.start = start
        }
    }

    /// The sentence being said and its word, as UTF-8 byte ranges of the text.
    struct Heard: Hashable {
        var sentence: Range<Int>
        var word: Range<Int>?
    }

    private struct Stretch: Hashable {
        let bytes: Range<Int>
        let start: TimeInterval
    }

    public let text: String
    private let sentences: [Stretch]
    /// None when the voice times no words.
    private let words: [Stretch]

    /// `marks` in time order; one whose words aren't found in `text` is left out.
    public init(_ text: String, marks: [Mark] = []) {
        var sentences: [Stretch] = []
        var words: [Stretch] = []
        var sentence: Range<String.Index>?
        var end = text.startIndex
        for mark in marks {
            if let offset = mark.offset {
                guard let sentence,
                    let word = text[sentence].range(ofScalars: offset..<offset + mark.text.unicodeScalars.count)
                else { continue }
                words.append(Stretch(bytes: text.bytes(of: word), start: mark.start))
            } else {
                // Looked for after the one before, so a sentence said twice is lit where it is said.
                sentence = text.range(of: mark.text, options: .literal, range: end..<text.endIndex)
                guard let sentence else { continue }
                end = sentence.upperBound
                sentences.append(Stretch(bytes: text.bytes(of: sentence), start: mark.start))
            }
        }
        self.text = text
        self.sentences = sentences
        self.words = words
    }

    /// It can be followed, and played from a word.
    var isTimed: Bool { !sentences.isEmpty }

    /// When each stretch starts, for a player to stop at (`AudioPlayback.load`).
    public var beats: [TimeInterval] { (sentences + words).map(\.start) }

    /// Players round a time: one this little short of a stretch is in it.
    private static let slack: TimeInterval = 0.01

    /// What is being said at `time`; nil before the first sentence.
    func heard(at time: TimeInterval) -> Heard? {
        let time = time + Self.slack
        guard let sentence = sentences.last(where: { $0.start <= time })?.bytes else { return nil }
        let word = words.last { $0.start <= time }?.bytes
        return Heard(sentence: sentence, word: word.flatMap { sentence.contains($0.lowerBound) ? $0 : nil })
    }

    /// When the word at `byte` is said, or its sentence where words aren't timed.
    func start(at byte: Int) -> TimeInterval? {
        [sentences, words]
            .compactMap { $0.last { $0.bytes.lowerBound <= byte } }
            .max { $0.bytes.lowerBound < $1.bytes.lowerBound }?
            .start
    }
}

extension StringProtocol {
    /// The stretch at `scalars`, counted in Unicode scalars as Rust counts characters; nil past the end.
    public func range(ofScalars scalars: Range<Int>) -> Range<String.Index>? {
        let all = unicodeScalars
        guard let lower = all.index(all.startIndex, offsetBy: scalars.lowerBound, limitedBy: all.endIndex),
            let upper = all.index(lower, offsetBy: scalars.count, limitedBy: all.endIndex)
        else { return nil }
        return lower..<upper
    }
}

extension String {
    /// `range` as UTF-8 byte offsets.
    fileprivate func bytes(of range: Range<Index>) -> Range<Int> {
        let start = utf8.distance(from: startIndex, to: range.lowerBound)
        return start..<start + utf8.distance(from: range.lowerBound, to: range.upperBound)
    }
}
