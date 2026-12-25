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
    /// Controls data can't describe, after the page's actions; nil for none.
    let accessory: Accessory?
    @Environment(\.sidePane) private var sidePane
    @State private var isFinding = false
    /// How many tabs the page has room for beside its title and actions.
    @State private var tabsThatFit = Int.max
    /// How far the page's banner has scrolled away.
    @State private var bannerScroll = BannerScroll()

    func body(content: Content) -> some View {
        // Read here, where SwiftUI tracks it: the toolbar's items redraw only with this body (measured).
        let isPaneShowing = sidePane?.isShowing ?? false
        let isTitleInToolbar = bannerScroll.isTitleInToolbar
        let foldsTabs = (surface.tabs?.tabs.count ?? .zero) > tabsThatFit
        content
            .environment(\.pageBanner, surface.banner)
            .environment(\.bannerScroll, surface.banner == nil ? nil : bannerScroll)
            .background(alignment: .top) { if surface.banner != nil { BannerGround(scroll: bannerScroll) } }
            .safeAreaInset(edge: .top, spacing: .zero) { findBar }
            .motion(Motion.quick, value: isFinding)
            .modifier(DockLayer(dock: surface.dock, sidePane: sidePane, perform: perform))
            .navigationSubtitle(surface.narrowedSubtitle)
            .toolbar(removing: surface.banner == nil ? nil : .title)
            .toolbar {
                if let banner = surface.banner {
                    ToolbarItem(placement: .navigation) {
                        BannerToolbarTitle(title: banner.title, isShown: isTitleInToolbar, isShort: foldsTabs)
                    }
                    .sharedBackgroundVisibility(.hidden)
                    // With the system's title gone, only this keeps the actions at the window's edge.
                    if surface.tabs == nil { ToolbarSpacer(.flexible) }
                }
                toolbar(isPaneShowing: isPaneShowing, foldsTabs: foldsTabs)
            }
            .modifier(SearchFieldLayer(prompt: fieldPrompt, query: query))
            .onGeometryChange(for: CGFloat.self) {
                $0.frame(in: .global).minX
            } action: {
                sidePane?.sidebarResized(to: $0)
            }
            .onGeometryChange(for: Int.self) {
                // With the sidebar hidden, the window's own buttons stand over the page too.
                let controls = $0.frame(in: .global).minX > .zero ? .zero : Layout.windowControlsRoom
                return Int(max($0.size.width - Layout.toolbarRoom - controls, .zero) / Layout.tabRoom)
            } action: {
                tabsThatFit = $0
            }
            .onChange(of: surface.pane, initial: true) { sidePane?.offer(surface.pane) }
    }

    @ToolbarContentBuilder private func toolbar(isPaneShowing: Bool, foldsTabs: Bool) -> some ToolbarContent {
        if let tabs = surface.tabs {
            ToolbarItem(placement: .principal) {
                SurfaceTabsPicker(tabs: tabs, isFolded: foldsTabs, perform: perform)
            }
        }
        // One order on every page, one glass capsule: the filter, the page's actions and controls, Find, then ⋯.
        if !surface.toolbarActions.isEmpty || accessory != nil || findPrompt != nil || surface.more != nil {
            ToolbarItemGroup {
                ForEach(surface.toolbarActions) { SurfaceActionView(action: $0, perform: perform) }
                if let accessory { accessory.systemIcons() }
                if let findPrompt {
                    Button(findPrompt, systemImage: "magnifyingglass") {
                        if isFinding { closeFind() } else { isFinding = true }
                    }
                    .systemIcons()
                    .keyboardShortcut("f")
                    .help(findPrompt)
                }
                if let more = surface.more { SurfaceActionView(action: more, perform: perform) }
            }
        }
        // What the page adds, set apart from what acts on it.
        if let create = surface.create {
            ToolbarSpacer(.fixed)
            ToolbarItem { SurfaceActionView(action: create, perform: perform) }
        }
        // The side pane's toggle last, set apart, as Apple places an inspector's; an open form has it to close by.
        if surface.hasStandingPane || isPaneShowing {
            ToolbarSpacer(.fixed)
            ToolbarItem { SidePaneToggle(pane: sidePane, isShowing: isPaneShowing) }
        }
    }

    @ViewBuilder private var findBar: some View {
        if isFinding, let findPrompt, let query {
            FindBar(findPrompt, query: query, position: position, onStep: step, onClose: closeFind)
                .transition(.opacity)
        }
    }

    /// The toolbar's own field, only where no side pane can open: macOS keeps the field at the window's edge, over the pane.
    private var fieldPrompt: String? {
        guard case .field(let prompt) = surface.search, surface.pane.isEmpty else { return nil }
        return prompt
    }

    /// The find bar's prompt: a document's, or a list's on a page with a side pane.
    private var findPrompt: String? {
        switch surface.search {
        case .find(let prompt, _): prompt
        case .field(let prompt): surface.pane.isEmpty ? nil : prompt
        case nil: nil
        }
    }

    private var position: String? {
        if case .find(_, let position) = surface.search { position } else { nil }
    }

    /// Steps through a document's matches; a list has none to step through.
    private var step: ((Int) -> Void)? {
        guard case .find = surface.search else { return nil }
        return { perform(.find(step: $0)) }
    }

    /// Puts the find bar away, its words with it.
    private func closeFind() {
        isFinding = false
        query?.wrappedValue = ""
    }

}

/// The page's dock, when it has one: its audio, and Ask opening the side pane.
private struct DockLayer: ViewModifier {
    let dock: SurfaceDock?
    let sidePane: SidePane?
    let perform: (SurfaceEvent) -> Void

    func body(content: Content) -> some View {
        if let dock {
            content.dock(
                audio: dock.audio.map(meetingDock),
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
    let prompt: String?
    let query: Binding<String>?

    func body(content: Content) -> some View {
        if let prompt, let query {
            content.searchable(text: query, placement: .toolbar, prompt: prompt)
        } else {
            content
        }
    }
}

/// A page's or a pane's tabs: the system's segmented choice; a page too narrow for it has a menu of them.
struct SurfaceTabsPicker: View {
    let tabs: SurfaceTabs
    var isFolded = false
    let perform: (SurfaceEvent) -> Void

    var body: some View {
        if isFolded { picker.pickerStyle(.menu) } else { picker.pickerStyle(.segmented) }
    }

    private var picker: some View {
        Picker(selection: Binding(get: { tabs.selected }, set: { perform(.tab($0)) })) {
            ForEach(tabs.tabs) { Text($0.title).tag($0.id) }
        } label: {
            Text("View")
        }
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
                // The system's own button, so every toolbar glyph and its glass are the size macOS gives them.
                Button(role: action.role) {
                    perform(.action(action.id))
                } label: {
                    label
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
                .menuIndicator(isInMenu || action.systemImage == nil ? .automatic : .hidden)
            }
        }
        .systemIcons()
        .disabled(!action.isEnabled)
        .keyboardShortcut(action.shortcut)
        .help(action.title)
    }

    private func items(_ section: SurfaceSection) -> some View {
        ForEach(section.items) { SurfaceActionView(action: $0, perform: perform, isInMenu: true) }
    }

    @ViewBuilder private var label: some View {
        if let image = action.systemImage {
            Label(action.title, systemImage: image)
        } else {
            Text(action.title)
        }
    }
}
