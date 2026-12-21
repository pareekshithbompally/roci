import SwiftUI

extension View {
    /// Draws the page's chrome from its surface; `query` holds a searched page's words, `perform` gets what was done.
    public func pageSurface(
        _ surface: PageSurface, query: Binding<String>? = nil, perform: @escaping (SurfaceEvent) -> Void
    ) -> some View {
        modifier(PageSurfaceDrawing(surface: surface, query: query, perform: perform, accessory: EmptyView?.none))
    }

    /// As `pageSurface(_:query:perform:)`, with `accessory`.
    public func pageSurface<Accessory: View>(
        _ surface: PageSurface, query: Binding<String>? = nil, perform: @escaping (SurfaceEvent) -> Void,
        @ViewBuilder accessory: () -> Accessory
    ) -> some View {
        modifier(PageSurfaceDrawing(surface: surface, query: query, perform: perform, accessory: accessory()))
    }

    /// As `pageSurface(_:query:perform:)`, with `accessory` when there is one (a tab's own controls).
    public func pageSurface<Accessory: View>(
        _ surface: PageSurface, query: Binding<String>? = nil, perform: @escaping (SurfaceEvent) -> Void,
        accessory: Accessory?
    ) -> some View {
        modifier(PageSurfaceDrawing(surface: surface, query: query, perform: perform, accessory: accessory))
    }
}

/// The one drawer of every page's chrome.
private struct PageSurfaceDrawing<Accessory: View>: ViewModifier {
    let surface: PageSurface
    let query: Binding<String>?
    let perform: (SurfaceEvent) -> Void
    /// Controls data can't describe, at the end of the actions' group; nil for none.
    let accessory: Accessory?
    @Environment(\.sidePane) private var sidePane
    @State private var isFinding = false

    func body(content: Content) -> some View {
        // Read here, where SwiftUI tracks it: the toolbar's items redraw only with this body (measured).
        let isPaneShowing = sidePane?.isShowing ?? false
        content
            .safeAreaInset(edge: .top, spacing: .zero) { findBar }
            .motion(Motion.quick, value: isFinding)
            .modifier(DockLayer(dock: surface.dock, sidePane: sidePane, perform: perform))
            .navigationSubtitle(surface.subtitle ?? "")
            .toolbar { toolbar(isPaneShowing: isPaneShowing) }
            .modifier(SearchFieldLayer(search: surface.search, query: query))
            .onChange(of: surface.pane, initial: true) { sidePane?.offer(surface.pane) }
    }

    @ToolbarContentBuilder private func toolbar(isPaneShowing: Bool) -> some ToolbarContent {
        if let tabs = surface.tabs {
            ToolbarItem(placement: .principal) { SurfaceTabsPicker(tabs: tabs, perform: perform) }
        }
        // The page's own actions in one group, one glass capsule; a document's Find ends it.
        if !surface.actions.isEmpty || findPrompt != nil || accessory != nil {
            ToolbarItemGroup {
                ForEach(surface.actions) { SurfaceActionView(action: $0, perform: perform) }
                if let accessory { accessory }
                if let findPrompt {
                    Button(findPrompt, systemImage: "magnifyingglass") {
                        if isFinding { closeFind() } else { isFinding = true }
                    }
                    .keyboardShortcut("f")
                    .help(findPrompt)
                }
            }
        }
        // The side pane's toggle last, set apart, as Apple places an inspector's.
        if !surface.pane.isEmpty {
            ToolbarSpacer(.fixed)
            ToolbarItem { SidePaneToggle(pane: sidePane, isShowing: isPaneShowing) }
        }
    }

    @ViewBuilder private var findBar: some View {
        if isFinding, case .find(let prompt, let position) = surface.search, let query {
            FindBar(prompt, query: query, position: position, onStep: { perform(.find(step: $0)) }, onClose: closeFind)
                .transition(.opacity)
        }
    }

    private var findPrompt: String? {
        guard case .find(let prompt, _) = surface.search else { return nil }
        return prompt
    }

