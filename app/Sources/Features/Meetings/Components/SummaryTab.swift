import Client
import SwiftUI
import UI

/// What the AI wrote (design-system §7, Meeting page): the overview, then each section as a heading over its bullets.
struct SummaryTab: View {
    let summary: MeetingSummary

    var body: some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            MarkdownView(summary.overview, anchor: MeetingSection.summary.id)
            ForEach(summary.lists, id: \.section.id) { items($0.section, $0.items) }
        }
        .textSelection(.enabled)
    }

    private func items(_ section: MeetingSection, _ items: [String]) -> some View {
        PageSection(section.title, count: items.count, anchor: section.id) {
            // One bullet per item: an item's own line breaks fold into it, so it never splits into more blocks.
            MarkdownView(
                items.map { "- \($0.split(whereSeparator: \.isNewline).joined(separator: " "))" }.joined(
                    separator: "\n"))
        }
    }
}
