import SwiftUI

/// A side pane's one control, in the toolbar over it (Ask's New Chat), by its symbol and tooltip.
public struct PanelBarAction {
    let systemImage: String
    let help: String
    let action: () -> Void

    public init(_ systemImage: String, help: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.action = action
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

    /// Another page is coming on screen (the shell, as it navigates, before anything draws): nothing is offered until
    /// it offers; Ask is kept for it, a form belongs to the page that opened it and closes.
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

    /// The pane the toolbar's toggle opens: Ask when the page has one, else its form.
    var opening: SurfacePane? { offered.contains(.ask) ? .ask : offered.first }

    /// Showing: something is open and the page on screen offers it.
    var isShowing: Bool { shown.map(offered.contains) ?? false }
}

extension EnvironmentValues {
    /// The window's side pane, as the shell owns it.
    @Entry public var sidePane: SidePane?
}

extension View {
    /// The shell's side pane from the window's right edge, drawn from `pane`: `content`, `title` and `action` (its top
    /// row) for what it shows, read by the pane alone so the window never redraws as it changes.
    public func sidePane<Pane: View>(
        _ pane: SidePane, title: @escaping (SurfacePane) -> String?, action: @escaping (SurfacePane) -> PanelBarAction?,
        @ViewBuilder content: @escaping (SurfacePane) -> Pane
    ) -> some View {
        modifier(SidePaneHost(pane: pane, title: title, action: action, content: content))
            .environment(\.sidePane, pane)
    }
}

/// The trailing inspector on the split view; its top row in the toolbar over it, only while it shows.
private struct SidePaneHost<Pane: View>: ViewModifier {
    let pane: SidePane
    let title: (SurfacePane) -> String?
    let action: (SurfacePane) -> PanelBarAction?
    let content: (SurfacePane) -> Pane

    func body(content page: Content) -> some View {
        page
            .inspector(isPresented: Binding(get: { pane.isShowing }, set: { if !$0 { pane.show(nil) } })) {
                Group {
                    if let shown = pane.shown { content(shown) }
                }
                .inspectorColumnWidth(min: Layout.paneMinWidth, ideal: Layout.paneWidth, max: Layout.paneMaxWidth)
                .onExitCommand { pane.show(nil) }
                .toolbar {
                    if pane.isShowing, let shown = pane.shown {
                        // Plain text, never a glass button, shortened to fit beside the pane's control.
                        if let title = title(shown) {
                            ToolbarItem {
                                Text(title).font(Typography.section).lineLimit(1).truncationMode(.middle)
                                    .frame(maxWidth: Layout.paneTitleWidth, alignment: .leading)
                            }
                            .sharedBackgroundVisibility(.hidden)
                        }
                        ToolbarSpacer(.flexible)
                        if let action = action(shown) {
                            ToolbarItem {
                                Button(action.help, systemImage: action.systemImage, action: action.action)
                                    .help(action.help)
                            }
                        }
                    }
                }
            }
            // A page change swaps the pane at once, as the page itself swaps: sliding it while the next page lays out
            // makes that page's scroll readers fire several times a frame (measured).
            .transaction(value: pane.offered) { $0.disablesAnimations = true }
    }
}

extension View {
    /// Keeps a page's form in the side pane: opened, the pane shows it; the pane closing or showing something else puts
    /// it away, and a form left open on another page is put away as this one comes back.
    public func formPane(isOpen: Binding<Bool>) -> some View {
        modifier(FormPane(isOpen: isOpen))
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

/// The one control showing or hiding the side pane, as every Mac app's inspector button: a plain button, never tinted.
/// A toolbar item redraws only with the view that declares the toolbar, so that view reads `isShowing` and hands it
/// here (measured).
struct SidePaneToggle: View {
    let pane: SidePane?
    let isShowing: Bool

    var body: some View {
        let title = isShowing ? String(localized: "Hide Side Pane") : String(localized: "Show Side Pane")
        Button(title, systemImage: "sidebar.right") { pane?.show(isShowing ? nil : pane?.opening) }
            .help(title)
    }
}
