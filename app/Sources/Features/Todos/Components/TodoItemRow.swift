import Client
import SwiftUI
import UI

/// One to-do wired to its list: `TodoRow` with the list's actions (tick, remind, edit, delete) and its details popover.
struct TodoItemRow: View {
    let item: TodoItem
    let model: TodosViewModel
    let columns: ListColumns
    var isSelected = false
    /// Offers its owner's page; off on that page itself.
    var offersOwner = true
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        TodoRow(
            item: item, columns: columns, showsOwner: model.meetingId != nil, isSelected: isSelected, onDone: setDone,
            details: details, actions: actions)
    }

    /// The to-do's actions, for its context menu and its details popover alike.
    private var actions: TodoActions {
        TodoActions(
            item: item, reminderChoices: model.reminderChoices(for: item), onDone: setDone,
            onEdit: { model.startEdit(item) }, onRemind: remind,
            onOpenMeeting: openMeeting, owner: offersOwner ? model.owner(of: item) : nil,
            onOpenOwner: { id in
                model.closeDetails()
                openDestination(.entity(id: id))
            },
            onDelete: {
                model.closeDetails()
                model.deleting = item
            })
    }

    /// The to-do's details, as its ⓘ shows them: its words, facts and actions.
    private var details: RowDetails {
        RowDetails(
            isPresented: model.selection.details(of: item.id, close: model.closeDetails),
            toggle: { model.toggleDetails(item.id) }
        ) {
            DetailsPopover(title: item.text, facts: TodosCopy.facts(item, showsOwner: model.meetingId != nil)) {
                actions
            }
        }
    }

    /// Opens the meeting it came from, except on that meeting's own list.
    private var openMeeting: (() -> Void)? {
        guard model.meetingId == nil, let meetingId = item.meetingId else { return nil }
        return {
            model.closeDetails()
            openDestination(.meeting(id: meetingId))
        }
    }

    private func setDone(_ done: Bool) {
        Task { await model.setDone(item, done) }
    }

    private func remind(_ at: Date?) {
        Task { await model.remind(item, at: at) }
    }
}
