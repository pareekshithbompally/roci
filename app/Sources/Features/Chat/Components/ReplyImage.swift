import Client
import QuickLook
import SwiftUI
import UI

/// An image a tool made, after its step: in its own shape, at most `Layout.replyImageWidth` wide; a click opens it.
struct ReplyImage: View {
    let image: ToolResultMeta.GeneratedImage
    let url: URL
    @State private var quickLook: URL?

    var body: some View {
        ImageTile(url: url, label: image.alt, shape: .natural)
            .frame(maxWidth: Layout.replyImageWidth, alignment: .leading)
            .onTapGesture { quickLook = url }
            .draggable(url)
            .contextMenu { FileMenuItems(url: url, quickLook: $quickLook) }
            .quickLookPreview($quickLook)
            .help(image.alt)
    }
}
