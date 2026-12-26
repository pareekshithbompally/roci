#if os(macOS)
    import AppKit
    import MarkdownEngineCodeBlocks
    import SwiftUI

    /// Colours code by its language with highlight.js (the Markdown engine's bridge), in the Palette's syntax roles.
    enum CodeHighlighter {
        /// The one highlighter, for chat code blocks and Markdown pages: its colours follow the appearance themselves.
        static let shared = HighlightJSBridge(
            lightTheme: theme, autoSwitchAppearance: false, lightBackground: Palette.appKitRaised)

        /// Code already coloured, so a block made again is coloured from its first frame.
        nonisolated(unsafe) private static let cache = NSCache<NSString, Colored>()

        private final class Colored {
            let text: AttributedString
            init(_ text: AttributedString) { self.text = text }
        }

        /// `code`'s colours if it was coloured before.
        static func cached(_ code: String, language: String?) -> AttributedString? {
            cache.object(forKey: key(code, language))?.text
        }

        private static func key(_ code: String, _ language: String?) -> NSString {
            "\(language ?? "")\n\(code)" as NSString
        }

        /// `code` coloured, or nil without a language; a language highlight.js doesn't know is guessed, as on pages.
        @concurrent static func colored(_ code: String, language: String?) async -> AttributedString? {
            if let hit = cached(code, language: language) { return hit }
            guard let language, !language.isEmpty, let text = shared.highlight(code: code, language: language) else {
                return nil
            }
            var colored = AttributedString(text.string)
            text.enumerateAttribute(.foregroundColor, in: NSRange(location: 0, length: text.length)) {
                value, range, _ in
                guard let drawn = value as? NSColor, let span = Range(range, in: colored),
                    let kind = Palette.SyntaxKind.allCases.first(where: { Palette.appKitSyntax($0) === drawn })
                else { return }
                colored[span].foregroundColor = Palette.syntax(kind)
            }
            cache.setObject(Colored(colored), forKey: key(code, language))
            return colored
        }

        /// highlight.js's scopes in the Palette's syntax roles; calls, members and the rest stay in the text colour.
        private static var theme: CodeHighlightTheme {
            let scopes: [(names: [String], kind: Palette.SyntaxKind)] = [
                (["keyword", "selector-tag", "literal", "built_in"], .keyword),
                (["string", "regexp", "symbol", "template-tag", "addition"], .string),
                (["comment", "quote", "deletion", "meta"], .comment),
                (["number", "variable.constant", "attr", "attribute"], .number),
                (["type", "title.class", "selector-class"], .type),
                (["title", "title.function", "section", "name"], .function),
            ]
            var colors = ["title.function.invoke": Palette.appKitText, "property": Palette.appKitText]
            for scope in scopes {
                for name in scope.names { colors[name] = Palette.appKitSyntax(scope.kind) }
            }
            return CodeHighlightTheme(foreground: Palette.appKitText, background: Palette.appKitRaised, colors: colors)
        }
    }
#endif
