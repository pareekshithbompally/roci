import SwiftUI

/// A screen's chrome as data, drawn by `pageSurface` alike on every screen.
public struct PageSurface: Equatable {
    /// What heads an item's page (a person, a routine, a meeting); it names the page, so its subtitle stays empty.
    public var banner: PageBanner?
    /// The page's second line, as the window subtitle ("Mon, 14 Dec · 30 min", "101 files").
    public var subtitle: String?
    /// The page's views, as the segmented control in the toolbar's centre.
    public var tabs: SurfaceTabs?
    /// What narrows the page's list: one menu leading its actions, filled and named in the subtitle while one is on.
    public var filters: [SurfaceFilter]
    /// The page's own actions: one toolbar group, one glass capsule.
    public var actions: [SurfaceAction]
    /// The page's ⋯ menu; it ends that group on every page.
    public var more: SurfaceAction?
    /// What the page adds (＋), a toolbar button of its own.
    public var create: SurfaceAction?
    public var search: SurfaceSearch?
    public var dock: SurfaceDock?
    /// What the side pane can hold on this page; its toggle stands right before search while it has something to show.
    public var pane: Set<SurfacePane>

    public init(
        banner: PageBanner? = nil, subtitle: String? = nil, tabs: SurfaceTabs? = nil, filters: [SurfaceFilter] = [],
        actions: [SurfaceAction] = [], more: SurfaceAction? = nil, create: SurfaceAction? = nil,
        search: SurfaceSearch? = nil, dock: SurfaceDock? = nil, pane: Set<SurfacePane> = []
    ) {
        self.banner = banner
        self.subtitle = subtitle
        self.tabs = tabs
        self.filters = filters
        self.actions = actions
        self.more = more
        self.create = create
        self.search = search
        self.dock = dock
        self.pane = pane
    }

    /// The subtitle as drawn, led by the filters that are on: "Notes · 12 files".
    var narrowedSubtitle: String {
        (filters.compactMap(\.narrowedTo) + [subtitle].compactMap(\.self)).joined(separator: MenuOption.factSeparator)
    }

    /// The side pane can be opened at any time, not only by a form.
    var hasStandingPane: Bool { !pane.isDisjoint(with: SurfacePane.standing) }

    /// The toolbar's actions, the filter menu first.
    var toolbarActions: [SurfaceAction] { (filters.isEmpty ? [] : [.filters(filters)]) + actions }
}

/// What the person did on a surface, for its screen's one handler.
public enum SurfaceEvent: Equatable {
    case action(SurfaceAction.ID)
    case tab(SurfaceTabs.Tab.ID)
    /// The side pane's title, when it is a switcher: the item picked.
    case switcher(SurfaceTabs.Tab.ID)
    /// The find bar's next (+1) or previous (−1) match.
    case find(step: Int)
    case audio(AudioControl)
}

/// The recorder's own controls in the dock.
public enum AudioControl: Equatable {
    case pause, resume, stop, saveForLater
}

/// What the side pane holds: Ask (the page's chat), the page's form, or a chat's artifacts.
public enum SurfacePane: Hashable, Sendable {
    case ask, form, artifacts

    /// Those with something to show whenever they open, so a toggle can open them: a form shows only once asked for.
    static let standing: [SurfacePane] = [.ask, .artifacts]
}

/// One action of a page: a button, a toggle shown on or off, or a menu of sections.
public struct SurfaceAction: Identifiable, Equatable {
    public enum Kind: Equatable {
        case button
        case toggle(isOn: Bool)
        case menu([SurfaceSection])
    }

    public let id: String
    public let title: String
    public let systemImage: String?
    public let kind: Kind
    public let isEnabled: Bool
    /// The system's role: destructive for a delete, none otherwise.
    public let role: ButtonRole?
    public let shortcut: KeyboardShortcut?

    public init(
        _ id: String, title: String, systemImage: String? = nil, kind: Kind = .button, isEnabled: Bool = true,
        role: ButtonRole? = nil, shortcut: KeyboardShortcut? = nil
    ) {
        self.id = id
        self.title = title
        self.systemImage = systemImage
        self.kind = kind
        self.isEnabled = isEnabled
        self.role = role
        self.shortcut = shortcut
    }
}

