import SwiftUI

/// A recording in a list (Voice Memos): play on the row, its words, length and time, its ⓘ; right-click for the rest.
public struct AudioRow<Actions: View>: View {
    private let words: String
    private let length: String
    private let time: String
    private let playback: AudioPlayback
    /// The playback holds this row's audio.
    private let isLoaded: Bool
    private let isSelected: Bool
    private let onPlay: () -> Void
    private let details: RowDetails
    private let actions: Actions
    @State private var isHovered = false

    /// `onPlay`: play or pause this recording (loading it into `playback` when it isn't); `actions`: its menu items.
    public init(
        _ words: String, length: String, time: String, playback: AudioPlayback, isLoaded: Bool,
        isSelected: Bool = false, onPlay: @escaping () -> Void, details: RowDetails,
        @ViewBuilder actions: () -> Actions
    ) {
        self.words = words
        self.length = length
        self.time = time
        self.playback = playback
        self.isLoaded = isLoaded
        self.isSelected = isSelected
        self.onPlay = onPlay
        self.details = details
        self.actions = actions()
    }

    private var isPlaying: Bool { isLoaded && playback.isPlaying }

    public var body: some View {
        HStack(alignment: .top, spacing: Spacing.medium) {
            RoundButton(
                systemImage: isPlaying ? "pause.fill" : "play.fill", role: isPlaying ? .primary : .secondary,
                help: isPlaying ? String(localized: "Pause") : String(localized: "Play"), action: onPlay)
            VStack(alignment: .leading, spacing: Spacing.small) {
                Text(words)
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(Layout.audioRowLines)
                if isLoaded {
                    ProgressView(value: playback.position, total: max(playback.duration, 1))
                        .progressViewStyle(.linear)
                        .tint(Palette.accent)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, Spacing.xSmall)
            Group {
                Text(length).frame(width: Layout.listColumnNarrow, alignment: .trailing)
                Text(time).frame(width: Layout.listColumnRegular, alignment: .trailing)
            }
            .font(Typography.figure)
            .foregroundStyle(Palette.secondaryText)
            .padding(.top, Spacing.compact)
            InfoButton(isVisible: isHovered || isSelected, details: details)
                .padding(.top, Spacing.xSmall)
        }
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.small)
        .background(
            isSelected ? Palette.pressed : isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small)
        )
        .contentShape(.rect)
        .onHover { isHovered = $0 }
        .motion(Motion.quick, value: isHovered)
        .contextMenu { actions }
    }
}

#Preview("Audio rows", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    let playback = AudioPlayback()
    VStack(spacing: Spacing.hairline) {
        AudioRow(
            "The docs are still open; the beta ships Friday, and the pricing review moves to Monday.", length: "0:42",
            time: "11:20 AM", playback: playback, isLoaded: false, onPlay: {}, details: .preview
        ) {
            Button("Copy Text") {}
        }
        AudioRow(
            "A selected recording shows its ⓘ.", length: "1:05", time: "9:02 AM", playback: playback, isLoaded: true,
            isSelected: true, onPlay: {}, details: .preview
        ) {
            Button("Copy Text") {}
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
