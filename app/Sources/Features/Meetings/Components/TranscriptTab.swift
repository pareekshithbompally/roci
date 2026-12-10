import Client
import SwiftUI
import UI

/// The transcript as Rust's turns, as Hex shows it: "Speaker · time" (a click plays from there) over the words, no box.
struct TranscriptTab: View {
    let turns: [Turn]
    /// While recording: each speaker's words still being revised, after the turns, faint.
    var drafts: [SidePartial] = []
    /// The turn the player is in, marked.
    let playing: Int?
    let canPlay: Bool
    let onPlay: (Int) -> Void
    /// ⌘F's matches in each turn, marked; empty when not finding.
    var matches: [[Client.TextRange]] = []

    // A plain stack: ⌘F scrolls to any turn by its id, which a lazy stack can't reach before it is laid out.
    var body: some View {
        VStack(alignment: .leading, spacing: Layout.turnGap) {
            ForEach(Array(turns.enumerated()), id: \.offset) { index, turn in
                if let pause = turn.pauseBeforeMs {
                    Text(MeetingCopy.pause(pause))
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                        .frame(maxWidth: .infinity)
                }
                turnView(turn, ranges: index < matches.count ? matches[index] : [], isPlaying: index == playing)
                    .id("turn-\(index)")
            }
            ForEach(Array(drafts.enumerated()), id: \.offset) { _, draft in
                turnView(Turn(speaker: draft.speaker, startMs: 0, text: draft.text), faint: true)
            }
        }
    }

    /// A turn: its speaker (accent while playing) and time, then its words; `faint` ones are still being revised.
    private func turnView(_ turn: Turn, ranges: [Client.TextRange] = [], isPlaying: Bool = false, faint: Bool = false)
        -> some View
    {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            HStack(spacing: Spacing.small) {
                Text(turn.speaker ?? "")
                    .font(Typography.label)
                    .foregroundStyle(isPlaying ? Palette.accent : Palette.secondaryText)
                if !faint {
                    Button(MeetingCopy.time(turn.startMs)) { onPlay(turn.startMs) }
                        .buttonStyle(.link)
                        .font(Typography.figure)
                        .foregroundStyle(Palette.tertiaryText)
                        .disabled(!canPlay)
                }
            }
            HighlightedText(text: turn.text, ranges: ranges.map(\.bytes))
                .font(Typography.prose)
                .foregroundStyle(faint ? Palette.tertiaryText : Palette.primaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
