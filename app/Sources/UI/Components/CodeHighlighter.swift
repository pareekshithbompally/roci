import AppKit
import HighlightSwift
import Synchronization

/// Colours code by its language with highlight.js (HighlightSwift), in the Palette's syntax colours for one appearance.
/// Code with no language, or one highlight.js doesn't know, gets none: it shows plain.
enum CodeHighlighter {
    private static let highlight = Highlight()
    /// Code already coloured, so a block scrolled back into view isn't coloured again; cleared when it grows past
    /// `cacheLimit` entries.
    private static let cache = Mutex<[Key: AttributedString]>([:])
    private static let cacheLimit = 200

    private struct Key: Hashable {
        let code: String
        let language: String
        let dark: Bool
    }

    /// `code` coloured, or nil when it can't be.
    static func colored(_ code: String, language: String?, dark: Bool) async -> AttributedString? {
        guard let language, !language.isEmpty else { return nil }
        let key = Key(code: code, language: language, dark: dark)
        if let cached = cache.withLock({ $0[key] }) { return cached }
        let colors = HighlightColors.custom(css: css(dark: dark))
        guard let result = try? await highlight.request(code, mode: .languageAlias(language), colors: colors),
            !result.isUndefined
        else { return nil }
        cache.withLock { cache in
            if cache.count >= cacheLimit { cache.removeAll() }
            cache[key] = result.attributedText
        }
        return result.attributedText
    }

    /// highlight.js's classes in the Palette's colours; text in no class takes the text colour.
    private static func css(dark: Bool) -> String {
        let color = { (kind: Palette.SyntaxKind) in hex(Palette.syntaxColor(kind, dark: dark)) }
        let classes: [(selectors: String, kind: Palette.SyntaxKind)] = [
            (".hljs-keyword, .hljs-selector-tag, .hljs-literal, .hljs-built_in, .hljs-meta .hljs-keyword", .keyword),
            (".hljs-string, .hljs-regexp, .hljs-symbol, .hljs-template-tag, .hljs-addition", .string),
            (".hljs-comment, .hljs-quote, .hljs-deletion, .hljs-meta", .comment),
            (".hljs-number, .hljs-variable.constant_, .hljs-attr, .hljs-attribute, .hljs-property", .number),
            (".hljs-type, .hljs-title.class_, .hljs-title.class_.inherited__, .hljs-selector-class", .type),
            (".hljs-title, .hljs-title.function_, .hljs-section, .hljs-name", .function),
        ]
        let rules = classes.map { "\($0.selectors) { color: \(color($0.kind)); }" }
        return ([".hljs { color: \(hex(Palette.textColor(dark: dark))); }"] + rules).joined(separator: "\n")
    }

    /// A colour as CSS hex.
    private static func hex(_ color: NSColor) -> String {
        let rgb = color.usingColorSpace(.sRGB) ?? color
        let byte = { (value: CGFloat) in Int((value * 255).rounded()) }
        return String(
            format: "#%02X%02X%02X", byte(rgb.redComponent), byte(rgb.greenComponent), byte(rgb.blueComponent))
    }
}
