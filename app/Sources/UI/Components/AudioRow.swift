import SwiftUI

/// A recording in a list (Voice Memos): play on the row, its words, length, time and ⋯; open, its player and source.
public struct AudioRow<Actions: View>: View {
    private let words: String
    private let length: String
    private let time: String
    private let source: String?
    private let playback: AudioPlayback
    /// The playback holds this row's audio.
    private let isLoaded: Bool
    private let isSelected: Bool
    private let isOpen: Bool
    private let onPlay: () -> Void
    private let actions: Actions
    @State private var isHovered = false

    /// `onPlay`: play or pause this recording (loading it into `playback` when it isn't); `actions`: its menu items.
    public init(
        _ words: String, length: String, time: String, source: String? = nil, playback: AudioPlayback,
        isLoaded: Bool, isSelected: Bool = false, isOpen: Bool = false, onPlay: @escaping () -> Void,
        @ViewBuilder actions: () -> Actions
    ) {
        self.words = words
        self.length = length
        self.time = time
        self.source = source
        self.playback = playback
        self.isLoaded = isLoaded
        self.isSelected = isSelected
        self.isOpen = isOpen
        self.onPlay = onPlay
        self.actions = actions()
    }

    private var isPlaying: Bool { isLoaded && playback.isPlaying }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            HStack(alignment: .top, spacing: Spacing.medium) {
                RoundButton(
                    systemImage: isPlaying ? "pause.fill" : "play.fill", role: isPlaying ? .primary : .secondary,
                    help: isPlaying ? String(localized: "Pause") : String(localized: "Play"), action: onPlay)
                VStack(alignment: .leading, spacing: Spacing.small) {
                    Text(words)
                        .font(Typography.body)
                        .foregroundStyle(Palette.primaryText)
                        .lineLimit(isOpen ? Layout.audioRowOpenLines : Layout.audioRowLines)
                        .textSelection(.enabled)
                    if isLoaded && !isOpen {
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
                Menu {
                    actions
                } label: {
                    Image(systemName: "ellipsis")
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .padding(.top, Spacing.compact)
                .help(String(localized: "More"))
            }
            if isOpen { player }
        }
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.small)
        .background(
            isSelected || isOpen ? Palette.pressed : isHovered ? Palette.fill : .clear,
            in: .rect(cornerRadius: Radius.small)
        )
        .contentShape(.rect)
        .onHover { isHovered = $0 }
        .contextMenu { actions }
    }

    /// The full controls under the words, from their edge to the row's, then where it came from.
    private var player: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            AudioPlayerControls(playback)
            if let source {
                Text(source).font(Typography.caption).foregroundStyle(Palette.tertiaryText)
            }
        }
        .padding(.leading, Control.small + Spacing.medium)
    }
}

#Preview("Audio rows", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let playback = AudioPlayback()
    VStack(spacing: Spacing.hairline) {
        AudioRow(
            "The docs are still open; the beta ships Friday, and the pricing review moves to Monday.", length: "0:42",
            time: "11:20 AM", playback: playback, isLoaded: false, onPlay: {}
        ) {
            Button("Copy Text") {}
        }
        AudioRow(
            "A recording that is open shows its player and where it came from.", length: "1:05", time: "9:02 AM",
            source: "From “Launch checklist” · Soprano 1.1", playback: playback, isLoaded: true, isOpen: true,
            onPlay: {}
        ) {
            Button("Copy Text") {}
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
