import AppKit

extension NSTextView {
    /// Where `range` is, a rect for each line (the system's TextKit 2 text view only).
    func lines(of range: NSRange) -> [CGRect] {
        guard let manager = textLayoutManager, let content = manager.textContentManager,
            let start = content.location(content.documentRange.location, offsetBy: range.location),
            let end = content.location(start, offsetBy: range.length),
            let words = NSTextRange(location: start, end: end)
        else { return [] }
        var lines: [CGRect] = []
        manager.enumerateTextSegments(in: words, type: .standard) { _, rect, _, _ in
            // A line's pieces, cut where their style changes, are one.
            if let last = lines.last, abs(last.minY - rect.minY) < 1 {
                lines[lines.count - 1] = last.union(rect)
            } else {
                lines.append(rect)
            }
            return true
        }
        return lines
    }
}

extension NSAttributedString {
    /// The size of the words in `width`, or on their own lines when it is unbounded; measured no further than `tallest`.
    func size(fitting width: CGFloat, tallest: CGFloat = .greatestFiniteMagnitude) -> CGSize {
        guard width > 0 else { return .zero }
        let room = CGSize(width: width.isFinite ? width : .greatestFiniteMagnitude, height: tallest)
        let used = boundingRect(with: room, options: [.usesLineFragmentOrigin, .usesFontLeading])
        return CGSize(width: width.isFinite ? width : used.width.rounded(.up), height: used.height.rounded(.up))
    }
}
