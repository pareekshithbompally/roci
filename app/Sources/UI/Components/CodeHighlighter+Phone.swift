#if os(iOS)
    import SwiftUI

    /// Code's colours on the iPhone: none yet, so every block shows in the text colour. The highlighter the Mac uses comes
    /// with its Markdown engine, which is AppKit's.
    enum CodeHighlighter {
        static func cached(_ code: String, language: String?) -> AttributedString? { nil }
        static func colored(_ code: String, language: String?) async -> AttributedString? { nil }
    }
#endif
