import Client
import SwiftUI
import UI

/// The transcript as Rust's turns: "Speaker · time" (a click plays from there) over the words, no box; each chapter's
/// start and title over its first turn, as the Chapters list shows them.
struct TranscriptTab: View {
    let turns: [Turn]
    /// The summary's chapters, each titled where its turns begin.
    var chapters: [Chapter] = []
    /// While recording: each speaker's words still settling, after the turns; new ones fade in (`RevealFade`).
    var drafts: [SidePartial] = []
    /// While recording: the newest turn's words fade in as they land.
    var settlesNewest = false
    /// The turn the player is in, shaded, and its line it is in (UTF-8 bytes of its text), shaded deeper.
    let playing: Int?
    var playingLine: Range<Int>?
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
                    if let chapter = opening(row.index) {
                        HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                            ChapterStart(startMs: chapter.startMs, canPlay: canPlay) { onPlay(chapter.startMs) }
                                .help(MeetingCopy.playChapter)
                                .disabled(!canPlay)
                            Text(chapter.title)
                                .font(Typography.section)
                                .foregroundStyle(Palette.primaryText)
                        }
                        .padding(.top, Layout.sectionGap - Layout.turnGap)
                    }
                    if let pause = turn.pauseBeforeMs {
                        Text(MeetingCopy.pause(pause))
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .frame(maxWidth: .infinity)
                    }
                    let isPlaying = row.index == playing
                    turnView(speaker: turn.speaker, startMs: turn.startMs, isPlaying: isPlaying) {
                        // While recording, the newest turn's words fade in as they land (a chunk's, a new speaker's).
                        if settlesNewest && row.index == turns.count - 1 {
                            SettlingText(text: turn.text)
                        } else {
                            HighlightedText(
                                text: turn.text,
                                ranges: row.index < matches.count ? matches[row.index].map(\.bytes) : [],
                                current: isPlaying ? playingLine : nil)
                        }
                    }
                }
                .padding(.bottom, Layout.turnGap)
                .holdsPlace(row.target)
            }
            ForEach(Array(drafts.enumerated()), id: \.offset) { _, draft in
                turnView(speaker: draft.speaker) { SettlingText(text: draft.text) }
                    .padding(.bottom, Layout.turnGap)
            }
        }
    }

    /// The chapter turn `index` opens: the first turn in it.
    private func opening(_ index: Int) -> Chapter? {
        guard let chapter = turns[index].chapter, chapters.indices.contains(chapter),
            index == 0 || turns[index - 1].chapter != chapter
        else { return nil }
        return chapters[chapter]
    }

    /// A turn: its speaker (accent while playing) and its time (none while settling), then its words; shaded while
    /// playing.
    private func turnView<Words: View>(
        speaker: String?, startMs: Int? = nil, isPlaying: Bool = false, @ViewBuilder words: () -> Words
    ) -> some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            HStack(spacing: Spacing.small) {
                Text(speaker ?? "")
                    .font(Typography.label)
                    .foregroundStyle(isPlaying ? Palette.accent : Palette.secondaryText)
                if let startMs {
                    Button(MeetingCopy.time(startMs)) { onPlay(startMs) }
                        .buttonStyle(.link)
                        .font(Typography.figure)
                        .foregroundStyle(Palette.tertiaryText)
                        .disabled(!canPlay)
                }
            }
            words()
                .font(Typography.prose)
                .foregroundStyle(Palette.primaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background {
            // Round the words, as a row's shade sits round its title, so nothing moves as it plays.
            (isPlaying ? Palette.fill : .clear)
                .clipShape(.rect(cornerRadius: Radius.small))
                .padding(.horizontal, -Spacing.snug)
                .padding(.vertical, -Spacing.xSmall)
        }
    }
}

/// Words still settling, at full strength: those just arrived fade in through `RevealFade`, as a chat reply's do.
private struct SettlingText: View {
    let text: String
    /// How many of the newest characters arrived last, and when; none once they have faded in.
    @State private var arrived = (count: 0, at: Date.distantPast)
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        TimelineView(.animation(paused: arrived.count == 0 || reduceMotion)) { context in
            let age = context.date.timeIntervalSince(arrived.at)
            let fading = reduceMotion || age >= Motion.Reveal.fadeDuration ? 0 : arrived.count
            Text(text).textRenderer(RevealFade(ages: Array(repeating: age, count: fading)))
        }
        // Its first words fade in as it appears; later only the words after what still reads the same.
        .onAppear { arrived = (text.count, Date()) }
        .onChange(of: text) { old, new in
            arrived = (new.count - old.commonPrefix(with: new).count, Date())
        }
        .task(id: arrived.at) {
            try? await Task.sleep(for: .seconds(Motion.Reveal.fadeDuration))
            if !Task.isCancelled { arrived.count = 0 }
        }
    }
}
