/// What marking text in a PDF does: a highlight in one of its colours, or a line.
public enum TextMark: String, Sendable, CaseIterable {
    case yellow, green, blue, pink, purple, underline, strikethrough
}

/// A colour of a drawing, a shape or a text box in a PDF.
public enum InkColor: String, Sendable, CaseIterable {
    case black, grey, white, red, orange, yellow, green, blue, purple
}

/// The style a PDF was last marked up in; no border or fill: none.
public struct MarkupStyle: Sendable, Equatable {
    public var textMark: TextMark
    public var border: InkColor?
    public var fill: InkColor?
    /// Points.
    public var lineWidth: Int
    public var textSize: Int

    public init(textMark: TextMark, border: InkColor?, fill: InkColor?, lineWidth: Int, textSize: Int) {
        self.textMark = textMark
        self.border = border
        self.fill = fill
        self.lineWidth = lineWidth
        self.textSize = textSize
    }
}
