/// The vocabulary's Sounds Like spellings written as their terms, for the keyboard, which has no backend. The rules are
/// the backend's (`transcription/vocabulary.rs`): whole words, the longest spelling first, ASCII case ignored.
public struct Respelling: Codable, Equatable, Sendable {
    private struct Spelling: Codable, Equatable {
        let heard: String
        let term: String
    }

    private let spellings: [Spelling]

    public init(_ terms: [VocabularyTerm]) {
        spellings =
            terms.flatMap { term in
                term.soundsLike.map { Spelling(heard: $0.trimmed, term: term.term) }
            }
            .filter { !$0.heard.isEmpty }
            .sorted { $0.heard.utf8.count > $1.heard.utf8.count }
    }

    public func apply(to text: String) -> String {
        guard !spellings.isEmpty else { return text }
        let heard = spellings.map { (Array($0.heard.unicodeScalars), $0.term) }
        var written = String.UnicodeScalarView()
        var rest = Array(text.unicodeScalars)[...]
        var isInWord = false
        while let next = rest.first {
            if !isInWord, let (spelling, term) = heard.first(where: { Self.starts(rest, with: $0.0) }) {
                written.append(contentsOf: term.unicodeScalars)
                rest = rest.dropFirst(spelling.count)
                isInWord = true
            } else {
                written.append(next)
                rest = rest.dropFirst()
                isInWord = next.isInWord
            }
        }
        return String(written)
    }

    /// `text` starts with `spelling` as a whole word.
    private static func starts(_ text: ArraySlice<Unicode.Scalar>, with spelling: [Unicode.Scalar]) -> Bool {
        guard text.count >= spelling.count, zip(text, spelling).allSatisfy({ $0.lowercasedASCII == $1.lowercasedASCII })
        else { return false }
        return text.dropFirst(spelling.count).first?.isInWord != true
    }
}

extension String {
    fileprivate var trimmed: String {
        String(drop(while: \.isWhitespace).reversed().drop(while: \.isWhitespace).reversed())
    }
}

extension Unicode.Scalar {
    /// Indic vowel signs and viramas are inside a word, though not all count as letters.
    fileprivate var isInWord: Bool {
        let isIndicSign = (0x0900...0x0DFF).contains(value) && !["।", "॥", "॰"].contains(self)
        return properties.isAlphabetic || properties.numericType != nil || isIndicSign
    }

    fileprivate var lowercasedASCII: Unicode.Scalar {
        ("A"..."Z").contains(self) ? Unicode.Scalar(UInt8(value) + 32) : self
    }
}
