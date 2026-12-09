import AppKit
import SwiftUI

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
