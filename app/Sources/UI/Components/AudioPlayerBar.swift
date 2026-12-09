import SwiftUI

/// The page's player, as Voice Memos: ±15 s, play or pause, scrubber, elapsed and remaining, speed; centred in the column.
public struct AudioPlayerBar: View {
    private let playback: AudioPlayback

    public init(_ playback: AudioPlayback) {
        self.playback = playback
    }

    public var body: some View {
        AudioPlayerControls(playback)
            .pageColumn()
            .padding(.vertical, Spacing.medium)
            .background(Palette.raised)
            .overlay(alignment: .top) { Divider() }
    }
}

#Preview("Audio player bar", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack {
        Spacer()
        AudioPlayerBar(AudioPlayback())
    }
    .background(Palette.page)
}
