import SwiftUI

/// A logo's own colour, for what it marks: the mean of its saturated pixels, read once per logo.
public enum LogoTint {
    /// The size the logo is sampled at.
    static let samplePx = 24
    /// A pixel counts as coloured from this saturation and brightness …
    static let minSaturation = 0.3
    static let minBrightness = 0.2
    /// … and the logo is coloured when this share of its opaque pixels is.
    static let minShare = 0.08

    /// How strongly the tint shows: the strip from its leading edge to its trailing one, in light and dark.
    public static let washFrom = (light: 0.55, dark: 0.6)
    public static let washTo = (light: 0.18, dark: 0.22)
    /// A model badge's wash, mixed into its neutral pill: lighter than a card's, as the old app's `badge-tint`.
    public static let badgeFrom = (light: 0.28, dark: 0.34)
    public static let badgeTo = (light: 0.08, dark: 0.10)

    /// `tint` fading from its leading edge to its trailing one, at `from` and `to` for the scheme.
    public static func wash(
        _ tint: Color, from: (light: Double, dark: Double), to: (light: Double, dark: Double), dark: Bool
    ) -> LinearGradient {
        LinearGradient(
            colors: [tint.opacity(dark ? from.dark : from.light), tint.opacity(dark ? to.dark : to.light)],
            startPoint: .leading, endPoint: .trailing)
    }

    @MainActor private static var cache: [String: Color?] = [:]

    /// The tint of the logo tile `name` (`Art.logo`); nil for a mono one.
    @MainActor public static func of(logo name: String) -> Color? {
        if let known = cache[name] { return known }
        let tint = picture(name).flatMap(read)
        cache[name] = tint
        return tint
    }

    private static func picture(_ name: String) -> CGImage? {
        #if os(macOS)
            Bundle.module.image(forResource: "Logos/\(name)")?.cgImage(forProposedRect: nil, context: nil, hints: nil)
        #else
            UIImage(named: "Logos/\(name)", in: .module, with: nil)?.cgImage
        #endif
    }

    private static func read(_ image: CGImage) -> Color? {
        let size = samplePx
        var data = [UInt8](repeating: 0, count: size * size * 4)
        let isDrawn = data.withUnsafeMutableBytes { bytes in
            guard
                let context = CGContext(
                    data: bytes.baseAddress, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.interpolationQuality = .high
            context.draw(image, in: CGRect(x: 0, y: 0, width: size, height: size))
            return true
        }
        guard isDrawn else { return nil }
        var sum = (r: 0.0, g: 0.0, b: 0.0)
        var coloured = 0
        var opaque = 0
        for i in stride(from: 0, to: size * size * 4, by: 4) where data[i + 3] >= 128 {
            opaque += 1
            let (r, g, b) = (Double(data[i]), Double(data[i + 1]), Double(data[i + 2]))
            let high = max(r, g, b)
            let low = min(r, g, b)
            guard high / 255 >= minBrightness, high > 0, (high - low) / high >= minSaturation else { continue }
            sum = (sum.r + r, sum.g + g, sum.b + b)
            coloured += 1
        }
        guard opaque > 0, Double(coloured) / Double(opaque) >= minShare else { return nil }
        let n = Double(coloured) * 255
        return Color(red: sum.r / n, green: sum.g / n, blue: sum.b / n)
    }
}

extension View {
    /// A surface washed in `tint`, strongest at its leading edge; the copper AI gradient when there is none.
    public func tintWash(_ tint: Color?) -> some View {
        modifier(TintWash(tint: tint))
    }
}

private struct TintWash: ViewModifier {
    let tint: Color?
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content.background {
            if let tint {
                LogoTint.wash(tint, from: LogoTint.washFrom, to: LogoTint.washTo, dark: scheme == .dark)
            } else {
                LinearGradient(
                    colors: [Palette.glowWash, Palette.glowCore, Palette.glowCompanion], startPoint: .leading,
                    endPoint: .trailing)
            }
        }
    }
}
