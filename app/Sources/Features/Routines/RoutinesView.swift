import Client
import SwiftUI
import UI

/// Every routine, the one that ran last first; ↑↓ move, Return opens, Delete asks first.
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
            actions: [
                .filters([show]),
                SurfaceAction(
                    Action.more.rawValue, title: RoutinesCopy.more, systemImage: "ellipsis",
                    kind: .menu([SurfaceSection(items: [pause])])),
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
            selected: model.show.surfaceID)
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
            columns: Self.columns, phase: model.phase,
            empty: ListNote(RoutinesCopy.title, systemImage: RoutinesCopy.symbol, message: RoutinesCopy.empty),
            noMatch: ListNote(RoutinesCopy.noMatch, systemImage: "magnifyingglass"), failure: model.failure,
            paging: model.paging, place: model.place
        ) {
            LoginOfferNotice()
            ForEach(model.items) { row($0) }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1)
            return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1)
            return .handled
        }
        .onKeyPress(.return) {
            guard let selected = model.selected else { return .ignored }
            open(selected)
            return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            Task { await model.askToDelete(selected) }
            return .handled
        }
    }

    /// Name, when and status always show; the last run goes first, then its result.
    private static let columns = ListColumns(
        name: RoutinesCopy.nameColumn, hasGlyph: true,
        columns: [
            .init(RoutinesCopy.whenColumn, width: Layout.listColumnBadge),
            .init(RoutinesCopy.resultColumn, width: nil, leaves: 2),
            .init(RoutinesCopy.lastRunColumn, width: Layout.listColumnRegular, leaves: 1),
            .init(RoutinesCopy.statusColumn, width: Layout.listColumnWide),
        ])

    private func row(_ routine: Routine) -> some View {
        ColumnRow(
            routine.name, columns: Self.columns, isSelected: model.selection.selectedId == routine.id
        ) {
            SymbolTile(RoutinesCopy.symbol(routine.trigger))
        } cells: {
            Text(RoutinesCopy.when(routine.trigger))
            Text(RoutinesCopy.lastResult(routine)).help(RoutinesCopy.lastResult(routine))
            Text(routine.lastRun.map { RoutinesCopy.when($0.createdAt) } ?? RoutinesCopy.none)
            RoutineBadge(status: routine.status)
        }
        .onTapGesture {
            model.select(routine.id)
            open(routine)
        }
        .contextMenu {
            ItemAction(RoutinesCopy.open, systemImage: "arrow.up.forward") { open(routine) }
            RoutineActions(routine: routine, model: model)
        }
        .accessibilityAddTraits(.isButton)
    }

    private func open(_ routine: Routine) {
        openDestination(.routine(id: routine.id))
    }
}

/// A routine's one status.
struct RoutineBadge: View {
    let status: RoutineStatus

    var body: some View {
        let words = RoutinesCopy.status(status)
        StatusBadge(words.title, tone: words.tone, systemImage: words.symbol)
    }
}

#Preview("Routines") {
    let system = PreviewSystemServices()
    Page(title: RoutinesCopy.title) {
        RoutinesView(model: RoutinesViewModel(client: MockClient.demo(), loginOffer: LoginOffer(system: system)))
    }
    .frame(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
}
