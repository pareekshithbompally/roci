import Foundation

/// A dictation's words in the text being written: typed as they are heard, and put right as the model changes its mind.
public struct LiveTyping: Equatable, Sendable {
    /// What changes before the cursor: how many characters go, then what is typed.
    public struct Edit: Equatable, Sendable {
        public let deleting: Int
        public let typing: String
    }

    /// What it typed, and the space it began with.
    private var typed = ""
    private var lead = ""
    /// The text was sent or edited, or its keyboard went: what is there is the user's, and nothing is taken back.
    private var isLeft = false

    public init() {}

    /// `text`: all that is heard so far; `before`: the text before the cursor. Nil when nothing is to change.
    public mutating func show(_ text: String, after before: String) -> Edit? {
        guard isWriting(after: before) else { return nil }
        if typed.isEmpty { lead = Self.lead(of: text, after: before) }
        return change(to: text.isEmpty ? "" : lead + text)
    }

    /// `text`: the dictation as it ends. In a text that was left, only the words not typed yet.
    public mutating func finish(_ text: String, after before: String) -> Edit? {
        if isWriting(after: before) { return show(text, after: before) }
        let rest = Self.words(of: text, missingIn: String(typed.dropFirst(lead.count)))
        guard !rest.isEmpty else { return nil }
        return Edit(deleting: 0, typing: Self.lead(of: rest, after: before) + rest)
    }

    /// The dictation is called off: its words go, unless the text was left.
    public mutating func takeBack(after before: String) -> Edit? {
        defer { isLeft = true }
        return isWriting(after: before) ? change(to: "") : nil
    }

    /// Its keyboard goes: the words typed stay.
    public mutating func leave() { isLeft = isLeft || !typed.isEmpty }

    private mutating func isWriting(after before: String) -> Bool {
        if !typed.isEmpty, !Self.ends(before, with: typed) { isLeft = true }
        return !isLeft
    }

    private mutating func change(to text: String) -> Edit? {
        guard text != typed else { return nil }
        let same = zip(typed, text).prefix { $0 == $1 }.count
        defer { typed = text }
        return Edit(deleting: typed.count - same, typing: String(text.dropFirst(same)))
    }

    /// A space before words that would touch the ones already there.
    private static func lead(of text: String, after before: String) -> String {
        let touches = before.last.map { !$0.isWhitespace } ?? false
        let isWord = text.first.map { $0.isLetter || $0.isNumber } ?? false
        return touches && isWord ? " " : ""
    }

    /// iOS may give only the end of a long text, and the field may have curled the quotes.
    private static func ends(_ before: String, with typed: String) -> Bool {
        let (before, typed) = (straighten(before), straighten(typed))
        return before.hasSuffix(typed) || (!before.isEmpty && typed.hasSuffix(before))
    }

    private static func straighten(_ text: String) -> String {
        String(text.map { "‘’".contains($0) ? "'" : "“”".contains($0) ? "\"" : $0 })
    }

    /// `text` from the first whole word that `typed` hasn't.
    private static func words(of text: String, missingIn typed: String) -> String {
        let same = zip(typed, text).prefix { $0 == $1 }.count
        let (shared, rest) = (text.prefix(same), text.dropFirst(same))
        guard let next = rest.first, !next.isWhitespace, !next.isPunctuation else {
            return String(rest.drop(while: \.isWhitespace))
        }
        return String(text[(shared.lastIndex(where: \.isWhitespace).map(text.index(after:)) ?? text.startIndex)...])
    }
}
