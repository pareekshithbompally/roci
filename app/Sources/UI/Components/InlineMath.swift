/// A formula in a line: `\(…\)`, or `$…$` by pandoc's rule (no space inside, no digit after), so "$5 and $10" stays text.
enum InlineMath {
    /// The formula starting at `start` and where it ends; nil when none does, or a price range still arriving ("$20–$").
    static func formula(in chars: [Character], at start: Int, isOpen: Bool) -> (latex: String, end: Int)? {
        let open = start + 1
        guard open < chars.count else { return nil }
        if chars[start] == "\\" { return chars[open] == "(" ? parenthesized(in: chars, from: open + 1) : nil }
        guard chars[start] == "$", chars[open] != "$", !chars[open].isWhitespace,
            let close = closingDollar(in: chars, from: open), !chars[close - 1].isWhitespace,
            close + 1 == chars.count ? !(isOpen && chars[open].isNumber) : !chars[close + 1].isNumber
        else { return nil }
        return (String(chars[open..<close]), close + 1)
    }

    /// Whether unfinished text from `start` may still become a formula: it waits rather than show its source.
    static func mayBegin(in chars: [Character], at start: Int) -> Bool {
        let open = start + 1
        guard open < chars.count else { return true }
        if chars[start] == "\\" { return chars[open] == "(" }
        guard chars[open] != "$", !chars[open].isWhitespace, !chars[open].isNumber,
            start == 0 || chars[start - 1] != "$", closingDollar(in: chars, from: open) == nil
        else { return false }
        // Decided by its first word, so words after "$HOME" never hide again.
        let word = chars[open...].prefix { !$0.isWhitespace }
        return word.endIndex == chars.count || word.contains { "\\^{".contains($0) }
    }

    private static func parenthesized(in chars: [Character], from start: Int) -> (latex: String, end: Int)? {
        var index = start
        while let slash = chars[index...].firstIndex(of: "\\"), slash + 1 < chars.count {
            if chars[slash + 1] == ")" { return slash == start ? nil : (String(chars[start..<slash]), slash + 2) }
            index = slash + 1
        }
        return nil
    }

    private static func closingDollar(in chars: [Character], from start: Int) -> Int? {
        chars[start...].indices.first { chars[$0] == "$" && chars[$0 - 1] != "\\" }
    }
}
