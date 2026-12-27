import SwiftUI

/// A player's controls, as Voice Memos has them: ±15 s, play or pause, elapsed, scrubber, remaining, speed.
public struct AudioPlayerControls: View {
    @Bindable private var playback: AudioPlayback
    private let skips: Bool

    /// `skips`: false leaves out ±15 s, where a word pressed does it better (a reply's recording).
    public init(_ playback: AudioPlayback, skips: Bool = true) {
        self.playback = playback
        self.skips = skips
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            if skips {
                PlayerButton("gobackward.15", String(localized: "Back 15 Seconds")) {
                    playback.skip(by: -AudioPlayback.skip)
                }
            }
            PlayerButton.playPause(playback)
            if skips {
                PlayerButton("goforward.15", String(localized: "Forward 15 Seconds")) {
                    playback.skip(by: AudioPlayback.skip)
                }
            }
            Text(ClockText.format(playback.position)).modifier(TimeLabel())
            PlayerScrubber(playback: playback)
            RemainingTime(playback: playback)
            // The speed as its own text, opening the choices with a tick, as Voice Memos and QuickTime show it.
            Menu {
                Picker(selection: $playback.rate) {
                    ForEach(AudioPlayback.rates, id: \.self) { Text(Self.speed($0)).tag($0) }
                } label: {
                    Text("Speed")
                }
                .pickerStyle(.inline)
                .labelsHidden()
            } label: {
                Text(Self.speed(playback.rate)).modifier(TimeLabel())
            }
            .menuStyle(.button)
            .buttonStyle(.borderless)
            .menuIndicator(.hidden)
            .fixedSize()
            .help(String(localized: "Playback Speed"))
        }
        .disabled(playback.duration == 0)
    }

    /// A speed as the player writes it: "1×", "1.25×".
    private static func speed(_ rate: Float) -> String {
        rate.formatted() + "×"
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
            Image(systemName: systemImage).font(Typography.prose).frame(width: IconSize.rowGlyph).touchTarget()
        }
        .buttonStyle(.borderless)
        .help(label)
        .accessibilityLabel(Text(label))
    }
}

/// Where playback is, draggable to seek.
struct PlayerScrubber: View {
    let playback: AudioPlayback

    var body: some View {
        Slider(
            value: Binding(get: { playback.position }, set: { playback.seek(to: $0) }),
            in: 0...max(playback.duration, 1)
        )
        .controlSize(.small)
        .accessibilityLabel(Text("Position"))
    }
}

/// How long is left ("−0:36").
struct RemainingTime: View {
    let playback: AudioPlayback

    var body: some View {
        Text("−" + ClockText.format(playback.duration - playback.position)).modifier(TimeLabel())
    }
}

/// An elapsed or remaining time beside the scrubber: figures that don't jump, secondary.
struct TimeLabel: ViewModifier {
    func body(content: Content) -> some View {
        content.font(Typography.figure).foregroundStyle(Palette.secondaryText)
    }
}

#Preview("Audio player controls", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    AudioPlayerControls(AudioPlayback())
        .padding(Spacing.large)
        .background(Palette.page)
}
