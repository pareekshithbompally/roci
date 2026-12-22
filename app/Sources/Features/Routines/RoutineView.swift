import Client
import SwiftUI
import UI

/// One routine on the detail's stack: what it does, then its runs.
struct RoutineView: View {
    @Bindable var model: RoutineViewModel
    /// The list's model: a routine's actions, form and confirmation are the same wherever it shows.
    @Bindable var routines: RoutinesViewModel
    /// Leaves for the list, once the routine is gone.
    let onBack: () -> Void
    @State private var skill: SkillSheet.Target?

    var body: some View {
        content
            .pageSurface(surface, perform: perform)
            .formPane(isOpen: $routines.isFormOpen)
            .modifier(RoutineDeleteConfirmation(model: routines))
            .task(id: model.id) { await model.follow() }
            .task { await routines.load() }
            .onChange(of: model.isGone) { _, isGone in if isGone { onBack() } }
            .sheet(item: $skill) { target in
                SkillSheet(
                    model: routines.skills, target: target, onOpen: { skill = .open($0) }, onDone: { skill = nil })
            }
    }

    /// The page's chrome: Run Now, Edit, and the rest in ⋯.
    private var surface: PageSurface {
        guard let routine = model.routine else { return PageSurface(pane: [.form]) }
        let power = SurfaceAction(
            Action.power.rawValue, title: routine.enabled ? RoutinesCopy.turnOff : RoutinesCopy.turnOn)
        let delete = SurfaceAction(Action.delete.rawValue, title: SharedCopy.deleteEllipsis, role: .destructive)
        return PageSurface(
            subtitle: RoutinesCopy.when(routine.trigger) + MenuOption.factSeparator
                + RoutinesCopy.status(routine.status).title,
            actions: [
                SurfaceAction(
                    Action.run.rawValue, title: RoutinesCopy.runNow, systemImage: "play",
                    isEnabled: routine.status != .running),
                SurfaceAction(Action.edit.rawValue, title: RoutinesCopy.editEllipsis, systemImage: "pencil"),
                SurfaceAction(
                    Action.more.rawValue, title: RoutinesCopy.more, systemImage: "ellipsis",
                    kind: .menu([SurfaceSection(items: [power]), SurfaceSection(items: [delete])])),
            ],
            pane: [.form])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case run, edit, more, power, delete
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event, let routine = model.routine else { return }
        switch Action(rawValue: id) {
        case .run: Task { await routines.run(routine) }
        case .edit: routines.edit(routine)
        case .power: Task { await routines.setEnabled(routine, !routine.enabled) }
        case .delete: Task { await routines.askToDelete(routine) }
        case .more, nil: break
        }
    }

    private var content: some View {
        DestinationPage(
            failure: model.failure ?? routines.failure, isLoading: model.isOpening, paging: model.paging
        ) {
            if let routine = model.routine {
                VStack(alignment: .leading, spacing: Layout.sectionGap) {
                    LoginOfferNotice()
                    facts(routine)
                    runs
                }
            }
        }
    }

    private func facts(_ routine: Routine) -> some View {
        PageSection(RoutinesCopy.whatItDoes, systemImage: RoutinesCopy.symbol) {
            ContentCard {
                ForEach(routine.missing, id: \.self) { FailureNote(RoutinesCopy.missing($0)) }
                fact(RoutinesCopy.whenColumn, RoutinesCopy.when(routine.trigger))
                HStack {
                    fact(RoutinesCopy.skill, routine.skillName)
                    if let shown = routines.skills.skills.first(where: { $0.id == routine.skillId }) {
                        Button(RoutinesCopy.showSkill) { skill = .open(shown) }.buttonStyle(.link)
                    }
                }
                if let request = routine.request { fact(RoutinesCopy.alsoTold, request) }
                fact(RoutinesCopy.uses, RoutinesCopy.uses(routine.tools))
                fact(RoutinesCopy.notifyMe, RoutinesCopy.notify(routine.notify))
            }
        }
    }

    private func fact(_ label: String, _ value: String) -> some View { CardFact(label, value) }

    private var runs: some View {
        PageSection(RoutinesCopy.runs, systemImage: "clock.arrow.circlepath", count: model.runCount) {
            if model.runCount == 0 { ListNote(RoutinesCopy.noRuns) }
            ForEach(model.shownRuns) { RunRow(run: $0) }
        } footer: {
            if !model.showsAll, model.runCount > RoutineViewModel.preview {
                Button(RoutinesCopy.all(model.runCount)) { model.showsAll = true }
                    .buttonStyle(.link)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
    }
}
