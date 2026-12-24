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
            items(MeetingCopy.keyPoints, summary.keyPoints)
            items(MeetingCopy.decisions, summary.decisions)
            todoPreview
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

    /// The meeting's first to-dos (tick, due, owner) and "All n To-dos", which opens the To-dos tab.
    @ViewBuilder private var todoPreview: some View {
        let shown = Array(todos.items.prefix(Self.todoPreview))
        if !shown.isEmpty {
            PageSection(TodosCopy.title, count: todos.openCount) {
                ForEach(shown) { item in
                    TodoItemRow(item: item, model: todos)
                }
            } footer: {
                if todos.total > shown.count {
                    Button(MeetingCopy.allTodos(todos.total), action: onAllTodos)
                        .buttonStyle(.link)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
            // Rows to click, not text to select.
            .textSelection(.disabled)
        }
    }
}
