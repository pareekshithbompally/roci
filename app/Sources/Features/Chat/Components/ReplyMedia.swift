import Client
import QuickLook
import SwiftUI
import UI

/// A file a tool made, after its step: an image (a click opens its page), a recording's card, or an artifact's card,
/// which shows it in the side pane, or as a page where there is no room for one.
struct ReplyMedia: View {
    let media: ToolResultMeta.Media
    let url: URL
    /// Reads the recording at this path, with its words, as its card appears.
    let readRecording: () async -> GalleryItem?
    /// The artifact at this path as it is now: its card's title; nil until read.
    let artifact: Artifact?
    /// Reads the artifact at this path, as its card appears.
    let loadArtifact: () async -> Void
    /// Makes the artifact at this path the one the pane shows.
    let selectArtifact: () async -> Void
    @Environment(\.sidePane) private var sidePane
    @Environment(\.widthClass) private var widthClass
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if media.removed {
            ContextChip(removedLabel, systemImage: "nosign")
        } else {
            switch media.kind {
            case .image:
                ImageTile(url: url, label: media.alt, shape: .natural)
                    .onTapGesture { openDestination(.image(path: media.path)) }
                    .draggable(url)
                    .frame(maxWidth: Layout.replyImageWidth, alignment: .leading)
                    .modifier(FileMenu(url: url))
                    .help(media.alt)
            case .audio:
                ReplyRecording(url: url, read: readRecording)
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
}

/// Audio a tool made: its player over its words, once they are read. It has a view of its own so only audio has a player.
private struct ReplyRecording: View {
    let url: URL
    let read: () async -> GalleryItem?
    @Environment(\.bringFile) private var bringFile
    @State private var playback = AudioPlayback()
    @State private var track: SpokenTrack?

    var body: some View {
        ContentCard { RecordingPlayer(playback, track: track, in: .reply) }
            .frame(maxWidth: Layout.recordingCardWidth, alignment: .leading)
            .modifier(FileMenu(url: url, text: track?.text))
            .task(id: url) {
                track = await read()?.track
                await bringFile(url)
                await playback.load(url, beats: track?.beats ?? [])
            }
    }
}

/// A file's menu: its words to copy when it has any, what a file does, and Quick Look.
private struct FileMenu: ViewModifier {
    let url: URL
    var text: String?
    @State private var quickLook: URL?

    func body(content: Content) -> some View {
        content
            .contextMenu {
                if let text { CopyButton(text, title: GalleryCopy.copyText) }
                FileMenuItems(url: url, quickLook: $quickLook)
            }
            .quickLookPreview($quickLook)
    }
}
