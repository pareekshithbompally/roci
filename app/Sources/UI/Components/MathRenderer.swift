import AppKit
import SwiftMath

/// LaTeX drawn to images with SwiftMath, natively and on this Mac (docs/adr/0024). Images are cached by formula, size,
/// mode and appearance; nil when the formula doesn't parse (the caller shows its source).
@MainActor
enum MathRenderer {
    private static let cache = NSCache<NSString, NSImage>()
    private static var descents: [String: CGFloat] = [:]
    private static var failed: Set<String> = []

    /// How far an inline formula reaches below the baseline (0 before it is drawn).
    static func descent(latex: String, fontSize: CGFloat, dark: Bool) -> CGFloat {
        descents["i|\(fontSize)|\(dark)|\(latex)"] ?? 0
    }

    /// `inline` sets the formula in text style, to sit in a line; otherwise display style.
    static func image(latex: String, fontSize: CGFloat, inline: Bool, dark: Bool) -> NSImage? {
        let key = "\(inline ? "i" : "d")|\(fontSize)|\(dark)|\(latex)"
        if failed.contains(key) { return nil }
        if let cached = cache.object(forKey: key as NSString) { return cached }
        var color = NSColor.labelColor
        NSAppearance(named: dark ? .darkAqua : .aqua)?.performAsCurrentDrawingAppearance {
            color = NSColor(cgColor: NSColor.labelColor.cgColor) ?? .labelColor
        }
        var math = MathImage(
            latex: latex, fontSize: fontSize, textColor: color, labelMode: inline ? .text : .display,
            textAlignment: .left)
        let (error, image, layout) = math.asImage()
        guard error == nil, let image else {
            failed.insert(key)
            return nil
        }
        cache.setObject(image, forKey: key as NSString)
        descents[key] = layout?.descent ?? 0
        return image
    }
}
