import SwiftUI

/// The side pane's top row, as data: its title, its tabs and its actions. The kit draws it; no feature draws a toolbar.
public struct PaneBar: Equatable {
    public enum Title: Equatable {
        case text(String)
        /// The title as a control: a pop-up of what the pane can show, the one shown picked.
        case switcher(SurfaceTabs)
    }

    public var title: Title?
    public var tabs: SurfaceTabs?
    public var actions: [SurfaceAction]

    public init(title: Title? = nil, tabs: SurfaceTabs? = nil, actions: [SurfaceAction] = []) {
        self.title = title
        self.tabs = tabs
        self.actions = actions
    }
}

/// The side pane's width, the one rule: a range to drag in, opening where it was `dragged`, else at its share of the window.
struct PaneWidth: Equatable {
    let min: CGFloat
    let ideal: CGFloat
    let max: CGFloat

    /// The page beside it keeps the room it needs: a quarter of the window for an artifact's chat, a dock's for any other.
    init(_ pane: SurfacePane?, window: CGFloat, sidebar: CGFloat, dragged: CGFloat?) {
        let widths = Layout.paneWidths
        let first = Swift.min(Swift.max((window * Layout.paneShare).rounded(), widths.lowerBound), widths.upperBound)
        let page = pane == .artifacts ? window * Layout.artifactChatShare : Layout.pageMinWidth
        min = widths.lowerBound
        max = Swift.max((window - sidebar - page).rounded(.down), first)
        ideal = Swift.min(Swift.max(dragged ?? first, min), max)
    }
}

/// The window's side pane: what it holds and what the page on screen offers. The shell owns it; pages ask it.
@Observable @MainActor
public final class SidePane {
    public private(set) var shown: SurfacePane?
    public private(set) var offered: Set<SurfacePane> = []
    /// What is drawn: what is shown, and what was while the pane slides shut.
    private(set) var drawn: SurfacePane?
    /// How wide it opens, and the range the person drags it in.
    private(set) var width = PaneWidth(nil, window: Layout.windowWidth, sidebar: .zero, dragged: nil)
    /// Counts drags refused on a page with no pane; the host reads it, as only a redraw makes macOS shut the pane again.
    private(set) var refusals = 0
    private let defaults: UserDefaults
    @ObservationIgnored private var windowWidth = Layout.windowWidth
    @ObservationIgnored private var sidebarWidth: CGFloat = 0
    /// The width it last stood at, dragged there or not.
    @ObservationIgnored private var standing: CGFloat = 0

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    /// Opens `pane` if the page offers it; nil closes the pane.
    public func show(_ pane: SurfacePane?) {
        let next = pane.flatMap { offered.contains($0) ? $0 : nil }
        if let next { drawn = next }
        shown = next
        fitWidth()
    }

    /// The pane now stands at `newWidth`, which is kept unless a smaller window only holds it there.
    func resized(to newWidth: CGFloat) {
        guard isShowing else { return }
        let wasWider = max(draggedWidth ?? .zero, standing) > width.max
        standing = newWidth
        guard newWidth != draggedWidth ?? width.ideal, !(wasWider && newWidth >= width.max) else { return }
        defaults.set(Double(newWidth), forKey: widthKey)
    }

    /// macOS opened or shut the pane, as when the person drags its divider from or to the window's edge.
    func systemSet(isOpen: Bool) {
        guard isOpen else { return show(nil) }
        guard !isShowing else { return }
        if let opening { show(opening) } else { refusals += 1 }
    }

    /// The pane has slid shut: nothing of it is kept running.
    func slidShut() {
        if shown == nil { drawn = nil }
    }

    /// The window is `window` wide: the pane follows it.
    func windowResized(to window: CGFloat) {
        windowWidth = window
        fitWidth()
    }

    /// The sidebar takes `sidebar` of the window, zero when hidden.
    func sidebarResized(to sidebar: CGFloat) {
        sidebarWidth = sidebar
        fitWidth()
    }

    /// An artifact is a page to read and keeps a width of its own; Ask and every form share one.
    private var widthKey: String { drawn == .artifacts ? "sidePaneWidth" : "sidePaneFormWidth" }

    private var draggedWidth: CGFloat? {
        (defaults.object(forKey: widthKey) as? Double).map { CGFloat($0) }
    }

    private func fitWidth() {
        let fitted = PaneWidth(drawn, window: windowWidth, sidebar: sidebarWidth, dragged: draggedWidth)
        if fitted != width { width = fitted }
    }

    /// Another page is coming on screen: nothing is offered until it offers, then its pane shows.
    public func pageChanged() {
        offered = []
        if shown == nil { drawn = nil }
        if shown == .form { (shown, drawn) = (nil, nil) }
    }

    /// The page on screen offers `panes` (its surface, as it appears); an open one it doesn't offer closes.
    func offer(_ panes: Set<SurfacePane>) {
        guard panes != offered else { return }
        offered = panes
        if let shown, !panes.contains(shown) { (self.shown, drawn) = (nil, nil) }
    }

    /// The pane the toolbar's toggle opens; nil where only a form can show, which ＋ or Edit opens.
    var opening: SurfacePane? { SurfacePane.standing.first(where: offered.contains) }

    /// Showing: something is open and the page on screen offers it.
    var isShowing: Bool { shown.map(offered.contains) ?? false }
}

extension EnvironmentValues {
    /// The window's side pane, as the shell owns it.
    @Entry public var sidePane: SidePane?
}

