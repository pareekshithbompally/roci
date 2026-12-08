import SwiftUI

/// How a file is marked by its type (`FileTypeIcon`, legacy `fileTypes.config.ts`): the word on its band and the band's
/// colour by extension, and the icon's drawing values.
public enum FileType {
    public enum Tone: Sendable {
        case pdf, markdown, text, csv, json

        public var color: Color {
            switch self {
            case .pdf: Palette.filePDF
            case .markdown: Palette.fileMarkdown
            case .text: Palette.fileText
            case .csv: Palette.fileCSV
            case .json: Palette.fileJSON
            }
        }
    }

    /// An icon's size: rows, a document's header, an empty place.
    public enum Size: Sendable {
        case small, medium, large

        public var frame: CGSize {
            switch self {
            case .small: CGSize(width: 16, height: 20)
            case .medium: CGSize(width: 28, height: 36)
            case .large: CGSize(width: 56, height: 64)
            }
        }
    }

    private static let known: [String: (label: String, tone: Tone)] = [
        "pdf": ("PDF", .pdf), "md": ("MD", .markdown), "markdown": ("MD", .markdown), "txt": ("TXT", .text),
        "csv": ("CSV", .csv), "json": ("JSON", .json),
    ]
    /// The band of a file of an unknown kind, and the longest extension it spells out.
    private static let otherTone = Tone.text
    private static let labelChars = 4

    /// The band's word and tone for the file `name` ("Q3 plan.PDF" → "PDF", red); an unknown extension spells itself.
    public static func of(name: String) -> (label: String, tone: Tone) {
        let dot = name.lastIndex(of: ".")
        let ext = dot.map { $0 > name.startIndex ? name[name.index(after: $0)...].lowercased() : "" } ?? ""
        return known[ext] ?? (String(ext.prefix(labelChars)).uppercased(), otherTone)
    }

    // MARK: Drawing, in the icon's 28 × 34 space

    public static let canvas = CGSize(width: 28, height: 34)
    /// The page's outline: inset, the fold's start, the fold's depth, corner radius.
    public static let inset: CGFloat = 1
    public static let edgeInset: CGFloat = 0.5
    public static let foldStart: CGFloat = 19
    public static let foldDepth: CGFloat = 9
    public static let pageCorner: CGFloat = 2
    public static let line: CGFloat = 1
    /// The band: its top, height and corner; the word's centre.
    public static let bandTop: CGFloat = 17
    public static let bandHeight: CGFloat = 10
    public static let labelCentre = CGPoint(x: 14, y: 22.2)

    /// The band's word: 7 high, 6 for a four-letter one.
    public static func labelFont(_ label: String) -> Font {
        .system(size: label.count > 3 ? 6 : 7, weight: .bold)
    }
}
