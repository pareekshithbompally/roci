import Client
import SwiftUI
import UI

/// The transcript as Rust's turns: the speaker and time (a click plays from there), the words, and pauses marked.
struct TranscriptTab: View {
    let turns: [Turn]
    /// While recording: each speaker's words still being revised, after the turns, faint.
    var drafts: [SidePartial] = []
    /// The turn the player is in, marked.
    let playing: Int?
    let canPlay: Bool
    let onPlay: (Int) -> Void

    var body: some View {
        ContentCard {
            LazyVStack(alignment: .leading, spacing: Spacing.small) {
                ForEach(Array(turns.enumerated()), id: \.offset) { index, turn in
                    if index > 0 { Divider() }
                    if let pause = turn.pauseBeforeMs {
                        Text(MeetingCopy.pause(pause))
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .frame(maxWidth: .infinity)
                    }
                    row(turn, isPlaying: index == playing)
                }
                ForEach(Array(drafts.enumerated()), id: \.offset) { index, draft in
                    if index > 0 || !turns.isEmpty { Divider() }
                    row(Turn(speaker: draft.speaker, startMs: 0, text: draft.text), faint: true)
                }
            }
        }
    }

    /// A turn: speaker (accent while playing) and time (plays from there), then its words; `faint` ones still revising.
    private func row(_ turn: Turn, isPlaying: Bool = false, faint: Bool = false) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(turn.speaker ?? "").font(Typography.section)
                    .foregroundStyle(isPlaying ? Palette.accent : Palette.primaryText)
                if !faint {
                    Button(MeetingCopy.time(turn.startMs)) { onPlay(turn.startMs) }
                        .buttonStyle(.link)
                        .font(Typography.figure)
                        .disabled(!canPlay)
                }
            }
            .frame(width: Layout.listColumnNarrow, alignment: .leading)
            Text(turn.text)
                .font(Typography.prose)
                .foregroundStyle(faint ? Palette.tertiaryText : Palette.primaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
