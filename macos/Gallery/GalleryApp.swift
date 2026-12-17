import Gallery
import SwiftUI

/// The component gallery as an app of its own.
@main
struct GalleryApp: App {
    var body: some Scene {
        WindowGroup("Component Gallery") {
            ComponentGallery()
        }
    }
}
