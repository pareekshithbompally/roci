#if os(macOS)
    import Foundation

    /// What marking up a PDF says.
    enum MarkupCopy {
        static let highlight = String(localized: "Highlight")
        static let addNote = String(localized: "Add Note")
        static let openNote = String(localized: "Open Note")
        static let editText = String(localized: "Edit Text")
        static let delete = String(localized: "Delete")
        static let note = String(localized: "Note")
        static let selectText = String(localized: "Select Text")
        static let select = String(localized: "Select")
        static let draw = String(localized: "Draw")
        static let shapes = String(localized: "Shapes")
        static let textBox = String(localized: "Text")
        static let lineWidth = String(localized: "Line Width")
        static let border = String(localized: "Border and Text Colour")
        static let fill = String(localized: "Fill Colour")
        static let textSize = String(localized: "Text Size")
        static let style = String(localized: "Style")
        static let none = String(localized: "None")
        static let done = String(localized: "Done")

        static func points(_ count: Int) -> String { String(localized: "\(count) pt") }
    }
#endif
