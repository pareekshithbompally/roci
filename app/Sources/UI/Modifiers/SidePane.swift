import AppKit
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

/// The window's side pane: what it holds and what the page on screen offers. The shell owns it; pages ask it.
@Observable @MainActor
public final class SidePane {
    public private(set) var shown: SurfacePane?
    public private(set) var offered: Set<SurfacePane> = []
    /// What is drawn: what is shown, and what was while the pane slides shut.
    private(set) var drawn: SurfacePane?
    /// The width the pane opens at, one for all it shows: where the person last dragged it, kept on this Mac.
    private(set) var width = Layout.paneWidth
    /// The widest it goes: what the screen leaves beside the widest sidebar and a page.
    private(set) var maxWidth = Layout.paneMaxWidth
    /// Counts drags refused on a page with no pane; the host reads it, as only a redraw makes macOS shut the pane again.
    private(set) var refusals = 0
    private static let widthKey = "sidePaneWidth"
    private let defaults: UserDefaults
    private let screenWidth: @MainActor () -> CGFloat?

    public init(
        defaults: UserDefaults = .standard,
        screenWidth: @escaping @MainActor () -> CGFloat? = { SidePane.windowScreenWidth() }
    ) {
        self.defaults = defaults
        self.screenWidth = screenWidth
        fitWidth()
    }

    /// Opens `pane` if the page offers it; nil closes the pane.
    public func show(_ pane: SurfacePane?) {
        let next = pane.flatMap { offered.contains($0) ? $0 : nil }
        if shown == nil { fitWidth() }
        if let next { drawn = next }
        shown = next
    }

    /// The pane now stands at `width`: every pane opens there from now on. The width it opened at is no news.
    func resized(to width: CGFloat) {
        guard isShowing, width != self.width else { return }
        defaults.set(Double(width), forKey: Self.widthKey)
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

    /// Takes the saved width, held to what the screen has room for; the saved one stays for a wider screen.
    private func fitWidth() {
        let room = (screenWidth() ?? .infinity) - Layout.sidebarMax - Layout.pageMinWidth
        maxWidth = min(max(room, Layout.paneMinWidth), Layout.paneMaxWidth)
        let saved = defaults.object(forKey: Self.widthKey) as? Double ?? Double(Layout.paneWidth)
        width = min(max(CGFloat(saved), Layout.paneMinWidth), maxWidth)
    }

    /// The screen the app's window is on, which may not be the one being worked on.
    public static func windowScreenWidth() -> CGFloat? {
        let app = NSApplication.shared
        let window = app.mainWindow ?? app.windows.first { $0.isVisible && $0.canBecomeMain }
        return (window?.screen ?? NSScreen.main)?.visibleFrame.width
    }

    /// Another page is coming on screen: nothing is offered until it offers, and its pane opens at the saved width.
    public func pageChanged() {
        offered = []
        fitWidth()
        if shown == nil { drawn = nil }
        if shown == .form { (shown, drawn) = (nil, nil) }
    }

    /// The page on screen offers `panes` (its surface, as it appears); an open one it doesn't offer closes.
    func offer(_ panes: Set<SurfacePane>) {
        guard panes != offered else { return }
        offered = panes
        if let shown, !panes.contains(shown) { (self.shown, drawn) = (nil, nil) }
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
        _ = pane.refusals
        return
            page
            .inspector(isPresented: Binding(get: { pane.isShowing }, set: { pane.systemSet(isOpen: $0) })) {
                Group {
                    if let drawn = pane.drawn { content(drawn) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .onGeometryChange(for: CGFloat.self, of: \.size.width) { pane.resized(to: $0) }
                .inspectorColumnWidth(min: Layout.paneMinWidth, ideal: pane.width, max: pane.maxWidth)
                .onDisappear { pane.slidShut() }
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
