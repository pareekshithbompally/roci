#if os(macOS)
    import AppKit
    import SwiftUI

    /// A button that opens the Mac's own menu, for menus with switches that keep it open; other menus are SwiftUI's `Menu`.
    public struct MenuButton<Label: View>: View {
        private let entries: () -> [MenuEntry]
        private let label: Label
        @State private var anchor = MenuAnchor()

        /// `entries` is read as the menu opens, and again when what it reads changes.
        public init(entries: @escaping () -> [MenuEntry], @ViewBuilder label: () -> Label) {
            self.entries = entries
            self.label = label()
        }

        public var body: some View {
            Button {
                if let view = anchor.view { NativeMenu(entries: entries).open(at: view.bounds, in: view) }
            } label: {
                label
            }
            .background { MenuAnchorView(anchor: anchor) }
        }
    }

    /// The button's place in its window, which the menu opens from.
    @MainActor private final class MenuAnchor {
        weak var view: NSView?
    }

    private struct MenuAnchorView: NSViewRepresentable {
        let anchor: MenuAnchor

        func makeNSView(context: Context) -> NSView {
            let view = NSView()
            anchor.view = view
            return view
        }

        func updateNSView(_ view: NSView, context: Context) {}
    }

    #Preview("Menu button") {
        MenuButton {
            [
                .action("Upload Files…") {},
                .divider,
                .submenu(
                    "Tools", detail: "1 of 2 on",
                    entries: [.toggle("Web Search", isOn: true) { _ in }, .toggle("Images", isOn: false) { _ in }]),
            ]
        } label: {
            Label("Add", systemImage: "plus").labelStyle(.iconOnly)
        }
        .buttonStyle(.chip)
        .padding(Spacing.large)
        .background(Palette.page)
    }
#endif
