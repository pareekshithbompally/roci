import Client
import SwiftUI
import UI

/// Every routine in Rust's sections, in each the one that ran last first; ↑↓ move, Return opens, Delete asks first.
struct RoutinesView: View {
    @Bindable var model: RoutinesViewModel
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        content
            .pageSurface(surface, query: $model.query, perform: perform)
            .formPane(isOpen: $model.isFormOpen)
            .modifier(RoutineDeleteConfirmation(model: model))
            .task { await model.load() }
    }

    /// The page's chrome: the count and what runs next, Show, ⋯, search, ＋ in the dock and the form's pane.
    private var surface: PageSurface {
        let pause = SurfaceAction(
            Action.pause.rawValue, title: model.isPaused ? RoutinesCopy.resumeAll : RoutinesCopy.pauseAll)
        return PageSurface(
            subtitle: model.subtitle,
            filters: [show],
            actions: [
                SurfaceAction(
                    Action.more.rawValue, title: RoutinesCopy.more, systemImage: "ellipsis",
                    kind: .menu([SurfaceSection(items: [pause])]))
            ],
            search: .field(prompt: RoutinesCopy.search),
            dock: SurfaceDock(actions: [
                SurfaceAction(Action.new.rawValue, title: RoutinesCopy.new, systemImage: "plus")
            ]),
            pane: [.form])
    }

    private var show: SurfaceFilter {
        SurfaceFilter(
            "show", title: RoutinesCopy.showLabel,
            options: RoutinesShow.allCases.map { .init($0.surfaceID, title: RoutinesCopy.show($0)) },
            selected: model.show.surfaceID, standard: RoutinesShow.all.surfaceID)
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case more, pause, new
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event else { return }
        switch Action(rawValue: id) {
        case .new: model.isFormOpen = true
        case .pause: Task { await model.setPaused(!model.isPaused) }
        case .more: break
        case nil:
            if let picked = show.option(picked: id).flatMap(RoutinesShow.init(surfaceID:)) { model.show = picked }
        }
    }

    private var content: some View {
        ListPage(
            phase: model.phase,
            empty: ListNote(RoutinesCopy.title, systemImage: RoutinesCopy.symbol, message: RoutinesCopy.empty),
            noMatch: ListNote(RoutinesCopy.noMatch, systemImage: "magnifyingglass"), failure: model.failure,
            paging: model.paging, place: model.place
        ) {
            LoginOfferNotice()
            ForEach(model.groups, id: \.section) { group in
                PageGroup(RoutinesCopy.section(group.section)) {
                    ForEach(group.routines) { row($0) }
                }
            }
        }
        .listKeys(
            model.selected, move: model.move, open: open,
            delete: { routine in Task { await model.askToDelete(routine) } }
        )
    }

    private func row(_ routine: Routine) -> some View {
        ItemRow(
            routine.name, systemImage: RoutinesCopy.symbol(routine.trigger), context: RoutinesCopy.lastResult(routine),
            fact: fact(routine), when: routine.lastRun.map { RoutinesCopy.when($0.createdAt) },
            isSelected: model.selection.selectedId == routine.id, share: .even
        )
        .help(RoutinesCopy.lastResult(routine) ?? "")
        .onTapGesture {
            model.select(routine.id)
            open(routine)
        }
        .contextMenu {
            ItemAction(SharedCopy.open, systemImage: "arrow.up.forward") { open(routine) }
            RoutineActions(routine: routine, model: model)
        }
        .accessibilityAddTraits(.isButton)
    }

    /// Its schedule while it is on and well, else how it stands.
    private func fact(_ routine: Routine) -> RowFact {
        guard routine.status != .on else { return .text(RoutinesCopy.when(routine.trigger)) }
        let words = RoutinesCopy.status(routine.status)
        return .state(words.title, tone: words.tone, systemImage: words.symbol)
    }

    private func open(_ routine: Routine) {
        openDestination(.routine(id: routine.id))
    }
}

#Preview("Routines") {
    let system = PreviewSystemServices()
    Page(title: RoutinesCopy.title) {
        RoutinesView(model: RoutinesViewModel(client: MockClient.demo(), loginOffer: LoginOffer(system: system)))
    }
    .frame(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
}
