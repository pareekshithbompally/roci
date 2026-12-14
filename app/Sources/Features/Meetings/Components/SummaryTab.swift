import Client
import SwiftUI
import UI

/// What the AI wrote (design-system §7, Meeting page): the overview, then each section as a heading over its bullets.
struct SummaryTab: View {
    let summary: MeetingSummary
    let todos: TodosViewModel
    let onAllTodos: () -> Void

    /// How many of the meeting's to-dos the Summary shows before "All n To-dos".
    static let todoPreview = 3

    /// The overview's headings, for the meeting page's outline rail.
    static func outline(_ summary: MeetingSummary) -> Outline {
        Outline(MarkdownView.outline(of: summary.overview, anchor: anchor))
    }

    private static let anchor = "summary"

    var body: some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            MarkdownView(summary.overview, anchor: Self.anchor)
            items(MeetingCopy.keyPoints, systemImage: "text.alignleft", summary.keyPoints)
            items(MeetingCopy.decisions, systemImage: "checkmark.seal", summary.decisions)
            todoPreview
            items(MeetingCopy.nextSteps, systemImage: "arrow.forward.circle", summary.nextSteps)
            items(
                MeetingCopy.filledNotes, systemImage: "note.text",
                summary.filledNotes.map { "**\($0.note)** — \($0.text)" })
        }
        .textSelection(.enabled)
    }

    @ViewBuilder private func items(_ title: String, systemImage: String, _ items: [String]) -> some View {
        if !items.isEmpty {
            section(title, systemImage: systemImage, count: items.count) {
                // One bullet per item: an item's own line breaks fold into it, so it never splits into more blocks.
                MarkdownView(
                    items.map { "- \($0.split(whereSeparator: \.isNewline).joined(separator: " "))" }.joined(
                        separator: "\n"))
            }
        }
    }

    /// The meeting's first to-dos (tick, due, owner) and "All n To-dos", which opens the To-dos tab.
    @ViewBuilder private var todoPreview: some View {
        let shown = Array(todos.items.prefix(Self.todoPreview))
        if !shown.isEmpty {
            section(TodosCopy.title, systemImage: "checklist", count: todos.openCount) {
                ForEach(shown) { item in
                    TodoItemRow(item: item, model: todos, columns: Self.todoColumns)
                }
                if todos.total > shown.count {
                    Button(MeetingCopy.allTodos(todos.total), action: onAllTodos)
                        .buttonStyle(.link)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
        }
    }

    /// The preview's columns: due and owner (a reminder is set on the To-dos tab).
    private static let todoColumns = ListColumns(
        name: TodosCopy.todoColumn, hasGlyph: true,
        columns: [
            .init(TodosCopy.dueColumn, width: Layout.listColumnWide),
            .init(TodosCopy.ownerColumn, width: Layout.listColumnBadge),
        ])

    private func section(
        _ title: String, systemImage: String, count: Int, @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            SectionHeading(title, systemImage: systemImage, count: count)
            content()
        }
    }
}
