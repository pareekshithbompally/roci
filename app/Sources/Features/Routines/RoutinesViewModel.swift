import Client
import Foundation
import Observation
import UI

/// Routines' list, its form and every action on a routine, wherever it is offered.
@Observable @MainActor
public final class RoutinesViewModel {
    typealias Listed = PagedList<Routine, String, Int>

    /// A routine asked about before it is deleted, with what goes with it.
    struct Deleting: Identifiable {
        let routine: Routine
        let contents: RoutineContents
        var id: String { routine.id }
    }

    /// Where its list was left.
    let place = PagePlace()
    private let client: any BackendClient
    /// The skills the form picks from, and the sheet a routine's skill opens in.
    let skills: SkillsViewModel
    let loginOffer: LoginOffer
    /// The routines `show` and the search pick, by section, a page at a time.
    private let list: Listed
    public var query = "" {
        didSet { if query != oldValue { scheduleSearch() } }
    }
    public var show = RoutinesShow.all {
        didSet { if show != oldValue { Task { await reopen() } } }
    }
    private let typing = TypingPause()
    /// The row the keys act on.
    private(set) var selection = ListSelection()
    public private(set) var next: NextRoutineRun?
    public private(set) var isPaused = false
    /// The last failed action, over the list or the page it was asked on.
    public var failure: String?
    var deleting: Deleting?
    private var listening: Task<Void, Never>?

    // The form's fields; kept while the pane closes, so the form never reads a draft that's gone.
    var draft = RoutineFormDraft()
    private var formOpen = false
    private(set) var isSaving = false
    /// Why the last Save was refused, in the form.
    private(set) var formFailure: String?
    /// The skill read or added over the form.
    var skillSheet: SkillSheet.Target?
    /// The skills there were when it opened, to tell which one was added.
    private var knownSkills: Set<String> = []
    private(set) var tools = RoutineTools()
    private(set) var models = ModelChoices(groups: [])

    public init(client: any BackendClient, loginOffer: LoginOffer) {
        self.client = client
        self.loginOffer = loginOffer
        skills = SkillsViewModel(client: client)
        list = Listed(failure: RoutinesCopy.loadFailed, fetch: Self.pages(client, query: "", show: .all))
    }

    private static func pages(_ client: any BackendClient, query: String, show: RoutinesShow) -> Listed.Fetch {
        { after, limit in
            let page = try await client.searchRoutines(query: query, show: show, after: after, limit: limit)
            // A search says how many it has read so far.
            let total = after == nil && query.isEmpty ? try await client.countRoutines(show: show) : nil
            return .init(items: page.routines, next: page.next, summary: total)
        }
    }

    private var words: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isNarrowed: Bool { show != .all || !words.isEmpty }

    var items: [Routine] { list.items }

    /// The rows under their sections, in Rust's section order.
    var groups: [(section: RoutineSection, routines: [Routine])] {
        let bySection = Dictionary(grouping: items, by: \.section)
        return RoutineSection.allCases.compactMap { section in bySection[section].map { (section, $0) } }
    }

    var phase: ListPhase { list.phase(matching: isNarrowed) }
    var paging: Paging { list.paging(matching: isNarrowed) }

    var subtitle: String {
        let isSearching = !words.isEmpty
        return RoutinesCopy.subtitle(
            isSearching ? list.items.count : list.summary ?? 0, more: isSearching && list.hasMore, isPaused: isPaused,
            next: next)
    }

    /// Memory pressure: the list cut back to its first page.
    func trimToFirstPage() {
        list.trimToFirstPage()
    }

    /// Loads the first page, then once for each burst of changes.
    public func load() async {
        await reload()
        // Read before the form opens, so it never shows a choice it can't name; opening it reads them again.
        await loadChoices()
        guard listening == nil else { return }
        let changes = client.changes(\.changesRoutines)
        listening = Task { [weak self] in
            for await _ in changes {
                await self?.reload()
                try? await Task.sleep(for: Motion.saveDebounce)
            }
        }
    }

    private func reload() async {
        // Read afresh: a change can move a routine to another section, across pages a refresh would keep.
        await reopen()
        next = try? await client.getNextRoutineRun()
        if let settings = try? await client.getRoutineSettings() { isPaused = settings.paused }
    }

