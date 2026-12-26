#if os(iOS)
    import SwiftUI
    import UIKit

    extension Image {
        /// An SF Symbol as a menu's glyph: iOS draws it as its text.
        static func menuSymbol(_ name: String) -> Image { Image(systemName: name) }
    }

    /// A view drawn into an image at the screen's scale, in the app's light or dark look, for native menus.
    @MainActor func renderMenuImage(_ view: some View) -> Image? {
        let isDark = UITraitCollection.current.userInterfaceStyle == .dark
        let renderer = ImageRenderer(content: view.environment(\.colorScheme, isDark ? .dark : .light))
        renderer.scale = screenScale
        return renderer.uiImage.map { Image(uiImage: $0.withRenderingMode(.alwaysOriginal)) }
    }
#endif
