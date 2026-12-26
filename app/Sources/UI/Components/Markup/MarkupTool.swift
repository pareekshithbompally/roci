#if os(macOS)
    /// What a click or a drag on a PDF's page does.
    public enum MarkupTool: Hashable, Sendable {
        /// Selects words, as reading does.
        case text
        /// Selects, moves and resizes marks.
        case select
        case draw
        case shape(MarkupShape)
        case textBox
        case note
    }

    /// A shape dragged out on the page.
    public enum MarkupShape: String, CaseIterable, Sendable {
        case rectangle, oval, line, arrow

        var title: String {
            switch self {
            case .rectangle: String(localized: "Rectangle")
            case .oval: String(localized: "Oval")
            case .line: String(localized: "Line")
            case .arrow: String(localized: "Arrow")
            }
        }

        var symbol: String {
            switch self {
            case .rectangle: "rectangle"
            case .oval: "oval"
            case .line: "line.diagonal"
            case .arrow: "line.diagonal.arrow"
            }
        }
    }
#endif
