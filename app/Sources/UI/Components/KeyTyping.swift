import Foundation

/// What the iPhone keyboard's keys type next: the page that shows, and the letters' case.
public struct KeyTyping: Equatable, Sendable {
    public enum Page: Sendable {
        case letters, numbers, symbols
    }

    public enum Shift: Sendable {
        case off, once, locked
    }

    /// Where the field written in wants capitals by itself.
    public enum Capitals: Sendable {
        case never, words, sentences, always
    }

    /// What the space key does to the text.
    public enum Space: Equatable, Sendable {
        case insert
        /// The space already there becomes a full stop and a space.
        case endSentence
    }

    /// What the keys show, which most letters typed don't change.
    public struct Face: Equatable, Sendable {
        public fileprivate(set) var page = Page.letters
        public fileprivate(set) var shift = Shift.off

        public init() {}
    }

    public private(set) var face = Face()
    /// The text before the cursor; nil until it is known.
    private var before: String?
    private var capitals = Capitals.sentences
    private var lastShift: Date?
    private var lastSpace: Date?
    /// Two presses this close are one double press, seconds.
    private static let doublePress: TimeInterval = 0.4

    public init() {}

    /// The text before the cursor changed: a letter that starts a sentence is a capital.
    public mutating func follow(_ text: String, capitals: Capitals) {
        guard text != before || capitals != self.capitals else { return }
        before = text
        self.capitals = capitals
        guard face.shift != .locked else { return }
        face.shift = startsWithCapital ? .once : .off
    }

    /// What `key` types; the one capital is then used up.
    public mutating func type(_ key: String) -> String {
        lastSpace = nil
        guard face.shift != .off else { return key }
        if face.shift == .once { face.shift = .off }
        return key.uppercased()
    }

    /// Twice in a row after a word ends the sentence. Letters come back after either.
    public mutating func pressSpace(at now: Date) -> Space {
        face.page = .letters
        let isDouble = lastSpace.map { now.timeIntervalSince($0) < Self.doublePress } ?? false
        guard isDouble, endsWithWordAndSpace else {
            lastSpace = now
            return .insert
        }
        lastSpace = nil
        return .endSentence
    }

    /// Once for one capital, twice in a row to hold them, again to let go.
    public mutating func pressShift(at now: Date) {
        let isDouble = lastShift.map { now.timeIntervalSince($0) < Self.doublePress } ?? false
        lastShift = isDouble ? nil : now
        guard !isDouble else { return face.shift = .locked }
        face.shift = face.shift == .off ? .once : .off
    }

    public mutating func show(_ page: Page) { face.page = page }

    private var startsWithCapital: Bool {
        let text = before ?? ""
        switch capitals {
        case .never: return false
        case .always: return true
        case .words: return text.last?.isWhitespace ?? true
        case .sentences:
            guard let end = text.lastIndex(where: { !$0.isWhitespace }) else { return true }
            let gap = text[text.index(after: end)...]
            return gap.contains(where: \.isNewline) || (!gap.isEmpty && ".?!".contains(text[end]))
        }
    }

    private var endsWithWordAndSpace: Bool {
        guard let before, before.last == " ", let end = before.dropLast().last else { return false }
        return end.isLetter || end.isNumber
    }
}

extension KeyTyping {
    /// Keys to the first row, and letters to the third.
    static let columns = 10
    static let thirdRowColumns: CGFloat = 7
}

extension KeyTyping.Page {
    /// Its three rows of characters; the keys that act stand beside the third.
    var rows: [[String]] {
        let rows =
            switch self {
            case .letters: ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
            case .numbers: ["1234567890", "-/:;()$&@\"", ".,?!'"]
            case .symbols: ["[]{}#%^*+=", "_\\|~<>€£¥•", ".,?!'"]
            }
        return rows.map { $0.map(String.init) }
    }
}
