import Client
import SwiftUI
import UI

/// To-dos on the list page (docs/design-system.md §7): sections of rows, ＋ opens the form as its corner panel.
public struct TodosView: View {
    @Bindable var model: TodosViewModel

    public init(model: TodosViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .searchable(text: $model.query, placement: .toolbar, prompt: TodosCopy.search)
            .floatingPanel(
                TodosCopy.newTodo, glyph: .symbol("plus"), isPresented: $model.isFormOpen,
                barTitle: model.draft?.isNew == false ? TodosCopy.editTodo : TodosCopy.newTodo,
                closeLabel: TodosCopy.close
            ) {
                if let draft = Binding($model.draft) {
                    TodoForm(draft: draft, meetings: model.meetings, isSaving: model.isSaving) {
                        Task { await model.saveDraft() }
                    }
                }
            }
            .task { await model.load() }
            .confirmationDialog(
                TodosCopy.deleteQuestion,
                isPresented: Binding(get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
                presenting: model.deleting
            ) { _ in
                Button(TodosCopy.delete, role: .destructive) { Task { await model.confirmDelete() } }
            } message: { _ in
                Text(TodosCopy.deleteMessage)
            }
    }

    private var content: some View {
        ListPage(
            count: TodosCopy.count(open: model.openCount, done: model.doneCount),
            filters: [
                ListFilter(
                    TodosCopy.show, selection: $model.show,
                    options: TodoShow.allCases.map { ($0, TodosCopy.show($0)) })
            ],
            columns: Self.columns, failure: model.failure,
            paging: model.phase.paging(hasMore: model.hasMore) { Task { await model.loadMore() } }
        ) {
            PhasedList(
                model.phase,
                empty: ListNote(TodosCopy.title, systemImage: "checklist", message: TodosCopy.empty),
                noMatch: ListNote(TodosCopy.noMatch)
            ) {
                ForEach(model.groups) { group in
                    PageGroup(TodosCopy.section(group.section)) {
                        ForEach(group.items) { row($0) }
                    }
                }
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            model.toggleSelected(); return .handled
        }
        .onKeyPress(.space) {
            guard let selected = model.selected else { return .ignored }
            Task { await model.setDone(selected, !selected.completed) }
            return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
    }

    /// The to-do (with its tick), then due, meeting and reminder.
    private static let columns = ListColumns(
        name: TodosCopy.todoColumn, hasGlyph: true,
        columns: [
            .init(TodosCopy.dueColumn, width: Layout.listColumnWide),
            .init(TodosCopy.meetingColumn, width: Layout.listColumnBadge),
            .init(TodosCopy.reminderColumn, width: Layout.listColumnWide, alignment: .trailing),
        ])

    private func row(_ item: TodoItem) -> some View {
        TodoRow(
            item: item, columns: Self.columns, isSelected: model.selectedId == item.id,
            isOpen: model.openId == item.id, reminderChoices: model.reminderChoices(for: item),
            onDone: { done in Task { await model.setDone(item, done) } },
            onRemind: { at in Task { await model.remind(item, at: at) } },
            onEdit: { model.startEdit(item) },
            onDelete: { model.deleting = item }
        )
        .onTapGesture { model.toggle(item.id) }
        .accessibilityAddTraits(.isButton)
    }
}

#Preview("To-dos", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        TodosView(model: TodosViewModel(client: MockClient()))
    }
}
