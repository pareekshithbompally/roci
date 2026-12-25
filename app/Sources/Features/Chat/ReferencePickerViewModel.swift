import Client
import Foundation
import Observation
import UI

/// One row "@" offers: a thing to use, or a group that opens.
enum ReferenceOption: ResultItem, Hashable, Sendable {
    case use(ReferenceRow, in: ReferenceGroup)
    case open(ReferenceGroup)

    var id: String {
        switch self {
        case .use(let row, let group): "\(group):\(row.reference.kind):\(row.reference.id)"
        case .open(let group): "\(group)"
        }
    }

    var title: String {
        switch self {
        case .use(let row, _): row.reference.label
        case .open(let group): group.title
        }
    }

    var titleRanges: [Range<Int>] {
        if case .use(let row, _) = self { row.labelRanges.map(\.bytes) } else { [] }
    }

    var note: String? {
        if case .use(let row, _) = self { row.note } else { nil }
    }

    var systemImage: String {
        switch self {
        case .use(let row, _): row.shown.symbol
        case .open(let group): group.symbol
        }
    }

    var isEnabled: Bool {
        if case .use(let row, _) = self { !row.state.isUnusable } else { true }
    }

    /// The title it is listed under.
    fileprivate var heading: String {
        switch self {
        case .use(_, let group): group.title
        case .open: String(localized: "Browse")
        }
    }
}

/// What the composer's "@" (or a leading "/") offers for the word being typed: Rust's rows, and which is highlighted.
@Observable @MainActor
public final class ReferencePickerViewModel {
    /// What taking an option asks of the composer.
    enum Outcome: Equatable {
        /// Put this in place of the word at `range`.
        case insert(TextToken, range: NSRange)
        case setUp(SettingsPane)
    }

    /// The word being typed; nil while the caret is in none.
    var word: TypedWord? {
        didSet { if word != oldValue { follow(from: oldValue) } }
    }
    var selection: ReferenceOption.ID?
    /// The chat it is for, which isn't offered to itself; nil for a new one.
    var chatId: String?
    @ObservationIgnored var onOutcome: (Outcome) -> Void = { _ in }

    /// The rows, and the group they are inside of.
    private var found = ReferencePickerViewModel.makeList()
    /// The group asked for: the rows shown are the last answer's until its own are in.
    private var openGroup: ReferenceGroup?
    /// Closed for this word: until another is typed, or a click puts the caret back in it.
    private var isDismissed = false
    /// Words nothing matches: longer ones needn't be looked up.
    @ObservationIgnored private var missed: String?
    /// Counts reads, so only the newest one's answer is acted on.
    @ObservationIgnored private var reads = 0
    @ObservationIgnored private(set) var isReading = false
    /// What Return does if the read under way finds nothing: it was pressed before the rows were in.
    @ObservationIgnored private var heldReturn: (() -> Void)?
    private let client: any BackendClient

    init(client: any BackendClient) {
        self.client = client
    }

    // MARK: What it shows

    /// It is up: past its first read, and not closed by a space after words that match nothing.
    var isShown: Bool {
        guard let word, !isDismissed else { return false }
        return switch phase {
        case .firstLoad: false
        case .noMatch: !word.query.contains(where: \.isWhitespace)
        default: true
        }
    }

    var phase: ListPhase { found.phase(matching: !query.isEmpty) }
    var paging: Paging { found.paging(matching: !query.isEmpty) }
    var query: String { word?.query.trimmingCharacters(in: .whitespaces) ?? "" }

    /// The group whose rows are shown; nil for all of them.
    var shownGroup: ReferenceGroup? { found.summary ?? nil }

    /// "/" only ever offers skills: there is nothing to go back to.
    var canGoBack: Bool { shownGroup != nil && word?.trigger == Self.anything }

    var groups: [ResultGroup<ReferenceOption>] {
        guard shownGroup == nil else { return [ResultGroup(title: nil, items: found.items)] }
        var headings: [String] = []
        for option in found.items where !headings.contains(option.heading) { headings.append(option.heading) }
        return headings.map { heading in
            ResultGroup(title: heading, items: found.items.filter { $0.heading == heading })
        }
    }

    // MARK: Keys and clicks

