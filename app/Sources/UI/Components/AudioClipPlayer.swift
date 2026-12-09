import SwiftUI

/// One clip played in place (a reply's audio, a Gallery recording): play or pause, scrubber, time left, in a quiet card.
public struct AudioClipPlayer: View {
    @Bindable private var playback: AudioPlayback

    public init(_ playback: AudioPlayback) {
        self.playback = playback
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            PlayerButton.playPause(playback)
            PlayerScrubber(playback: playback)
            RemainingTime(playback: playback)
        }
        .disabled(playback.duration == 0)
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.small)
        .background(Palette.raised, in: .rect(cornerRadius: Radius.medium))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.medium).strokeBorder(Palette.hairline, lineWidth: Spacing.pixel)
        }
    }
}

#Preview("Audio clip player", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    AudioClipPlayer(AudioPlayback())
        .frame(maxWidth: Layout.replyImageWidth)
        .padding(Spacing.large)
}
