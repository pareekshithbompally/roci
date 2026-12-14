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

extension View {
    /// The window's side pane from its right edge, its top row (`title`, `action`, ✕) in the toolbar over it.
    public func sidePane<Pane: View>(
        isPresented: Binding<Bool>, isAvailable: Bool, title: String?, action: PanelBarAction?,
        @ViewBuilder content: () -> Pane
    ) -> some View {
        modifier(
            SidePane(isPresented: isPresented, isAvailable: isAvailable, title: title, action: action, pane: content()))
    }
}

private struct SidePane<Pane: View>: ViewModifier {
    @Binding var isPresented: Bool
    let isAvailable: Bool
    let title: String?
    let action: PanelBarAction?
    let pane: Pane

    func body(content: Content) -> some View {
        content
            .inspector(isPresented: Binding(get: { isAvailable && isPresented }, set: { isPresented = $0 })) {
                pane
                    .inspectorColumnWidth(min: Layout.paneMinWidth, ideal: Layout.paneWidth, max: Layout.paneMaxWidth)
                    .onExitCommand { isPresented = false }
                    .toolbar {
                        if let title {
                            ToolbarItem { Text(title).font(Typography.section).lineLimit(1) }
                        }
                        ToolbarSpacer(.flexible)
                        ToolbarItemGroup {
                            if let action {
                                Button(action.help, systemImage: action.systemImage, action: action.action)
                                    .help(action.help)
                            }
                            Button(String(localized: "Close"), systemImage: "xmark") { isPresented = false }
                                .help(String(localized: "Close"))
                        }
                    }
            }
    }
}

extension View {
    /// The page's button for its side pane, last in its own toolbar and set apart, as Apple places an inspector's.
    func sidePaneToggle(_ isPresented: Binding<Bool>) -> some View {
        toolbar {
            ToolbarSpacer(.fixed, placement: .primaryAction)
            ToolbarItem(placement: .primaryAction) {
                let title =
                    isPresented.wrappedValue
                    ? String(localized: "Hide Side Pane") : String(localized: "Show Side Pane")
                Toggle(isOn: isPresented) { Label(title, systemImage: "sidebar.right") }
                    .toggleStyle(.button)
                    .help(title)
            }
        }
    }
}