    /// Moves the highlight, or goes into or out of a group; false leaves the key to the text.
    func take(_ key: TokenFieldKey) -> Bool {
        guard isShown || key == .cancel else { return false }
        switch key {
        case .up: selection = ResultGroup.move(selection, by: -1, in: groups)
        case .down: selection = ResultGroup.move(selection, by: 1, in: groups)
        case .right:
            guard case .open? = highlighted, let highlighted else { return false }
            choose(highlighted)
        case .left:
            guard canGoBack, query.isEmpty else { return false }
            goBack()
        case .accept, .complete: accept {}
        case .cancel: return stepBack()
        }
        return true
    }

    /// Return: takes the highlighted option, once what is typed has been read; `otherwise` where there is none.
    func accept(otherwise: @escaping () -> Void) {
        guard word != nil, !isDismissed else { return otherwise() }
        if isReading {
            heldReturn = otherwise
        } else if isShown, let highlighted {
            choose(highlighted)
        } else {
            otherwise()
        }
    }

    func choose(_ option: ReferenceOption) {
        switch option {
        case .open(let group): show(group)
        case .use(let row, _):
            guard let word else { return }
            if let pane = row.state.pane {
                close()
                onOutcome(.setUp(pane))
            } else {
                onOutcome(.insert(row.shown.token, range: word.range))
            }
        }
    }

    func goBack() { show(nil) }

    /// Reads again after a failure.
    func retry() { read() }

    /// Closes it; the words stay as they are.
    func close() {
        isDismissed = true
        heldReturn = nil
    }

    /// A click put the caret back in the word it was closed for: it starts afresh.
    func reopen() {
        guard isDismissed, word != nil else { return }
        restart()
        read()
    }

    /// Esc: out of a group, then closed; false when there is nothing to close, though its rows may still be on their way.
    private func stepBack() -> Bool {
        guard word != nil, !isDismissed, isShown || isReading else { return false }
        heldReturn = nil
        if openGroup != nil, word?.trigger == Self.anything { goBack() } else { close() }
        return true
    }

    private var highlighted: ReferenceOption? {
        if case .failed = phase { return nil }
        return ResultGroup.item(selection, in: groups)
    }

    // MARK: Reading

    private static let anything: Character = "@"

    private static func makeList() -> PagedList<ReferenceOption, Int, ReferenceGroup?> {
        PagedList(failure: String(localized: "Couldn’t read your meetings and files."))
    }

    /// Another word starts afresh; the same one, typed on, is read again.
    private func follow(from old: TypedWord?) {
        let isSame = word?.trigger == old?.trigger && word?.range.location == old?.range.location
        if !isSame { restart() }
        guard let word, !isDismissed else { return }
        if let missed, word.query.hasPrefix(missed) { return }
        read()
    }

    private func restart() {
        found = Self.makeList()
        openGroup = word?.trigger == Self.anything ? nil : .skills
        (isDismissed, missed, heldReturn) = (false, nil, nil)
    }

    private func show(_ group: ReferenceGroup?) {
        openGroup = group
        read()
    }

    private func read() {
        guard let words = word?.query else { return }
        reads += 1
        (isReading, missed) = (true, nil)
        let (list, group, chatId, read) = (found, openGroup, chatId, reads)
        Task { [client] in
            await list.load { skip, _ in
                let page = try await client.findReferences(
                    words: words, group: group, chatId: chatId, skip: skip ?? 0)
                return Self.makeOptions(page, group: group, after: skip ?? 0)
            }
            if read == reads { finish(words) }
        }
    }

    private static func makeOptions(
        _ page: ReferencePage, group: ReferenceGroup?, after skip: Int
    ) -> PagedList<ReferenceOption, Int, ReferenceGroup?>.Page {
        let options = page.sections.flatMap { section -> [ReferenceOption] in
            // Only a group's name was sent: it is offered to open.
            guard group != nil || !section.rows.isEmpty else { return [.open(section.group)] }
            return section.rows.map { .use($0, in: section.group) }
        }
        return .init(items: options, next: page.hasMore ? skip + options.count : nil, summary: .some(group))
    }

    private func finish(_ words: String) {
        isReading = false
        missed = phase == .noMatch ? words : nil
        selection = ResultGroup.item(nil, in: groups)?.id
        guard let held = heldReturn else { return }
        heldReturn = nil
        accept(otherwise: held)
    }
}
