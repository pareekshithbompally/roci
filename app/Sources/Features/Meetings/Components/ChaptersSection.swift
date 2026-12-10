import Client
import SwiftUI
import UI

/// The meeting's chapters, as Hex lists them: each start (a click plays from there), title and line; ⌘F marks matches.
struct ChaptersSection: View {
    let chapters: [Chapter]
    let matches: [ChapterMatch]
    let canPlay: Bool
    let onPlay: (Int) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            SectionHeading(MeetingCopy.chapters, systemImage: "list.bullet.indent", count: chapters.count)
            ForEach(Array(chapters.enumerated()), id: \.offset) { index, chapter in
                let match = index < matches.count ? matches[index] : ChapterMatch()
                HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                    Button(MeetingCopy.time(chapter.startMs)) { onPlay(chapter.startMs) }
                        .buttonStyle(.link)
                        .font(Typography.figure)
                        .foregroundStyle(Palette.tertiaryText)
                        .disabled(!canPlay)
                    VStack(alignment: .leading, spacing: Spacing.hairline) {
                        HighlightedText(text: chapter.title, ranges: match.title.map(\.bytes))
                            .font(Typography.section)
                        if !chapter.summary.isEmpty {
                            HighlightedText(text: chapter.summary, ranges: match.summary.map(\.bytes))
                                .font(Typography.callout)
                                .foregroundStyle(Palette.secondaryText)
                        }
                    }
                }
                .id("chapter-\(index)")
            }
        }
    }
}
