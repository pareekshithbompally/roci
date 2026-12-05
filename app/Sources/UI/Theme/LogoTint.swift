import AppKit
import SwiftUI

/// A logo's own colour, for what it marks (a model's card strip, a model badge): the mean of its saturated pixels, read
/// once per logo, as the old app's `useLogoTint` read it. None for a mono logo (it takes the copper AI gradient).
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

    @MainActor private static var cache: [String: Color?] = [:]

    /// The tint of the logo tile `name` (`Art.logo`); nil for a mono one.
    @MainActor public static func of(logo name: String) -> Color? {
        if let known = cache[name] { return known }
        let tint = Bundle.module.image(forResource: "Logos/\(name)").flatMap(read)
        cache[name] = tint
        return tint
    }

    private static func read(_ image: NSImage) -> Color? {
        let size = samplePx
        guard
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: size * 4,
                bitsPerPixel: 32),
            let context = NSGraphicsContext(bitmapImageRep: bitmap)
        else { return nil }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        image.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
        NSGraphicsContext.restoreGraphicsState()
        guard let data = bitmap.bitmapData else { return nil }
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
    /// A surface washed in `tint`, strongest at its leading edge (the old app's tinted badge); the copper AI gradient
    /// when there is none.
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
                let dark = scheme == .dark
                LinearGradient(
                    colors: [
                        tint.opacity(dark ? LogoTint.washFrom.dark : LogoTint.washFrom.light),
                        tint.opacity(dark ? LogoTint.washTo.dark : LogoTint.washTo.light),
                    ], startPoint: .leading, endPoint: .trailing)
            } else {
                LinearGradient(
                    colors: [Palette.glowWash, Palette.glowCore, Palette.glowCompanion], startPoint: .leading,
                    endPoint: .trailing)
            }
        }
    }
}
