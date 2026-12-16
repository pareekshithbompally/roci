import Foundation

/// Reads inline Markdown once, left to right; text still arriving (`isOpen`) leaves out what isn't known yet.
struct InlineParser {
    /// A part of the text as read, styled in place once the marks around it pair up.
    struct Token {
        enum Content {
            case text(String)
            case formula(String)
            case mark(Mark)
        }

        var content: Content
        var intent: InlinePresentationIntent = []
        var link: URL?
    }

    /// A `[` or `![` still waiting for its `]`.
    private struct Bracket {
        let token: Int
        let start: Int
        let isImage: Bool
    }

    private let chars: [Character]
    private let isOpen: Bool
    private var index = 0
    private var words = ""
    private var tokens: [Token] = []
    private var brackets: [Bracket] = []
    /// Backtick runs of these lengths have no pair further on, so a long line is never searched twice for one.
    private var unpairedTicks: Set<Int> = []

    private init(_ source: String, isOpen: Bool) {
        chars = Array(source)
        self.isOpen = isOpen
    }

    static func parse(_ source: String, isOpen: Bool) -> [InlineMarkdown.Piece] {
        var parser = InlineParser(source, isOpen: isOpen)
        return parser.read()
    }

    private mutating func read() -> [InlineMarkdown.Piece] {
        while index < chars.count {
            if readMarkup() { continue }
            words.append(chars[index])
            index += 1
        }
        endWords()
        if isOpen { settleOpenBrackets() }
        Self.pairMarks(in: &tokens, isOpen: isOpen)
        return Self.pieces(of: tokens)
    }

    /// Reads the markup starting here; false when the character is only itself.
    private mutating func readMarkup() -> Bool {
        switch chars[index] {
        case "\\": return readFormula() || readEscape()
        case "$": return readFormula()
        case "`": return readCode()
        case "!": return readImageStart()
        case "[": return openBracket(isImage: false)
        case "]": return closeBracket()
        case "<": return readAngle()
        case "&": return readEntity()
        case "*", "_", "~": return readMark()
        default: return readBareAddress()
        }
    }

    // MARK: Tokens

    private mutating func endWords() {
        guard !words.isEmpty else { return }
        tokens.append(Token(content: .text(words)))
        words = ""
    }

    private mutating func append(_ token: Token, upTo end: Int) {
        endWords()
        tokens.append(token)
        index = end
    }

    /// What starts here isn't known yet: it and everything after it wait.
    private mutating func wait() -> Bool {
        index = chars.count
        return true
    }

    private func character(at position: Int) -> Character? {
        chars.indices.contains(position) ? chars[position] : nil
    }

    private var followsWord: Bool { character(at: index - 1)?.isWordCharacter ?? false }

    /// Text runs joined into one piece, formulas between them.
    private static func pieces(of tokens: [Token]) -> [InlineMarkdown.Piece] {
        var pieces: [InlineMarkdown.Piece] = []
        var text = AttributedString()
        for token in tokens {
            if case .formula(let latex) = token.content {
                if !text.characters.isEmpty { pieces.append(.text(text)) }
                text = AttributedString()
                pieces.append(.math(latex))
            } else {
                text += token.attributed
            }
        }
        if !text.characters.isEmpty { pieces.append(.text(text)) }
        return pieces
    }
}

// MARK: - Formulas, escapes and code

extension InlineParser {
    private mutating func readFormula() -> Bool {
        if let (latex, end) = InlineMath.formula(in: chars, at: index, isOpen: isOpen) {
            append(Token(content: .formula(latex)), upTo: end)
            return true
        }
        guard isOpen, InlineMath.mayBegin(in: chars, at: index) else { return false }
        return wait()
    }

    private mutating func readEscape() -> Bool {
        guard let next = character(at: index + 1) else { return isOpen ? wait() : false }
        guard next.isNewline || (next.isASCII && (next.isPunctuation || next.isSymbol)) else { return false }
        words.append(next)
        index += 2
        return true
    }

    private mutating func readCode() -> Bool {
        let run = runLength(at: index)
        let start = index + run
        if let end = closingTicks(run, from: start) {
            append(Token(content: .text(Self.code(chars[start..<end])), intent: .code), upTo: end + run)
            return true
        }
        guard isOpen else {
            words += String(chars[index..<start])
            index = start
            return true
        }
        var code = chars[start...]
        // Ticks at the end may be the start of its closing run.
        while code.last == "`" { code.removeLast() }
        if code.first == " " {
            code.removeFirst()
            if code.last == " " { code.removeLast() }
        }
        append(Token(content: .text(Self.onOneLine(code)), intent: .code), upTo: chars.count)
        return true
    }

    private mutating func closingTicks(_ run: Int, from start: Int) -> Int? {
        guard !unpairedTicks.contains(run) else { return nil }
        var position = start
        while let tick = chars[position...].firstIndex(of: "`") {
            let length = runLength(at: tick)
            if length == run { return tick }
            position = tick + length
        }
        unpairedTicks.insert(run)
        return nil
    }

    private func runLength(at start: Int) -> Int {
        chars[start...].prefix { $0 == chars[start] }.count
    }

    /// Code as it shows, without the one space that sets its own backticks apart from its marks.
    private static func code(_ code: ArraySlice<Character>) -> String {
        let isPadded = code.count > 2 && code.first == " " && code.last == " " && !code.allSatisfy { $0 == " " }
        return onOneLine(isPadded ? code.dropFirst().dropLast() : code)
    }

    /// A line break inside code is only where its source wrapped.
    private static func onOneLine(_ code: ArraySlice<Character>) -> String {
        String(code.map { $0.isNewline ? " " : $0 })
    }

