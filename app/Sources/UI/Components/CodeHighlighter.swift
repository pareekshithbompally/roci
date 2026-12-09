import AppKit
import MarkdownEngineCodeBlocks
import SwiftUI

/// Colours code by its language with highlight.js (the Markdown engine's bridge) in the Palette's syntax colours.
enum CodeHighlighter {
    /// Markdown pages' highlighter: it follows the appearance itself.
    static let pages = HighlightJSBridge(
        lightTheme: theme(dark: false), darkTheme: theme(dark: true), lightBackground: Palette.appKitCodeGround,
        darkBackground: Palette.appKitCodeGround)
    /// Chat code blocks' highlighters, one per appearance, so a block colours off the main thread for its own scheme.
    private static let light = HighlightJSBridge(lightTheme: theme(dark: false), autoSwitchAppearance: false)
    private static let dark = HighlightJSBridge(lightTheme: theme(dark: true), autoSwitchAppearance: false)

    /// `code` coloured for one appearance, or nil when it has no language highlight.js knows.
    @concurrent static func colored(_ code: String, language: String?, dark isDark: Bool) async -> AttributedString? {
        guard let language, !language.isEmpty,
            let text = (isDark ? dark : light).highlight(code: code, language: language)
        else { return nil }
        var colored = AttributedString(text.string)
        text.enumerateAttribute(.foregroundColor, in: NSRange(location: 0, length: text.length)) { value, range, _ in
            guard let color = value as? NSColor, let span = Range(range, in: colored) else { return }
            colored[span].foregroundColor = Palette.syntax(color)
        }
        return colored
    }

    /// highlight.js's scopes in the Palette's colours; code in no scope takes the text colour of the view it's in.
    private static func theme(dark: Bool) -> CodeHighlightTheme {
        let scopes: [(names: [String], kind: Palette.SyntaxKind)] = [
            (["keyword", "selector-tag", "literal", "built_in"], .keyword),
            (["string", "regexp", "symbol", "template-tag", "addition"], .string),
            (["comment", "quote", "deletion", "meta"], .comment),
            (["number", "variable.constant", "attr", "attribute", "property"], .number),
            (["type", "title.class", "selector-class"], .type),
            (["title", "title.function", "section", "name"], .function),
        ]
        var colors: [String: NSColor] = [:]
        for scope in scopes {
            for name in scope.names { colors[name] = Palette.syntaxColor(scope.kind, dark: dark) }
        }
        return CodeHighlightTheme(
            foreground: Palette.appKitText, background: Palette.appKitCodeGround, colors: colors)
    }
}
