import Client
import SwiftUI
import UI

/// One routine on the detail's stack: what it does, how it is set up, then its runs, the latest result on top.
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
                    model: routines.skills, target: target, onOpen: { skill = .open($0) }, onDone: { _ in skill = nil }
                )
                .id(target.id)
            }
    }

    /// The page's chrome: Run Now, Edit, and the rest in ⋯.
    private var surface: PageSurface {
        guard let routine = model.routine else { return PageSurface(pane: [.form]) }
        let power = SurfaceAction(
            Action.power.rawValue, title: routine.enabled ? RoutinesCopy.turnOff : RoutinesCopy.turnOn)
        let delete = SurfaceAction(Action.delete.rawValue, title: SharedCopy.deleteEllipsis, role: .destructive)
        return PageSurface(
            banner: PageBanner(
                title: routine.name, line: RoutinesCopy.line(routine),
                badge: .symbol(RoutinesCopy.symbol(routine.trigger))),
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
                    setUp(routine)
                    runs(routine)
                }
            }
        }
        .pageNotices(isShown: model.needsFixing) { if let routine = model.routine { fix(routine) } }
        .measuresWidthClass()
    }

    /// Its runs, the latest result on top; one that never ran says when it first will.
    @ViewBuilder private func runs(_ routine: Routine) -> some View {
        if model.runCount > 0 {
            PageSection(RoutinesCopy.runs, count: model.runCount) {
                if let latest = model.latest { LatestRunCard(run: latest).padding(.bottom, Spacing.xSmall) }
                ForEach(model.listedRuns) { RunRow(run: $0) }
            } footer: {
                if !model.showsAll, model.listedCount > RoutineViewModel.preview {
                    ShowAllLink(model.listedCount) { model.showsAll = true }
                }
            }
        } else if model.failure == nil {
            PageSection(RoutinesCopy.runs) {
                Text(RoutinesCopy.firstRun(routine)).font(Typography.body).foregroundStyle(Palette.secondaryText)
            }
        }
    }

    /// What stops it, fixed in its form; else its last run's failure, to try again.
    private func fix(_ routine: Routine) -> UI.Notice {
        let status = RoutinesCopy.status(routine.missing.isEmpty ? .failed : .cantRun)
        guard routine.missing.isEmpty else {
            return Notice(
                status.title, message: routine.missing.map(RoutinesCopy.missing).joined(separator: "\n"),
                systemImage: status.symbol, tone: status.tone,
                action: PageAction(RoutinesCopy.editEllipsis) { routines.edit(routine) })
        }
        return Notice(
            RoutinesCopy.failedTitle, message: routine.lastRun.map(RoutinesCopy.headline), systemImage: status.symbol,
            tone: status.tone, action: PageAction(SharedCopy.tryAgain) { Task { await routines.run(routine) } })
    }

    /// What its skill does and what the user added, then how it is set up.
    @ViewBuilder private func setUp(_ routine: Routine) -> some View {
        let skill = routines.skills.skills.first { $0.id == routine.skillId }
        let words = [skill?.purpose, routine.request].compactMap { $0 }.filter { !$0.isEmpty }
        if !words.isEmpty {
            PageSection(RoutinesCopy.whatItDoes) {
                Text(words.joined(separator: "\n\n"))
                    .font(Typography.body).foregroundStyle(Palette.primaryText).textSelection(.enabled)
            }
        }
        PageSection(RoutinesCopy.setup) {
            ContentCard {
                if let name = routine.skillName {
                    SkillFact(name: name, onOpen: skill.map { skill in { self.skill = .open(skill) } })
                }
                CardFact(RoutinesCopy.uses, RoutinesCopy.uses(routine.tools))
                CardFact(RoutinesCopy.notifyMe, RoutinesCopy.notify(routine.notify))
            }
        }
    }
}