    private mutating func readMark() -> Bool {
        let end = index + runLength(at: index)
        let mark = Mark(
            character: chars[index], count: end - index, before: character(at: index - 1), after: character(at: end))
        append(Token(content: .mark(mark)), upTo: end)
        return true
    }

    private mutating func readEntity() -> Bool {
        let name = chars[(index + 1)...].prefix(HTMLEntity.longestName).prefix { $0.isWordCharacter || $0 == "#" }
        guard character(at: name.endIndex) == ";" else {
            return isOpen && name.endIndex == chars.count ? wait() : false
        }
        guard let character = HTMLEntity.character(named: String(name)) else { return false }
        words.append(character)
        index = name.endIndex + 1
        return true
    }
}

// MARK: - Links

extension InlineParser {
    private mutating func readImageStart() -> Bool {
        guard let next = character(at: index + 1) else { return isOpen && !followsWord ? wait() : false }
        return next == "[" ? openBracket(isImage: true) : false
    }

    private mutating func openBracket(isImage: Bool) -> Bool {
        let end = index + (isImage ? 2 : 1)
        append(Token(content: .text(isImage ? "![" : "[")), upTo: end)
        brackets.append(Bracket(token: tokens.count - 1, start: end, isImage: isImage))
        return true
    }

    private mutating func closeBracket() -> Bool {
        guard let bracket = brackets.popLast() else { return false }
        guard let next = character(at: index + 1) else {
            guard isOpen else { return false }
            // Its address may follow: the bracket waits, a link's words show alone and a citation's numbers wait with it.
            brackets.append(bracket)
            return wait()
        }
        guard next == "(" else { return false }
        switch LinkAddress.read(in: chars, from: index + 2) {
        case .whole(let url, let end):
            closeLink(bracket, url: url, end: end)
            return true
        case .unfinished where isOpen:
            brackets.append(bracket)
            return wait()
        case .unfinished, .none:
            return false
        }
    }

    private mutating func closeLink(_ bracket: Bracket, url: URL?, end: Int) {
        endWords()
        var label = Array(tokens[(bracket.token + 1)...])
        Self.pairMarks(in: &label, isOpen: false)
        if !bracket.isImage {
            for position in label.indices { label[position].link = url }
            // A link holds no other link.
            brackets.removeAll { !$0.isImage }
        }
        tokens.replaceSubrange(bracket.token..., with: label)
        index = end
    }

    /// Brackets whose end hasn't come: an image or a citation waits whole, a link's words show without their bracket.
    private mutating func settleOpenBrackets() {
        let end = chars.last == "]" ? chars.count - 1 : chars.count
        if let waiting = brackets.first(where: { $0.isImage || !isLinkLabel(from: $0.start, to: end) }) {
            tokens.removeSubrange(waiting.token...)
        }
        for bracket in brackets where bracket.token < tokens.count {
            let opensInWord = character(at: bracket.start - 2)?.isWordCharacter ?? false
            guard !opensInWord else { continue }
            tokens[bracket.token].content = .text("")
        }
    }

    /// Words that may be a link's: not a citation's numbers ("[1]", "[2, 3]") or a task's box.
    private func isLinkLabel(from start: Int, to end: Int) -> Bool {
        let label = chars[start..<end]
        if label.isEmpty { return true }
        return label.count == 1 && label.first?.lowercased() == "x"
            ? false : !label.allSatisfy { $0.isNumber || $0 == "," || $0.isWhitespace }
    }

    /// `<address>` is a link; any other tag shows as written, its inside never read as Markdown.
    private mutating func readAngle() -> Bool {
        let inside = chars[(index + 1)...].prefix { $0 != ">" && $0 != "<" && !$0.isNewline }
        guard character(at: inside.endIndex) == ">" else {
            return isOpen && inside.endIndex == chars.count && LinkAddress.mayBeWeb(inside) ? wait() : false
        }
        if let url = LinkAddress.url(of: inside) {
            append(Token(content: .text(String(inside)), link: url), upTo: inside.endIndex + 1)
            return true
        }
        guard let first = inside.first, first.isLetter || first == "/" else { return false }
        words += String(chars[index...inside.endIndex])
        index = inside.endIndex + 1
        return true
    }

    private mutating func readBareAddress() -> Bool {
        guard chars[index].isWordCharacter, !followsWord,
            let address = LinkAddress.bare(in: chars, at: index), let url = LinkAddress.url(of: address)
        else { return false }
        append(Token(content: .text(String(address)), link: url), upTo: address.endIndex)
        return true
    }
}

extension InlineParser.Token {
    /// Its words with their style; a mark that paired with nothing is its own characters.
    fileprivate var attributed: AttributedString {
        let words =
            switch content {
            case .text(let words): words
            case .formula: ""
            case .mark(let mark): String(repeating: mark.character, count: mark.count)
            }
        var text = AttributedString(words)
        if !intent.isEmpty { text.inlinePresentationIntent = intent }
        if let link { text.link = link }
        return text
    }
}

extension Character {
    /// A letter or digit of a script with spaces between its words: a mark between two of these is inside a word.
    var isWordCharacter: Bool {
        guard isLetter || isNumber, let scalar = unicodeScalars.first?.value else { return false }
        return !Self.unspacedScripts.contains { $0.contains(scalar) }
    }

    /// Thai, Lao, Myanmar, Khmer, Kana and Han, written without spaces between words.
    private static let unspacedScripts: [ClosedRange<UInt32>] = [
        0x0E00...0x0EFF, 0x1000...0x109F, 0x1780...0x17FF, 0x3040...0x30FF, 0x31F0...0x31FF, 0x3400...0x4DBF,
        0x4E00...0x9FFF, 0xF900...0xFAFF, 0x20000...0x3FFFF,
    ]
}
