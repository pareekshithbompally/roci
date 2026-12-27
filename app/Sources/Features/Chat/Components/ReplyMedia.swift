import Client
import QuickLook
import SwiftUI
import UI

/// A file a tool made, after its step: an image (a click opens its page), audio that plays, or an artifact's card,
/// which shows it in the side pane, or as a page where there is no room for one.
struct ReplyMedia: View {
    let media: ToolResultMeta.Media
    let url: URL
    /// The artifact at this path as it is now: its card's title; nil until read.
    let artifact: Artifact?
    /// Reads the artifact at this path, as its card appears.
    let loadArtifact: () async -> Void
    /// Makes the artifact at this path the one the pane shows.
    let selectArtifact: () async -> Void
    @Environment(\.sidePane) private var sidePane
    @Environment(\.widthClass) private var widthClass
    @Environment(\.openDestination) private var openDestination
    @Environment(\.bringFile) private var bringFile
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
                        .task(id: url) {
                            await bringFile(url)
                            await playback.load(url)
                        }
                        .accessibilityLabel(media.alt)
                }
            case .artifact:
                ActionCard(
                    artifact?.title ?? media.alt, glyph: .symbol(ArtifactCopy.symbol),
                    facts: Text(ArtifactCopy.kindLabel), onOpen: openArtifact
                )
                .task(id: media.path) { await loadArtifact() }
            }
        }
    }

    private var removedLabel: String {
        switch media.kind {
        case .image: String(localized: "Image removed")
        case .audio: String(localized: "Audio removed")
        case .artifact: ArtifactCopy.removed
        }
    }

    /// Beside a chat with room for it or its pane already open, the pane; else (a narrow window, a chat that is
    /// itself in the pane) a page.
    private func openArtifact() {
        guard let sidePane, sidePane.offered.contains(.artifacts),
            sidePane.shown == .artifacts || widthClass == .regular
        else {
            return openDestination(.artifact(path: media.path))
        }
        Task {
            await selectArtifact()
            sidePane.show(.artifacts)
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