    /// Puts the find bar away, its words with it.
    private func closeFind() {
        isFinding = false
        query?.wrappedValue = ""
    }

}

/// The page's dock, when it has one: its audio, its actions, and Ask opening the side pane.
private struct DockLayer: ViewModifier {
    let dock: SurfaceDock?
    let sidePane: SidePane?
    let perform: (SurfaceEvent) -> Void

    func body(content: Content) -> some View {
        if let dock {
            content.dock(
                audio: dock.audio.map(meetingDock),
                actions: dock.actions.map { action in
                    PageAction(action.title, glyph: action.systemImage.map(Glyph.symbol)) {
                        perform(.action(action.id))
                    }
                },
                isAsking: dock.hasAsk ? askBinding : nil, isReady: dock.isReady)
        } else {
            content
        }
    }

    private var askBinding: Binding<Bool> {
        Binding(get: { sidePane?.shown == .ask }, set: { sidePane?.show($0 ? .ask : nil) })
    }

    private func meetingDock(_ audio: SurfaceDock.Audio) -> MeetingDock {
        MeetingDock(
            audio.state, model: audio.model, onPause: { perform(.audio(.pause)) },
            onResume: { perform(.audio(.resume)) }, onStop: { perform(.audio(.stop)) },
            onSaveForLater: { perform(.audio(.saveForLater)) })
    }
}

/// A list's system search field at the toolbar's end.
private struct SearchFieldLayer: ViewModifier {
    let search: SurfaceSearch?
    let query: Binding<String>?

    func body(content: Content) -> some View {
        if case .field(let prompt) = search, let query {
            content.searchable(text: query, placement: .toolbar, prompt: prompt)
        } else {
            content
        }
    }
}

/// A page's or a pane's tabs: the system's segmented choice.
struct SurfaceTabsPicker: View {
    let tabs: SurfaceTabs
    let perform: (SurfaceEvent) -> Void

    var body: some View {
        Picker(selection: Binding(get: { tabs.selected }, set: { perform(.tab($0)) })) {
            ForEach(tabs.tabs) { Text($0.title).tag($0.id) }
        } label: {
            EmptyView()
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }
}

/// One of a page's or a pane's actions, drawn by its kind: a button, a toggle shown on or off, or a menu of sections.
struct SurfaceActionView: View {
    let action: SurfaceAction
    let perform: (SurfaceEvent) -> Void
    /// An item of a menu: a toggle is its checkmark there, a toolbar toggle elsewhere.
    var isInMenu = false

    var body: some View {
        Group {
            switch action.kind {
            case .button:
                // In the toolbar, the kit's icon button in its tone; in a menu, an item (red when destructive).
                if let image = action.systemImage, !isInMenu {
                    IconButton(image, help: action.title, tone: action.tone) { perform(.action(action.id)) }
                } else {
                    Button(role: action.tone == .destructive ? .destructive : nil) {
                        perform(.action(action.id))
                    } label: {
                        label
                    }
                }
            case .toggle(let isOn):
                let toggle = Toggle(isOn: Binding(get: { isOn }, set: { _ in perform(.action(action.id)) })) { label }
                if isInMenu { toggle } else { toggle.toggleStyle(.button) }
            case .menu(let sections):
                Menu {
                    ForEach(Array(sections.enumerated()), id: \.offset) { index, section in
                        if index > 0 { Divider() }
                        if let title = section.title {
                            Section(title) { items(section) }
                        } else {
                            items(section)
                        }
                    }
                } label: {
                    label
                }
            }
        }
        .disabled(!action.isEnabled)
        .keyboardShortcut(action.shortcut)
        .help(action.title)
    }

    private func items(_ section: SurfaceSection) -> some View {
        ForEach(section.items) { SurfaceActionView(action: $0, perform: perform, isInMenu: true) }
    }

    @ViewBuilder private var label: some View {
        if let image = action.systemImage {
            Label(action.title, systemImage: image).tint(Palette.primaryText)
        } else {
            Text(action.title)
        }
    }
}
