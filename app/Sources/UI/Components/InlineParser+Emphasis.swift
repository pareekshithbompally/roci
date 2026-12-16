import Foundation

extension InlineParser {
    /// A run of `*`, `_` or `~`, and what it may do by what stands beside it.
    struct Mark {
        let character: Character
        var count: Int
        let canOpen: Bool
        let canClose: Bool
        /// It opens for text still arriving: not inside a word ("2*3"), where it is most often only itself.
        let canStayOpen: Bool
        /// The text ends with it, so more of it may come.
        let isLast: Bool

        /// `*` is read by its spaces alone, so bold holds beside quotes and Chinese punctuation; `_` only at a word's edge.
        init(character: Character, count: Int, before: Character?, after: Character?) {
            self.character = character
            self.count = count
            let followsWord = before?.isWordCharacter ?? false
            let precedesWord = after?.isWordCharacter ?? false
            // One "~" means about, as in "~5 minutes".
            let isMark = character != "~" || count == 2
            let isWordBound = character == "_"
            canOpen = isMark && !(isWordBound && followsWord) && !(after?.isWhitespace ?? true)
            canClose = isMark && !(isWordBound && precedesWord) && !(before?.isWhitespace ?? true)
            canStayOpen = canOpen && !followsWord
            isLast = after == nil
        }

        /// How many of its characters pair at once: two for bold or strike, one for italic.
        fileprivate var pairing: Int { min(count, 2) }

        fileprivate func intent(_ count: Int) -> InlinePresentationIntent {
            if character == "~" { return .strikethrough }
            return count == 2 ? .stronglyEmphasized : .emphasized
        }

        /// CommonMark's rule of three: "**a*b**" isn't italic to the middle of its closing run.
        fileprivate func pairs(with closer: Mark) -> Bool {
            guard character == closer.character else { return false }
            guard canClose || closer.canOpen, (count + closer.count).isMultiple(of: 3) else { return true }
            return count.isMultiple(of: 3) && closer.count.isMultiple(of: 3)
        }
    }

    /// Pairs the marks, styling what stands between them; in open text a mark still waiting styles everything after it.
    static func pairMarks(in tokens: inout [Token], isOpen: Bool) {
        var openers: [(token: Int, mark: Mark)] = []
        for position in tokens.indices {
            guard case .mark(var mark) = tokens[position].content else { continue }
            if mark.canClose { close(&mark, at: position, openers: &openers, tokens: &tokens, isOpen: isOpen) }
            if isOpen, mark.isLast { mark.count = 0 }
            tokens[position].content = .mark(mark)
            if mark.count > 0, mark.canOpen { openers.append((position, mark)) }
        }
        guard isOpen else { return }
        styleToEnd(from: openers.filter { $0.mark.canStayOpen }, tokens: &tokens)
    }

    private static func close(
        _ closer: inout Mark, at position: Int, openers: inout [(token: Int, mark: Mark)], tokens: inout [Token],
        isOpen: Bool
    ) {
        while closer.count > 0, let match = openers.lastIndex(where: { [closer] in $0.mark.pairs(with: closer) }) {
            var (token, opener) = openers[match]
            // Half of a closing run so far: what it closes stays styled until the rest comes.
            if isOpen, closer.isLast, closer.count < opener.count { return }
            let count = min(opener.pairing, closer.pairing)
            style(tokens: &tokens, in: (token + 1)..<position, with: opener.intent(count))
            opener.count -= count
            closer.count -= count
            tokens[token].content = .mark(opener)
            openers.removeSubrange(match...)
            if opener.count > 0 { openers.append((token, opener)) }
        }
    }

    /// Each mark still open styles everything after it; one pass, however many there are.
    private static func styleToEnd(from openers: [(token: Int, mark: Mark)], tokens: inout [Token]) {
        guard let first = openers.first else { return }
        var waiting = openers[...]
        var intent: InlinePresentationIntent = []
        for position in first.token..<tokens.count {
            tokens[position].intent.formUnion(intent)
            guard let (token, mark) = waiting.first, token == position else { continue }
            waiting.removeFirst()
            if mark.count != 1 { intent.insert(mark.intent(2)) }
            if !mark.count.isMultiple(of: 2) { intent.insert(mark.intent(1)) }
            tokens[position].content = .text("")
        }
    }

    private static func style(tokens: inout [Token], in range: Range<Int>, with intent: InlinePresentationIntent) {
        for position in range { tokens[position].intent.insert(intent) }
    }
}
