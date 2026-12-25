import Client
import SwiftUI
import UI

/// Agenda: Overview, To-dos, Calendar and People as one page's tabs, as a meeting's are. The page owns the tabs,
/// ＋ and the to-do form's pane on every tab, so the toolbar keeps its shape; a tab adds its filters and search.
struct AgendaView: View {
    /// The tab shown: the page's own state, set by a pick, as a meeting's tab is.
    @Binding var tab: AgendaTab
    let tabs: [AgendaTab]
    /// The to-do list ＋ adds to and the pane's form edits.
    let form: TodosViewModel
    let overview: OverviewViewModel
    @Bindable var todos: TodosViewModel
    let calendar: CalendarViewModel
    @Bindable var people: PeopleViewModel
    let record: (CalendarEvent, _ join: Bool) -> Void
    let openSettings: () -> Void
    /// Asks Roci about the names that aren't in People.
    let onReviewNames: () -> Void

    var body: some View {
        content
            .pageSurface(
                surface, query: query, perform: perform,
                accessory: tab == .calendar ? CalendarNavigation(model: calendar) : nil
            )
            .formPane(isOpen: Bindable(form).isFormOpen)
    }

    @ViewBuilder private var content: some View {
        switch tab {
        case .overview: overviewTab
        case .todos: todosTab
        case .calendar: calendarTab
        case .people: peopleTab
        }
    }

    private var overviewTab: OverviewView { OverviewView(model: overview, record: record) }
    private var todosTab: TodosView { TodosView(model: todos) }
    private var calendarTab: CalendarView { CalendarView(model: calendar, record: record, openSettings: openSettings) }
    private var peopleTab: PeopleView { PeopleView(model: people, onReview: onReviewNames) }

    /// Agenda's tabs over the shown tab's own chrome.
    private var surface: PageSurface {
        var surface =
            switch tab {
            case .overview: overviewTab.surface
            case .todos: todosTab.surface
            case .calendar: calendarTab.surface
            case .people: peopleTab.surface
            }
        surface.tabs = SurfaceTabs(tabs.map { .init($0.surfaceID, title: AgendaCopy.tab($0)) }, selected: tab.surfaceID)
        surface.create = SurfaceAction(Self.newTodo, title: TodosCopy.newTodo, systemImage: "plus")
        surface.pane = [.form]
        surface.search = surface.search ?? .off
        return surface
    }

    /// ＋ New To-do, by its id in the surface.
    private static let newTodo = "newTodo"

    /// The shown tab's search words, when it is searched.
    private var query: Binding<String>? {
        switch tab {
        case .todos: $todos.query
        case .people: $people.query
        default: nil
        }
    }

    private func perform(_ event: SurfaceEvent) {
        if case .tab(let id) = event, let picked = AgendaTab(surfaceID: id) { return tab = picked }
        if case .action(Self.newTodo) = event { return form.isFormOpen = true }
        switch tab {
        case .todos: todosTab.perform(event)
        case .people: peopleTab.perform(event)
        case .overview, .calendar: break
        }
    }
}
