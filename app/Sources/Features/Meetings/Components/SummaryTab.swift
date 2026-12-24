import Client
import SwiftUI
import UI

/// What the AI wrote (design-system §7, Meeting page): the overview, then each section as a heading over its bullets.
struct SummaryTab: View {
    let summary: MeetingSummary

    /// The overview's headings, for the meeting page's outline rail.
    static func outline(_ summary: MeetingSummary) -> Outline {
        Outline(MarkdownView.outline(of: summary.overview, anchor: anchor))
    }

    private static let anchor = "summary"

    var body: some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            MarkdownView(summary.overview, anchor: Self.anchor)
            items(MeetingCopy.keyPoints, summary.keyPoints)
            items(MeetingCopy.decisions, summary.decisions)
            items(MeetingCopy.nextSteps, summary.nextSteps)
            items(
                MeetingCopy.filledNotes,
                summary.filledNotes.map { "**\($0.note)** — \($0.text)" })
        }
        .textSelection(.enabled)
    }

    @ViewBuilder private func items(_ title: String, _ items: [String]) -> some View {
        if !items.isEmpty {
            PageSection(title, count: items.count) {
                // One bullet per item: an item's own line breaks fold into it, so it never splits into more blocks.
                MarkdownView(
                    items.map { "- \($0.split(whereSeparator: \.isNewline).joined(separator: " "))" }.joined(
                        separator: "\n"))
            }
        }
    }
}
