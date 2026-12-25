import AppKit

/// What marking text in a PDF does: a highlight in one of Preview's colours, or a line.
public enum HighlightMark: String, CaseIterable, Sendable {
    case yellow, green, blue, pink, purple, underline, strikethrough

    static let colors: [HighlightMark] = [.yellow, .green, .blue, .pink, .purple]
    static let lines: [HighlightMark] = [.underline, .strikethrough]

    var title: String {
        switch self {
        case .yellow: String(localized: "Yellow")
        case .green: String(localized: "Green")
        case .blue: String(localized: "Blue")
        case .pink: String(localized: "Pink")
        case .purple: String(localized: "Purple")
        case .underline: String(localized: "Underline")
        case .strikethrough: String(localized: "Strikethrough")
        }
    }

    /// Written into the file, so the same in light and dark.
    var color: NSColor {
        switch self {
        case .yellow: Palette.hex(0xFFE34D)
        case .green: Palette.hex(0x7CE07A)
        case .blue: Palette.hex(0x71C6FF)
        case .pink: Palette.hex(0xFF8FB8)
        case .purple: Palette.hex(0xC79BFF)
        case .underline, .strikethrough: MarkupInk.red.color
        }
    }
}

/// A colour of a drawing, a shape or a text box in a PDF.
public enum MarkupInk: String, CaseIterable, Sendable {
    case black, grey, white, red, orange, yellow, green, blue, purple

    var title: String {
        switch self {
        case .black: String(localized: "Black")
        case .grey: String(localized: "Grey")
        case .white: String(localized: "White")
        case .red: String(localized: "Red")
        case .orange: String(localized: "Orange")
        case .yellow: String(localized: "Yellow")
        case .green: String(localized: "Green")
        case .blue: String(localized: "Blue")
        case .purple: String(localized: "Purple")
        }
    }

    /// Written into the file, so the same in light and dark.
    var color: NSColor {
        switch self {
        case .black: Palette.hex(0x1D1D1F)
        case .grey: Palette.hex(0x8E8E93)
        case .white: Palette.hex(0xFFFFFF)
        case .red: Palette.hex(0xFF3B30)
        case .orange: Palette.hex(0xFF9500)
        case .yellow: Palette.hex(0xFFCC00)
        case .green: Palette.hex(0x34C759)
        case .blue: Palette.hex(0x007AFF)
        case .purple: Palette.hex(0xAF52DE)
        }
    }
}

/// The look the next mark is made in; no border or fill: none.
public struct MarkupLook: Equatable, Sendable {
    public var highlight: HighlightMark
    public var border: MarkupInk?
    public var fill: MarkupInk?
    /// Points.
    public var lineWidth: Int
    public var textSize: Int

    public init(highlight: HighlightMark, border: MarkupInk?, fill: MarkupInk?, lineWidth: Int, textSize: Int) {
        self.highlight = highlight
        self.border = border
        self.fill = fill
        self.lineWidth = lineWidth
        self.textSize = textSize
    }

    /// Preview's own.
    public static let standard = MarkupLook(highlight: .yellow, border: .red, fill: nil, lineWidth: 2, textSize: 14)

    /// The widths and sizes the menus offer.
    static let lineWidths = [1, 2, 3, 5, 8]
    static let textSizes = [11, 14, 20]

    /// What draws a line or writes words, which are never without a colour.
    var ink: NSColor { (border ?? .black).color }
}

/// Measures on a PDF's page, in its points.
enum MarkupMetrics {
    /// A note's icon, as PDFKit draws it.
    static let note = CGSize(width: 24, height: 24)
    /// A new text box's width, and the room PDFKit keeps round its words.
    static let textBoxWidth: CGFloat = 180
    static let textInset: CGFloat = 2
    /// A shape dragged smaller than this was a click.
    static let smallest: CGFloat = 6
    /// Points of a drawing closer than this are one.
    static let inkStep: CGFloat = 1.5
    /// How near a thin line a click counts as on it.
    static let reach: CGFloat = 8
    /// An arrow's head reaches this many line widths from its line.
    static let arrowRoom: CGFloat = 5
}
