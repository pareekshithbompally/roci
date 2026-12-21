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

extension SurfacePane {
    /// The widths its pane opens between.
    var widths: (min: CGFloat, ideal: CGFloat, max: CGFloat) {
        switch self {
        case .ask, .form: (Layout.paneMinWidth, Layout.paneWidth, Layout.paneMaxWidth)
        case .artifacts: (Layout.widePaneMinWidth, Layout.widePaneWidth, Layout.widePaneMaxWidth)
        }
    }
}

/// The window's side pane: what it holds and what the page on screen offers. The shell owns it; pages ask it.
@Observable @MainActor
public final class SidePane {
    public private(set) var shown: SurfacePane?
    public private(set) var offered: Set<SurfacePane> = []

    public init() {}

    /// Opens `pane` if the page offers it; nil closes the pane.
    public func show(_ pane: SurfacePane?) {
        shown = pane.flatMap { offered.contains($0) ? $0 : nil }
    }

    /// Another page is coming on screen: nothing is offered until it offers.
    public func pageChanged() {
        offered = []
        if shown == .form { shown = nil }
    }

    /// The page on screen offers `panes` (its surface, as it appears); an open one it doesn't offer closes.
    func offer(_ panes: Set<SurfacePane>) {
        guard panes != offered else { return }
        offered = panes
        if let shown, !panes.contains(shown) { self.shown = nil }
    }

    /// The pane the toolbar's toggle opens: Ask when the page has one, else the one it offers.
    var opening: SurfacePane? { offered.contains(.ask) ? .ask : offered.first }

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
        let widths = (pane.shown ?? .ask).widths
        return
            page
            .inspector(isPresented: Binding(get: { pane.isShowing }, set: { if !$0 { pane.show(nil) } })) {
                Group {
                    if let shown = pane.shown { content(shown) }
                }
                .inspectorColumnWidth(min: widths.min, ideal: widths.ideal, max: widths.max)
                .onExitCommand { pane.show(nil) }
                .toolbar {
                    if pane.isShowing, let shown = pane.shown { topRow(bar(shown)) { perform(shown, $0) } }
                }
            }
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
                    .frame(maxWidth: Layout.paneTitleWidth, alignment: .leading)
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
            .help(title)
    }
}
