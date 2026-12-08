import AppKit
import SwiftUI

/// A view drawn into an image at the screen's scale, for native menus, which draw images, not views.
@MainActor func renderMenuImage(_ view: some View) -> Image? {
    let renderer = ImageRenderer(content: view)
    renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
    return renderer.nsImage.map(Image.init(nsImage:))
}
