import Client
import SwiftUI
import UI

/// A routine's own actions: Run Now, Edit, on or off, Delete.
struct RoutineActions: View {
    let routine: Routine
    let model: RoutinesViewModel

    var body: some View {
        ItemAction(RoutinesCopy.runNow, systemImage: "play") { Task { await model.run(routine) } }
            .disabled(routine.status == .running)
        ItemAction(RoutinesCopy.editEllipsis, systemImage: "pencil") { model.edit(routine) }
        ItemAction(
            routine.enabled ? RoutinesCopy.turnOff : RoutinesCopy.turnOn, systemImage: "power"
        ) { Task { await model.setEnabled(routine, !routine.enabled) } }
        Divider()
        DeleteAction { Task { await model.askToDelete(routine) } }
    }
}

/// Asks before a routine goes, saying what goes with it.
struct RoutineDeleteConfirmation: ViewModifier {
    @Bindable var model: RoutinesViewModel

    func body(content: Content) -> some View {
        content.deleteConfirmation(
            $model.deleting, title: { RoutinesCopy.deleteQuestion($0.routine.name) },
            message: { RoutinesCopy.deleteMessage($0.contents) }
        ) { asked in Task { await model.delete(asked.routine) } }
    }
}