    private func scheduleSearch() {
        typing.restart { [weak self] in await self?.reopen() }
    }

    /// The list for the search and the Show menu as they are now.
    private func reopen() async {
        await list.load(Self.pages(client, query: words, show: show))
    }

    func select(_ id: String) { selection.select(id) }
    func move(_ step: Int) { selection.move(step, in: items.map(\.id)) }
    var selected: Routine? { items.first { $0.id == selection.selectedId } }

    // MARK: Actions

    func run(_ routine: Routine) async {
        await attempt { _ = try await self.client.runRoutine(id: routine.id) }
    }

    func setEnabled(_ routine: Routine, _ enabled: Bool) async {
        let saved = await attempt { try await self.client.setRoutineEnabled(id: routine.id, enabled: enabled) }
        if saved, enabled { loginOffer.offer() }
    }

    func setPaused(_ paused: Bool) async {
        await attempt { try await self.client.updateRoutineSettings(.setPaused(paused)) }
    }

    /// Counts what would go, then asks.
    func askToDelete(_ routine: Routine) async {
        await attempt {
            let contents = try await self.client.countRoutineContents(id: routine.id)
            self.deleting = Deleting(routine: routine, contents: contents)
        }
    }

    func delete(_ routine: Routine) async {
        await attempt { try await self.client.deleteRoutine(id: routine.id) }
        selection.forget(routine.id)
    }

    /// Whether `work` went through; its failure shows over the page.
    @discardableResult
    private func attempt(_ work: () async throws -> Void) async -> Bool {
        do {
            try await work()
            failure = nil
            return true
        } catch {
            failure = (error as? ClientError)?.text ?? error.localizedDescription
            return false
        }
    }

    // MARK: The form

    /// The form is open in the side pane (`formPane`); opening it from ＋ starts a new routine.
    var isFormOpen: Bool {
        get { formOpen }
        set { if newValue { openForm(RoutineFormDraft()) } else { formOpen = false } }
    }

    func edit(_ routine: Routine) {
        openForm(RoutineFormDraft(routine))
    }

    private func openForm(_ draft: RoutineFormDraft) {
        self.draft = draft
        formFailure = nil
        formOpen = true
        Task { await loadChoices() }
    }

    /// What the form offers now: skills, tools and models.
    private func loadChoices() async {
        async let skills: Void = skills.load()
        async let tools = client.listRoutineTools()
        async let models = client.listModelChoices(.chat)
        self.tools = (try? await tools) ?? self.tools
        self.models = (try? await models) ?? self.models
        await skills
    }

    var chosenSkill: Skill? { skills.skills.first { $0.id == draft.skillId } }

    /// The skills that can run, and the one it has even when that is turned off.
    var offeredSkills: [Skill] { skills.skills.filter { $0.enabled || $0.id == draft.skillId } }

    func openSkill(_ target: SkillSheet.Target) {
        knownSkills = Set(skills.skills.map(\.id))
        skillSheet = target
    }

    /// Closes the skill's sheet: a skill added there is the routine's now, and one deleted there no longer is.
    func closeSkill() {
        skillSheet = nil
        if let added = skills.skills.first(where: { !knownSkills.contains($0.id) }) {
            draft.skillId = added.id
        } else if chosenSkill == nil {
            draft.skillId = nil
        }
    }

    func saveDraft() async {
        guard let saved = draft.saved, !isSaving else { return }
        isSaving = true
        defer { isSaving = false }
        do {
            _ = try await client.saveRoutine(saved)
            formOpen = false
            if draft.isNew { loginOffer.offer() }
        } catch {
            formFailure = (error as? ClientError)?.text ?? error.localizedDescription
        }
    }
}

extension AppEvent {
    /// Routines, their runs, or what they need to run may have changed.
    nonisolated var changesRoutines: Bool {
        switch self {
        case .routinesChanged, .runChanged, .skillsChanged, .mcpServerUpdated, .calendarChanged,
            .settingChanged(.routines), .lagged:
            true
        default: false
        }
    }
}
