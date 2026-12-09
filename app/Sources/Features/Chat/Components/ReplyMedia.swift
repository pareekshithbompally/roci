import Client
import QuickLook
import SwiftUI
import UI

/// A file a tool made, after its step: an image in its own shape (a click opens its page), or audio that plays in place.
struct ReplyMedia: View {
    let media: ToolResultMeta.Media
    let url: URL
    @Environment(\.openDestination) private var openDestination
    @State private var quickLook: URL?
    @State private var playback = AudioPlayback()

    var body: some View {
        content
            .frame(maxWidth: Layout.replyImageWidth, alignment: .leading)
            .contextMenu { FileMenuItems(url: url, quickLook: $quickLook) }
            .quickLookPreview($quickLook)
            .help(media.alt)
    }

    @ViewBuilder private var content: some View {
        switch media.kind {
        case .image:
            ImageTile(url: url, label: media.alt, shape: .natural)
                .onTapGesture { openDestination(.image(path: media.path)) }
                .draggable(url)
        case .audio:
            AudioClipPlayer(playback)
                .task(id: url) { await playback.load(url) }
                .accessibilityLabel(media.alt)
        }
    }
}
