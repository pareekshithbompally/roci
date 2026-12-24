import Foundation

/// Something named in a sentence: drawn as its symbol and title, one character to the text around it.
public struct TextToken: Hashable, Sendable, Codable, Identifiable {
    public let id: String
    public let title: String
    public let systemImage: String

    public init(id: String, title: String, systemImage: String) {
        self.id = id
        self.title = title
        self.systemImage = systemImage
    }
}

/// Text with tokens in it, in order: what a `TokenField` holds.
public struct TokenText: Hashable, Sendable, Codable {
    public enum Piece: Hashable, Sendable, Codable {
        case text(String)
        case token(TextToken)
    }

    /// No two texts side by side and none empty, so the same words are always equal.
    public private(set) var pieces: [Piece] = []

    public init(_ pieces: [Piece] = []) {
        pieces.forEach { append($0) }
    }

    public init(_ text: String) {
        self.init([.text(text)])
    }

    public var isEmpty: Bool { pieces.isEmpty }

    /// The words as anyone reads them, each token as its title.
    public var plain: String { pieces.map(\.plain).joined() }

    /// Each token with where its title is in `plain`, as UTF-8 byte places.
    public var tokens: [(token: TextToken, range: Range<Int>)] {
        var found: [(token: TextToken, range: Range<Int>)] = []
        var start = 0
        for piece in pieces {
            let end = start + piece.plain.utf8.count
            if case .token(let token) = piece { found.append((token, start..<end)) }
            start = end
        }
        return found
    }

    private mutating func append(_ piece: Piece) {
        guard case .text(let more) = piece else { return pieces.append(piece) }
        guard !more.isEmpty else { return }
        guard case .text(let last)? = pieces.last else { return pieces.append(piece) }
        pieces[pieces.count - 1] = .text(last + more)
    }
}

extension TokenText.Piece {
    fileprivate var plain: String {
        switch self {
        case .text(let text): text
        case .token(let token): token.title
        }
    }
}

/// The word the caret is in when it asks for something by name: after an "@", or a "/" that opens the text.
public struct TypedWord: Hashable, Sendable {
    public let trigger: Character
    /// What is typed after the trigger, up to the caret; it may hold spaces.
    public let query: String
    /// The trigger and the query, in the field's UTF-16 places.
    public let range: NSRange

    /// The character a token takes in a field's text.
    static let tokenCharacter: Character = "\u{FFFC}"

    /// The word in `text` at `caret`; nil where none is being typed.
    static func find(in text: String, caret: Int) -> TypedWord? {
        let before = (text as NSString).substring(to: caret)
        return findMention(in: before) ?? findCommand(in: before)
    }

    /// The last "@" that starts a word.
    private static func findMention(in text: String) -> TypedWord? {
        guard let at = text.range(of: "@", options: .backwards)?.lowerBound else { return nil }
        if at > text.startIndex {
            let previous = text[text.index(before: at)]
            guard previous.isWhitespace || "([{".contains(previous) else { return nil }
        }
        return make(from: at, in: text)
    }

    /// A "/" as the text's first character.
    private static func findCommand(in text: String) -> TypedWord? {
        text.first == "/" ? make(from: text.startIndex, in: text) : nil
    }

    private static func make(from start: String.Index, in text: String) -> TypedWord? {
        let query = text[text.index(after: start)...]
        let isOpen = query.first?.isWhitespace != true && !query.contains { $0.isNewline || $0 == tokenCharacter }
        guard isOpen else { return nil }
        return TypedWord(
            trigger: text[start], query: String(query), range: NSRange(start..<text.endIndex, in: text))
    }
}
