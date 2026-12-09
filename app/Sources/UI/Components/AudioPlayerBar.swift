import SwiftUI

/// The page's player, as Voice Memos: ±15 s, play or pause, scrubber, elapsed and remaining, speed; centred in the column.
public struct AudioPlayerBar: View {
    @Bindable private var playback: AudioPlayback

    public init(_ playback: AudioPlayback) {
        self.playback = playback
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            control("gobackward.15", String(localized: "Back 15 Seconds")) { playback.skip(by: -AudioPlayback.skip) }
            control(
                playback.isPlaying ? "pause.fill" : "play.fill",
                playback.isPlaying ? String(localized: "Pause") : String(localized: "Play"), action: playback.toggle
            )
            control("goforward.15", String(localized: "Forward 15 Seconds")) { playback.skip(by: AudioPlayback.skip) }
            Text(Self.time(playback.position)).modifier(TimeLabel())
            Slider(
                value: Binding(get: { playback.position }, set: { playback.seek(to: $0) }),
                in: 0...max(playback.duration, 1)
            )
            .controlSize(.small)
            .accessibilityLabel(Text("Position"))
            Text("−" + Self.time(max(playback.duration - playback.position, 0))).modifier(TimeLabel())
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

    private func control(_ systemImage: String, _ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: systemImage).font(Typography.prose).frame(width: IconSize.rowGlyph)
        }
        .buttonStyle(.borderless)
        .help(label)
        .accessibilityLabel(Text(label))
    }

    /// "4:31", or "1:04:31" past an hour.
    static func time(_ seconds: TimeInterval) -> String {
        let pattern: Duration.TimeFormatStyle.Pattern = seconds >= 3600 ? .hourMinuteSecond : .minuteSecond
        return Duration.seconds(Int(seconds.rounded(.down))).formatted(.time(pattern: pattern))
    }
}

/// An elapsed or remaining time beside the scrubber: figures that don't jump, secondary.
private struct TimeLabel: ViewModifier {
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
