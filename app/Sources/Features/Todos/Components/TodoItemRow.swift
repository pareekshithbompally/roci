import Client
import SwiftUI
import UI

/// One to-do wired to its list, a click showing its details: `TodoRow` with the list's actions (tick, remind, edit, delete) and its details popover.
struct TodoItemRow: View {
    let item: TodoItem
    let model: TodosViewModel
    /// In a list the keys move through: the selected row stays marked; elsewhere only while its details show.
    var hasKeys = false
    /// Offers its owner's page; off on that page itself.
    var offersOwner = true
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        TodoRow(
            item: item, showsOwner: model.meetingId != nil, isSelected: isMarked,
            onDone: setDone, details: details, actions: actions
        )
        .onTapGesture { model.toggleDetails(item.id) }
        .accessibilityAddTraits(.isButton)
    }

    private var isMarked: Bool {
        (hasKeys ? model.selection.selectedId : model.selection.detailsId) == item.id
    }

    /// The to-do's actions, for its context menu and its details popover alike.
    private var actions: TodoActions {
        TodoActions(
            item: item, reminderChoices: model.reminderChoices(for: item), onDone: setDone,
            onEdit: { model.startEdit(item) }, onRemind: remind,
            onOpenMeeting: openMeeting, owner: offersOwner ? model.owner(of: item) : nil,
            onOpenOwner: { id in
                model.closeDetails(item.id)
                openDestination(.entity(id: id))
            },
            onDelete: {
                model.closeDetails(item.id)
                model.deleting = item
            })
    }

    /// The to-do's details, as a click or its ⓘ shows them: its words, facts and actions.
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
            model.closeDetails(item.id)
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
