import Client
import SwiftUI
import UI

/// The transcript as Rust's turns: the speaker and time (a click plays from there), the words, and pauses marked.
struct TranscriptTab: View {
    let turns: [Turn]
    /// The turn the player is in, marked.
    let playing: Int?
    let canPlay: Bool
    let onPlay: (Int) -> Void

    var body: some View {
        LazyVStack(alignment: .leading, spacing: Spacing.medium) {
            ForEach(Array(turns.enumerated()), id: \.offset) { index, turn in
                if let pause = turn.pauseBeforeMs {
                    Text(MeetingCopy.pause(pause))
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                        .frame(maxWidth: .infinity)
                }
                row(turn)
                    .padding(Spacing.small)
                    .background(
                        index == playing ? Palette.pressed : .clear, in: .rect(cornerRadius: Radius.small))
            }
        }
    }

    private func row(_ turn: Turn) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(turn.speaker ?? "").font(Typography.section).foregroundStyle(Palette.primaryText)
                Button(MeetingCopy.time(turn.startMs)) { onPlay(turn.startMs) }
                    .buttonStyle(.link)
                    .font(Typography.figure)
                    .disabled(!canPlay)
            }
            .frame(width: Layout.listColumnNarrow, alignment: .leading)
            Text(turn.text)
                .font(Typography.prose)
                .foregroundStyle(Palette.primaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
