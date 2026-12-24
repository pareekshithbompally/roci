import Client
import SwiftUI
import UI

/// The meeting's chapters: each start (plays from there and takes the transcript to it), title, line and Copy Section.
struct ChaptersSection: View {
    let chapters: [Chapter]
    let matches: [ChapterMatch]
    let canPlay: Bool
    let onOpen: (Int) -> Void
    /// Chapter `index` as Markdown, for Copy Section; nil when it can't be written.
    let section: (Int) async -> String?

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            SectionHeading(
                MeetingSection.chapters.title, count: chapters.count, anchor: MeetingSection.chapters.id)
            ForEach(Array(chapters.enumerated()), id: \.offset) { index, chapter in
                let match = index < matches.count ? matches[index] : ChapterMatch()
                HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                    ChapterStart(startMs: chapter.startMs, canPlay: canPlay) { onOpen(index) }
                        .help(canPlay ? MeetingCopy.playChapter : MeetingCopy.showChapter)
                    VStack(alignment: .leading, spacing: Spacing.hairline) {
                        HighlightedText(
                            text: chapter.title, ranges: match.title.map(\.bytes), style: Typography.section)
                        if !chapter.summary.isEmpty {
                            HighlightedText(
                                text: chapter.summary, ranges: match.summary.map(\.bytes), style: Typography.callout,
                                color: Palette.secondaryText)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    CopyButton(help: MeetingCopy.copySection) { await section(index) }
                }
                .id(MeetingSection.chapter(index))
            }
        }
    }
}

/// A chapter's start, as the list and the transcript show it: a link of its time, led by ▶ when it can play.
struct ChapterStart: View {
    let startMs: Int
    let canPlay: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: Spacing.xSmall) {
                if canPlay { Image(systemName: "play.fill") }
                Text(MeetingCopy.time(startMs))
            }
        }
        .buttonStyle(.quietTextLink)
        .font(Typography.figure)
    }
}
