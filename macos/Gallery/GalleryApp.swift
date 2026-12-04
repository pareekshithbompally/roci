import Gallery
import SwiftUI

/// The component gallery as an app of its own (docs/adr/0025): every component and screen in every state its previews
/// declare, for review without Xcode. Built by scripts/open-gallery.sh; never shipped.
@main
struct GalleryApp: App {
    var body: some Scene {
        WindowGroup("Component Gallery") {
            ComponentGallery()
        }
    }
}
