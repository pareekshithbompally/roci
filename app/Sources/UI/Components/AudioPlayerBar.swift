import SwiftUI

/// The page's player, as Voice Memos: ±15 s, play or pause, scrubber, elapsed and remaining, speed; centred in the column.
public struct AudioPlayerBar: View {
    @Bindable private var playback: AudioPlayback

    public init(_ playback: AudioPlayback) {
        self.playback = playback
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            PlayerButton("gobackward.15", String(localized: "Back 15 Seconds")) {
                playback.skip(by: -AudioPlayback.skip)
            }
            PlayerButton.playPause(playback)
            PlayerButton("goforward.15", String(localized: "Forward 15 Seconds")) {
                playback.skip(by: AudioPlayback.skip)
            }
            Text(ClockText.format(playback.position)).modifier(TimeLabel())
            Slider(
                value: Binding(get: { playback.position }, set: { playback.seek(to: $0) }),
                in: 0...max(playback.duration, 1)
            )
            .controlSize(.small)
            .accessibilityLabel(Text("Position"))
            Text("−" + ClockText.format(playback.duration - playback.position)).modifier(TimeLabel())
            Picker(selection: $playback.rate) {
                ForEach(AudioPlayback.rates, id: \.self) { rate in
                    Text(rate.formatted() + "×").tag(rate)
                }
            } label: {
                Text("Speed")
            }
            .labelsHidden()
            .pickerStyle(.menu)
            .fixedSize()
            .help(String(localized: "Playback Speed"))
        }
        .disabled(playback.duration == 0)
        .pageColumn()
        .padding(.vertical, Spacing.medium)
        .background(Palette.raised)
        .overlay(alignment: .top) { Divider() }
    }

}

/// A player's button (skip, play or pause): a symbol in the row glyph's width, borderless, named for VoiceOver.
struct PlayerButton: View {
    private let systemImage: String
    private let label: String
    private let action: () -> Void

    init(_ systemImage: String, _ label: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.label = label
        self.action = action
    }

    /// Play, or Pause while it plays.
    static func playPause(_ playback: AudioPlayback) -> PlayerButton {
        PlayerButton(
            playback.isPlaying ? "pause.fill" : "play.fill",
            playback.isPlaying ? String(localized: "Pause") : String(localized: "Play"), action: playback.toggle)
    }

    var body: some View {
        Button(action: action) {
            Image(systemName: systemImage).font(Typography.prose).frame(width: IconSize.rowGlyph)
        }
        .buttonStyle(.borderless)
        .help(label)
        .accessibilityLabel(Text(label))
    }
}

/// An elapsed or remaining time beside the scrubber: figures that don't jump, secondary.
struct TimeLabel: ViewModifier {
    func body(content: Content) -> some View {
        content.font(Typography.figure).foregroundStyle(Palette.secondaryText)
    }
}

#Preview("Audio player bar", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack {
        Spacer()
        AudioPlayerBar(AudioPlayback())
    }
    .background(Palette.page)
}
