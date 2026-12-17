import PreviewGallery
import SwiftUI

/// Every #Preview of the app's components and screens, browsable by module and file, in every state each declares.
public struct ComponentGallery: View {
    public init() {}

    public var body: some View {
        NavigationStack { PreviewGallery() }
    }
}
