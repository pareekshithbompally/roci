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

    // A group, not a stack: each turn is a row of the page's own lazy stack, its identity its scroll target (⌘F).
    var body: some View {
        Group {
            ForEach(turns.indices.map { (target: "turn-\($0)", index: $0) }, id: \.target) { row in
                let turn = turns[row.index]
                VStack(alignment: .leading, spacing: Layout.turnGap) {
                    if let pause = turn.pauseBeforeMs {
                        Text(MeetingCopy.pause(pause))
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .frame(maxWidth: .infinity)
                    }
                    turnView(
                        turn, ranges: row.index < matches.count ? matches[row.index] : [],
                        isPlaying: row.index == playing)
                }
                .padding(.bottom, Layout.turnGap)
            }
            ForEach(Array(drafts.enumerated()), id: \.offset) { _, draft in
                turnView(Turn(speaker: draft.speaker, startMs: 0, text: draft.text), faint: true)
                    .padding(.bottom, Layout.turnGap)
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
