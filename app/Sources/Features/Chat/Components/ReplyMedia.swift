import Client
import QuickLook
import SwiftUI
import UI

/// A file a tool made, after its step: an image (a click opens its page), audio that plays, or an artifact's card.
struct ReplyMedia: View {
    let media: ToolResultMeta.Media
    let url: URL
    /// The artifact at this path as it is now: its card's title; nil until read.
    let artifact: Artifact?
    /// Reads the artifact at this path, as its card appears.
    let loadArtifact: () async -> Void
    @Environment(\.openDestination) private var openDestination
    @State private var quickLook: URL?
    @State private var playback = AudioPlayback()

    var body: some View {
        if media.removed {
            ContextChip(removedLabel, systemImage: "nosign")
        } else {
            switch media.kind {
            case .image:
                file {
                    ImageTile(url: url, label: media.alt, shape: .natural)
                        .onTapGesture { openDestination(.image(path: media.path)) }
                        .draggable(url)
                }
            case .audio:
                file {
                    AudioClipPlayer(playback)
                        .task(id: url) { await playback.load(url) }
                        .accessibilityLabel(media.alt)
                }
            case .artifact:
                ActionCard(artifact?.title ?? media.alt, glyph: .symbol("macwindow"), facts: Text("Interactive page"))
                    .task(id: media.path) { await loadArtifact() }
            }
        }
    }

    private var removedLabel: String {
        switch media.kind {
        case .image: String(localized: "Image removed")
        case .audio: String(localized: "Audio removed")
        case .artifact: String(localized: "Artifact removed")
        }
    }

    /// An image or audio, with the file menu, Quick Look and its words on hover.
    private func file(@ViewBuilder _ content: () -> some View) -> some View {
        content()
            .frame(maxWidth: Layout.replyImageWidth, alignment: .leading)
            .contextMenu { FileMenuItems(url: url, quickLook: $quickLook) }
            .quickLookPreview($quickLook)
            .help(media.alt)
    }
}
