import SwiftUI

/// A recording's play button as its row's glyph: play or pause, how far it has got running round it once it is loaded.
public struct PlayButton: View {
    private let playback: AudioPlayback
    /// The playback holds this row's audio.
    private let isLoaded: Bool
    private let action: () -> Void

    public init(_ playback: AudioPlayback, isLoaded: Bool, action: @escaping () -> Void) {
        self.playback = playback
        self.isLoaded = isLoaded
        self.action = action
    }

    private var isPlaying: Bool { isLoaded && playback.isPlaying }
    private var help: String { isPlaying ? String(localized: "Pause") : String(localized: "Play") }

    public var body: some View {
        Button(action: action) {
            Image(systemName: isPlaying ? "pause.fill" : "play.fill")
                .font(Typography.badge)
                .foregroundStyle(isLoaded ? Palette.accent : Palette.secondaryText)
                .contentTransition(.symbolEffect(.replace))
                .frame(width: IconSize.rowGlyph, height: IconSize.rowGlyph)
                .background {
                    if isLoaded {
                        ProgressRing(playback.position / max(playback.duration, 1), size: IconSize.rowGlyph)
                    } else {
                        Circle().fill(Palette.fill)
                    }
                }
                .contentShape(Circle().inset(by: -Spacing.xSmall))
        }
        .buttonStyle(.plain)
        .motion(Motion.quick, value: isPlaying)
        .help(help)
        .accessibilityLabel(help)
    }
}

#Preview("Play buttons") {
    HStack(spacing: Spacing.large) {
        PlayButton(AudioPlayback(), isLoaded: false) {}
        PlayButton(AudioPlayback(), isLoaded: true) {}
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