/// A run of a menu's items between dividers; titled, it is a set of choices (a list's filter), one shown chosen.
public struct SurfaceSection: Equatable {
    public let title: String?
    public let items: [SurfaceAction]

    public init(_ title: String? = nil, items: [SurfaceAction]) {
        self.title = title
        self.items = items
    }
}

/// The page's views and the one shown.
public struct SurfaceTabs: Equatable {
    public struct Tab: Identifiable, Equatable {
        public let id: String
        public let title: String

        public init(_ id: String, title: String) {
            self.id = id
            self.title = title
        }
    }

    public let tabs: [Tab]
    public let selected: Tab.ID

    public init(_ tabs: [Tab], selected: Tab.ID) {
        self.tabs = tabs
        self.selected = selected
    }
}

/// How a page is searched, from one button that ends every toolbar (⌘F) and opens the find bar under it.
public enum SurfaceSearch: Equatable {
    /// A list, filtered as you type.
    case field(prompt: String)
    /// A document, its matches stepped through; `position` "3 of 12".
    case find(prompt: String, position: String?)
    /// Nothing to search on this tab, though others are: the button stays in its place, greyed.
    case off
}

/// The page's dock: its audio, and Ask when the page has a chat. What it adds is the toolbar's (`PageSurface.create`).
public struct SurfaceDock: Equatable {
    public var audio: Audio?
    public var hasAsk: Bool
    /// The page knows what its dock holds; until then it keeps its place unseen.
    public var isReady: Bool

    /// A meeting's recording: the recorder's pill or the player, with the speech model it names.
    public struct Audio: Equatable {
        public let state: MeetingDock.State
        public let model: ModelBadge?

        public init(_ state: MeetingDock.State, model: ModelBadge? = nil) {
            self.state = state
            self.model = model
        }
    }

    public init(audio: Audio? = nil, hasAsk: Bool = false, isReady: Bool = true) {
        self.audio = audio
        self.hasAsk = hasAsk
        self.isReady = isReady
    }
}

extension ModelBadge: Equatable {
    nonisolated public static func == (lhs: ModelBadge, rhs: ModelBadge) -> Bool {
        (lhs.logo, lhs.title, lhs.provider) == (rhs.logo, rhs.title, rhs.provider)
    }
}

/// A list's filter, as data: its title, its choices and the one chosen (Knowledge's Show, To-dos' Show).
public struct SurfaceFilter: Equatable {
    public struct Option: Equatable {
        public let id: String
        public let title: String

        public init(_ id: String, title: String) {
            self.id = id
            self.title = title
        }
    }

    public let id: String
    public let title: String
    public let options: [Option]
    public let selected: Option.ID
    /// The choice that narrows nothing; nil for a way of viewing (a list or a graph), which never does.
    public let standard: Option.ID?

    public init(_ id: String, title: String, options: [Option], selected: Option.ID, standard: Option.ID? = nil) {
        self.id = id
        self.title = title
        self.options = options
        self.selected = selected
        self.standard = standard
    }

    /// The choice's title while it narrows the list; nil on the standard one.
    var narrowedTo: String? {
        guard let standard, selected != standard else { return nil }
        return options.first { $0.id == selected }?.title
    }

    /// The option an action picked in this filter, when it is one of its.
    public func option(picked actionID: SurfaceAction.ID) -> Option.ID? {
        let prefix = id + "."
        return actionID.hasPrefix(prefix) ? String(actionID.dropFirst(prefix.count)) : nil
    }
}

extension SurfaceFilter.Option: Identifiable {}

extension SurfaceAction {
    /// A list's filter menu, as Mail and Finder show theirs: its symbol filled while one is on.
    static func filters(_ filters: [SurfaceFilter]) -> SurfaceAction {
        SurfaceAction(
            "filters", title: filters.map(\.title).joined(separator: MenuOption.factSeparator),
            systemImage: filters.contains { $0.narrowedTo != nil }
                ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease",
            kind: .menu(
                filters.map { filter in
                    SurfaceSection(
                        filter.title,
                        items: filter.options.map {
                            SurfaceAction(
                                "\(filter.id).\($0.id)", title: $0.title, kind: .toggle(isOn: $0.id == filter.selected))
                        })
                }))
    }
}
