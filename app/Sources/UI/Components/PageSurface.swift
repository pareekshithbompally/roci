import SwiftUI

/// A screen's chrome as data, drawn by `pageSurface` alike on every screen.
public struct PageSurface: Equatable {
    /// The page's second line, as the window subtitle ("Mon, 14 Dec · 30 min", "101 files").
    public var subtitle: String?
    /// The page's views, as the segmented control in the toolbar's centre; a section's tabs (`sectionTabs`) take its place.
    public var tabs: SurfaceTabs?
    /// The page's own actions: one toolbar group, one glass capsule.
    public var actions: [SurfaceAction]
    public var search: SurfaceSearch?
    public var dock: SurfaceDock?
    /// What the side pane can hold on this page; its toggle ends the toolbar when it can hold anything.
    public var pane: Set<SurfacePane>

    public init(
        subtitle: String? = nil, tabs: SurfaceTabs? = nil, actions: [SurfaceAction] = [], search: SurfaceSearch? = nil,
        dock: SurfaceDock? = nil, pane: Set<SurfacePane> = []
    ) {
        self.subtitle = subtitle
        self.tabs = tabs
        self.actions = actions
        self.search = search
        self.dock = dock
        self.pane = pane
    }
}

/// What the person did on a surface, for its screen's one handler.
public enum SurfaceEvent: Equatable {
    case action(SurfaceAction.ID)
    case tab(SurfaceTabs.Tab.ID)
    /// The find bar's next (+1) or previous (−1) match.
    case find(step: Int)
    case audio(AudioControl)
}

/// The recorder's own controls in the dock.
public enum AudioControl: Equatable {
    case pause, resume, stop, saveForLater
}

/// What the side pane holds: Ask (the page's chat) or the page's form.
public enum SurfacePane: Hashable, Sendable {
    case ask, form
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
    /// What it does, as `IconButton` tones it: neutral, accent (a positive step, a mode that is on), destructive.
    public let tone: IconButton.Tone
    public let shortcut: KeyboardShortcut?

    public init(
        _ id: String, title: String, systemImage: String? = nil, kind: Kind = .button, isEnabled: Bool = true,
        tone: IconButton.Tone = .neutral, shortcut: KeyboardShortcut? = nil
    ) {
        self.id = id
        self.title = title
        self.systemImage = systemImage
        self.kind = kind
        self.isEnabled = isEnabled
        self.tone = tone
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

/// The tabs the screens of one sidebar row share (Agenda): each of them shows these, and a pick opens that screen.
public struct SectionTabs {
    public let tabs: SurfaceTabs
    public let select: (SurfaceTabs.Tab.ID) -> Void

    public init(_ tabs: SurfaceTabs, select: @escaping (SurfaceTabs.Tab.ID) -> Void) {
        self.tabs = tabs
        self.select = select
    }
}

extension EnvironmentValues {
    /// Set by the shell over a sidebar row's screens; a page never has tabs of its own beside these.
    @Entry public var sectionTabs: SectionTabs?
}

/// How a page is searched: a list filtered as you type, or a document's matches stepped through.
public enum SurfaceSearch: Equatable {
    /// The system search field at the toolbar's end.
    case field(prompt: String)
    /// A find button in the page's group opening the find bar under the toolbar; `position` "3 of 12".
    case find(prompt: String, position: String?)
}

/// The page's dock: its audio, its own actions beside Ask, and Ask when the page has a chat.
public struct SurfaceDock: Equatable {
    public var audio: Audio?
    public var actions: [SurfaceAction]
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

    public init(audio: Audio? = nil, actions: [SurfaceAction] = [], hasAsk: Bool = false, isReady: Bool = true) {
        self.audio = audio
        self.actions = actions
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

    public init(_ id: String, title: String, options: [Option], selected: Option.ID) {
        self.id = id
        self.title = title
        self.options = options
        self.selected = selected
    }

    /// The option an action picked in this filter, when it is one of its.
    public func option(picked actionID: SurfaceAction.ID) -> Option.ID? {
        let prefix = id + "."
        return actionID.hasPrefix(prefix) ? String(actionID.dropFirst(prefix.count)) : nil
    }
}

extension SurfaceFilter.Option: Identifiable {}

extension SurfaceAction {
    /// A list's filter menu, as Mail and Finder show theirs.
    @MainActor public static func filters(_ filters: [SurfaceFilter]) -> SurfaceAction {
        SurfaceAction(
            "filters", title: filters.map(\.title).joined(separator: MenuOption.factSeparator),
            systemImage: "line.3.horizontal.decrease",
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
