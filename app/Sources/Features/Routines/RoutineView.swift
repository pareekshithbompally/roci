import Client
import SwiftUI
import UI

/// One routine on the detail's stack: its last result and the runs before; beside them, what it does.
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
            width: .wide, failure: model.failure ?? routines.failure, isLoading: model.isOpening, paging: model.paging
        ) {
            if let routine = model.routine {
                VStack(alignment: .leading, spacing: Layout.sectionGap) {
                    LoginOfferNotice()
                    SplitColumns {
                        lead(routine)
                    } aside: {
                        aside(routine)
                    }
                }
            }
        }
        .measuresWidthClass()
    }

    /// What it last found, or what it needs; then the runs before.
    @ViewBuilder private func lead(_ routine: Routine) -> some View {
        if model.needsFixing {
            PageSection(AgendaCopy.needsYou) { fix(routine) }
        } else if let latest = model.latest {
            PageSection(RoutinesCopy.latest) { LatestRunCard(run: latest) }
        } else if model.failure == nil {
            EmptyState(
                RoutinesCopy.noRuns, systemImage: RoutinesCopy.symbol(routine.trigger),
                message: RoutinesCopy.firstRun(routine),
                action: PageAction(RoutinesCopy.runNow) { Task { await routines.run(routine) } })
        }
        if model.listedCount > 0 {
            PageSection(model.latest == nil ? RoutinesCopy.runs : RoutinesCopy.earlierRuns, count: model.listedCount) {
                ForEach(model.listedRuns) { RunRow(run: $0) }
            } footer: {
                if !model.showsAll, model.listedCount > RoutineViewModel.preview {
                    ShowAllLink(model.listedCount) { model.showsAll = true }
                }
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

    /// What it was asked, and how it is set up.
    @ViewBuilder private func aside(_ routine: Routine) -> some View {
        let skill = routines.skills.skills.first { $0.id == routine.skillId }
        if let purpose = routine.request ?? skill?.description, !purpose.isEmpty {
            PageSection(RoutinesCopy.whatItDoes) {
                Text(purpose).font(Typography.body).foregroundStyle(Palette.primaryText).textSelection(.enabled)
            }
        }
        PageSection(RoutinesCopy.setUp) {
            VStack(alignment: .leading, spacing: Spacing.small) {
                HStack(alignment: .firstTextBaseline) {
                    CardFact(RoutinesCopy.skill, routine.skillName)
                    if let skill {
                        Button(RoutinesCopy.showSkill) { self.skill = .open(skill) }.buttonStyle(.textLink)
                    }
                }
                CardFact(RoutinesCopy.uses, RoutinesCopy.uses(routine.tools))
                CardFact(RoutinesCopy.notifyMe, RoutinesCopy.notify(routine.notify))
            }
        }
    }
}