extension View {
    /// The shell's side pane, drawn from `pane`, which it alone reads so the window never redraws as it changes.
    public func sidePane<Pane: View>(
        _ pane: SidePane, bar: @escaping (SurfacePane) -> PaneBar,
        perform: @escaping (SurfacePane, SurfaceEvent) -> Void,
        @ViewBuilder content: @escaping (SurfacePane) -> Pane
    ) -> some View {
        modifier(SidePaneHost(pane: pane, bar: bar, perform: perform, content: content))
            .environment(\.sidePane, pane)
    }
}

/// The trailing inspector on the split view; its top row in the toolbar over it, only while it shows.
private struct SidePaneHost<Pane: View>: ViewModifier {
    let pane: SidePane
    let bar: (SurfacePane) -> PaneBar
    let perform: (SurfacePane, SurfaceEvent) -> Void
    let content: (SurfacePane) -> Pane

    func body(content page: Content) -> some View {
        _ = pane.refusals
        return
            page
            .inspector(isPresented: Binding(get: { pane.isShowing }, set: { pane.systemSet(isOpen: $0) })) {
                Group {
                    if let drawn = pane.drawn { content(drawn) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                // The page's own ground, over the system's glass, which takes on what lies behind it.
                .background(Palette.page)
                .onGeometryChange(for: CGFloat.self, of: \.size.width) { pane.resized(to: $0) }
                .inspectorColumnWidth(min: pane.width.min, ideal: pane.width.ideal, max: pane.width.max)
                .onDisappear { pane.slidShut() }
                .onExitCommand { pane.show(nil) }
                .toolbar {
                    if pane.isShowing, let shown = pane.shown { topRow(bar(shown)) { perform(shown, $0) } }
                }
            }
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { pane.windowResized(to: $0) }
            // A page change swaps the pane at once, as the page itself swaps.
            .transaction(value: pane.offered) { $0.disablesAnimations = true }
    }
}

extension View {
    /// Keeps a page's form in the side pane: opened, the pane shows it.
    public func formPane(isOpen: Binding<Bool>) -> some View {
        modifier(FormPane(isOpen: isOpen))
    }
}

extension View {
    /// Starts a page's Ask once the side pane shows it and `item`, what the page is about, has been read.
    public func askPane(about item: String?, start: @escaping () -> Void) -> some View {
        modifier(AskPane(item: item, start: start))
    }
}

private struct AskPane: ViewModifier {
    let item: String?
    let start: () -> Void
    @Environment(\.sidePane) private var pane

    func body(content: Content) -> some View {
        content.onChange(of: pane?.shown == .ask ? item : nil, initial: true) { _, asked in
            if asked != nil { start() }
        }
    }
}

private struct FormPane: ViewModifier {
    @Binding var isOpen: Bool
    @Environment(\.sidePane) private var pane

    func body(content: Content) -> some View {
        content
            .onChange(of: isOpen) { _, isOpen in
                if isOpen { pane?.show(.form) } else if pane?.shown == .form { pane?.show(nil) }
            }
            .onChange(of: pane?.shown) { _, shown in putAwayUnlessShown(shown) }
            .onAppear { putAwayUnlessShown(pane?.shown) }
    }

    private func putAwayUnlessShown(_ shown: SurfacePane?) {
        if shown != .form && isOpen { isOpen = false }
    }
}

extension SidePaneHost {
    /// The pane's top row: its title, then its tabs and actions at the far end.
    @ToolbarContentBuilder
    fileprivate func topRow(_ bar: PaneBar, perform: @escaping (SurfaceEvent) -> Void) -> some ToolbarContent {
        if case .text(let title) = bar.title {
            // Plain text, never a glass button, shortened to fit beside the pane's controls.
            ToolbarItem {
                Text(title).font(Typography.section).lineLimit(1).truncationMode(.middle)
                    // In line with the composer and the form under it.
                    .padding(.leading, Spacing.large)
                    .frame(maxWidth: Layout.paneTitleWidth, alignment: .leading)
                    .help(title)
            }
            .sharedBackgroundVisibility(.hidden)
        }
        if case .switcher(let items) = bar.title {
            ToolbarItem {
                Picker(selection: Binding(get: { items.selected }, set: { perform(.switcher($0)) })) {
                    ForEach(items.tabs) { Text($0.title).tag($0.id) }
                } label: {
                    EmptyView()
                }
                .pickerStyle(.menu)
                .labelsHidden()
                .frame(maxWidth: Layout.paneTitleWidth, alignment: .leading)
                .help(items.tabs.first { $0.id == items.selected }?.title ?? "")
            }
        }
        ToolbarSpacer(.flexible)
        if let tabs = bar.tabs {
            ToolbarItem { SurfaceTabsPicker(tabs: tabs, perform: perform) }
        }
        if !bar.actions.isEmpty {
            ToolbarItemGroup {
                ForEach(bar.actions) { SurfaceActionView(action: $0, perform: perform) }
            }
        }
    }
}

/// The one control showing or hiding the side pane, as every Mac app's inspector button: a plain button, never tinted.
struct SidePaneToggle: View {
    let pane: SidePane?
    let isShowing: Bool

    var body: some View {
        let title = isShowing ? String(localized: "Hide Side Pane") : String(localized: "Show Side Pane")
        Button(title, systemImage: "sidebar.right") { pane?.show(isShowing ? nil : pane?.opening) }
            .systemIcons()
            .help(title)
    }
}
