import AppKit
import SwiftUI

extension NSImage {
    /// An SF Symbol as a native menu's line glyph: a template, which the menu tints as its text.
    static func menuSymbol(_ name: String) -> NSImage? {
        let symbol = NSImage(systemSymbolName: name, accessibilityDescription: nil)
        symbol?.isTemplate = true
        return symbol
    }
}

/// A view drawn into an image at the screen's scale, in the app's light or dark look, for native menus.
@MainActor func renderMenuImage(_ view: some View) -> Image? {
    let appearance = NSApp?.effectiveAppearance ?? NSAppearance.currentDrawing()
    let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    let renderer = ImageRenderer(content: view.environment(\.colorScheme, dark ? .dark : .light))
    renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
    var image: NSImage?
    appearance.performAsCurrentDrawingAppearance { image = renderer.nsImage }
    return image.map(Image.init(nsImage:))
}
