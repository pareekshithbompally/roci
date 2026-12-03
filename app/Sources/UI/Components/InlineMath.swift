/// Splits a line into text and inline formulas: `\(…\)`, or `$…$` by pandoc's rule (no space inside either `$`, the
/// closing one not followed by a digit), so prices like "$5 and $10" stay text.
enum InlineMath {
    enum Piece: Equatable {
        case text(String)
        case math(String)
    }

    static func split(_ line: String) -> [Piece] {
        var pieces: [Piece] = []
        var text = ""
        var index = line.startIndex
        while index < line.endIndex {
            if let (formula, end) = formula(in: line, at: index) {
                if !text.isEmpty { pieces.append(.text(text)) }
                text = ""
                pieces.append(.math(formula))
                index = end
            } else {
                text.append(line[index])
                index = line.index(after: index)
            }
        }
        if !text.isEmpty { pieces.append(.text(text)) }
        return pieces
    }

    private static func formula(in line: String, at start: String.Index) -> (String, String.Index)? {
        let rest = line[start...]
        if rest.hasPrefix("\\("), let close = rest.range(of: "\\)") {
            let body = rest[rest.index(start, offsetBy: 2)..<close.lowerBound]
            return body.isEmpty ? nil : (String(body), close.upperBound)
        }
        guard rest.first == "$", !rest.hasPrefix("$$"),
            start == line.startIndex || line[line.index(before: start)] != "\\"
        else { return nil }
        let open = line.index(after: start)
        guard open < line.endIndex, !line[open].isWhitespace else { return nil }
        var index = open
        while index < line.endIndex {
            if line[index] == "$", line[line.index(before: index)] != "\\" {
                let after = line.index(after: index)
                guard !line[line.index(before: index)].isWhitespace,
                    after == line.endIndex || !line[after].isNumber
                else { return nil }
                return (String(line[open..<index]), after)
            }
            index = line.index(after: index)
        }
        return nil
    }
}
