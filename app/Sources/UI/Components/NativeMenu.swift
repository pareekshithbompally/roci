#if os(macOS)
    import AppKit
    import Observation
    import SwiftUI

    /// The Mac's own menu (`NSMenu`) from `MenuEntry` rows, kept current while open: SwiftUI's closes on every click.
    @MainActor final class NativeMenu: NSObject, NSMenuDelegate {
        private let entries: () -> [MenuEntry]
        private let menu = NSMenu()
        private var isOpen = false

        init(entries: @escaping () -> [MenuEntry]) {
            self.entries = entries
        }

        /// Opens under `place` in `view`, or over it where there is no room below; returns once the menu has closed.
        func open(at place: CGRect, in view: NSView) {
            guard let window = view.window else { return }
            isOpen = true
            follow()
            let anchor = window.convertToScreen(view.convert(place, to: nil))
            let below = anchor.minY - Spacing.xSmall
            let fits = below - menu.size.height >= window.screen?.visibleFrame.minY ?? .zero
            let top = fits ? below : anchor.maxY + Spacing.xSmall + menu.size.height
            menu.popUp(positioning: nil, at: NSPoint(x: anchor.minX, y: top), in: nil)
            isOpen = false
        }

        /// The rows as a right-click's menu, over `system`'s own when there is one; this keeps their actions, so hold on to it.
        func contextMenu(over system: NSMenu? = nil) -> NSMenu {
            let rows = entries().map { entry in
                let item = makeItem(entry)
                update(item, to: entry)
                return item
            }
            let menu = system ?? NSMenu()
            if !menu.items.isEmpty { menu.insertItem(.separator(), at: 0) }
            for item in rows.reversed() { menu.insertItem(item, at: 0) }
            return menu
        }

        /// Fills the menu, and again whenever what its entries read changes while it is open.
        private func follow() {
            guard isOpen else { return }
            withObservationTracking {
                fill(menu, with: entries())
            } onChange: { [weak self] in
                Task { @MainActor in self?.follow() }
            }
        }

        /// Updates the rows in place, so an open menu keeps its place; other rows than before are made anew.
        private func fill(_ menu: NSMenu, with entries: [MenuEntry]) {
            let fits =
                menu.items.count == entries.count
                && zip(menu.items, entries).allSatisfy {
                    $0.title == $1.title && ($0.view is MenuSwitchView) == $1.isToggle
                        && ($0.view is FactsMenuView) == $1.isFacts
                }
            if !fits {
                menu.autoenablesItems = false
                menu.delegate = self
                menu.items = entries.map(makeItem)
            }
            for (item, entry) in zip(menu.items, entries) { update(item, to: entry) }
        }

        private func makeItem(_ entry: MenuEntry) -> NSMenuItem {
            switch entry {
            case .divider: return .separator()
            case .section(let title): return .sectionHeader(title: title)
            case .action, .toggle, .submenu, .facts:
                return MenuRowItem(title: entry.title, action: nil, keyEquivalent: "")
            }
        }

        /// Sets only what differs: macOS can lay an open menu's rows out at the wrong height when all are set again.
        private func update(_ item: NSMenuItem, to entry: MenuEntry) {
            switch entry {
            case .action(_, let detail, let icon, let isChosen, let run):
                (item as? MenuRowItem)?.show(detail: detail, icon: icon, isChosen: isChosen)
                item.representedObject = run
                item.target = self
                item.action = #selector(pick)
            case .toggle(let title, let detail, let icon, let isOn, let isEnabled, let set):
                if item.isEnabled != isEnabled { item.isEnabled = isEnabled }
                let row = MenuSwitchRow(
                    title: title, detail: detail, icon: icon?.image?.smallSymbol, isOn: isOn, isEnabled: isEnabled,
                    set: set
                )
                // Return on the row flips it too.
                item.representedObject = { @MainActor () -> Void in set(!isOn) }
                item.target = self
                item.action = #selector(pick)
                if let view = item.view as? MenuSwitchView {
                    view.show(row)
                } else {
                    item.view = MenuSwitchView(row)
                }
            case .submenu(_, let detail, let icon, let entries):
                (item as? MenuRowItem)?.show(detail: detail, icon: icon)
                let submenu = item.submenu ?? NSMenu()
                fill(submenu, with: entries)
                if item.submenu == nil { item.submenu = submenu }
            case .facts(let sections):
                // Read-only: nothing in it can be chosen.
                item.isEnabled = false
                if let view = item.view as? FactsMenuView {
                    view.rootView = FactsPanel(sections: sections)
                } else {
                    item.view = FactsMenuView(rootView: FactsPanel(sections: sections))
                }
            case .section, .divider: break
            }
        }

        @objc private func pick(_ item: NSMenuItem) {
            (item.representedObject as? @MainActor () -> Void)?()
        }

        func menu(_ menu: NSMenu, willHighlight item: NSMenuItem?) {
            for row in menu.items { (row.view as? MenuSwitchView)?.isHighlighted = row === item }
        }
    }

    extension MenuIcon {
        fileprivate var image: NSImage? {
            switch self {
            case .symbol(let name): .menuSymbol(name)
            case .image(let image): image
            }
        }
    }

    /// A row macOS draws, which knows the icon it shows.
    private final class MenuRowItem: NSMenuItem {
        private var icon: MenuIcon?

        func show(detail: String?, icon: MenuIcon?, isChosen: Bool = false) {
            if subtitle != detail { subtitle = detail }
            let chosen: NSControl.StateValue = isChosen ? .on : .off
            if state != chosen { state = chosen }
            if self.icon != icon { show(icon) }
        }

        /// Leads the row with `icon`; macOS 27 hides a row's image unless it asks, which an Xcode 26 build can't.
        private func show(_ icon: MenuIcon?) {
            self.icon = icon
            image = icon?.image
            #if compiler(>=6.4)
                if #available(macOS 27, *) { preferredImageVisibility = .visible }
            #endif
        }
    }

    extension NSImage {
        /// The symbol at the scale macOS draws its own menu rows' symbols.
        fileprivate var smallSymbol: NSImage { withSymbolConfiguration(.init(scale: .small)) ?? self }
    }

    extension MenuEntry {
        fileprivate var title: String {
            switch self {
            case .action(let title, _, _, _, _), .toggle(let title, _, _, _, _, _), .submenu(let title, _, _, _),
                .section(let title):
                title
            case .facts, .divider: ""
            }
        }

        fileprivate var isToggle: Bool {
            if case .toggle = self { true } else { false }
        }

        fileprivate var isFacts: Bool {
            if case .facts = self { true } else { false }
        }
    }

    /// Figures in the menu, sized to their panel.
    private final class FactsMenuView: NSHostingView<FactsPanel> {
        required init(rootView: FactsPanel) {
            super.init(rootView: rootView)
            frame.size = fittingSize
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }
    }

    /// A switch row in the menu: a click anywhere on it flips the switch, and the menu stays open.
    private final class MenuSwitchView: NSHostingView<MenuSwitchRow> {
        var isHighlighted: Bool {
            get { rootView.isHighlighted }
            set { if newValue != rootView.isHighlighted { rootView.isHighlighted = newValue && rootView.isEnabled } }
        }

        init(_ row: MenuSwitchRow) {
            super.init(rootView: row)
            frame.size = fittingSize
            // The menu stretches it to its width, so every switch lines up.
            autoresizingMask = .width
        }

        required init(rootView: MenuSwitchRow) { super.init(rootView: rootView) }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        func show(_ row: MenuSwitchRow) {
            var row = row
            row.isHighlighted = rootView.isHighlighted && row.isEnabled
            let isResized = row.detail != rootView.detail
            rootView = row
            // The menu follows its height, and never gets narrower while open.
            if isResized {
                let fitting = fittingSize
                setFrameSize(NSSize(width: max(frame.width, fitting.width), height: fitting.height))
            }
        }

        /// The whole row takes the click, its switch too.
        override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }

        override func mouseDown(with event: NSEvent) {}

        override func mouseUp(with event: NSEvent) {
            if rootView.isEnabled { rootView.set(!rootView.isOn) }
        }
    }

    /// What a switch row shows, set as the menu sets its own rows.
    private struct MenuSwitchRow: View {
        let title: String
        let detail: String?
        let icon: NSImage?
        let isOn: Bool
        let isEnabled: Bool
        let set: @MainActor (Bool) -> Void
        var isHighlighted = false

        var body: some View {
            HStack(spacing: .zero) {
                if let icon {
                    Image(nsImage: icon)
                        .frame(width: Layout.menuIconColumn)
                        .padding(.trailing, Layout.menuIconGap)
                }
                VStack(alignment: .leading, spacing: .zero) {
                    Text(title).font(Font(NSFont.menuFont(ofSize: .zero)))
                    if let detail {
                        Text(detail)
                            .font(Font(NSFont.menuFont(ofSize: NSFont.smallSystemFontSize)))
                            .foregroundStyle(.secondary)
                    }
                }
                .lineLimit(1)
                .fixedSize()
                Spacer(minLength: Spacing.xLarge)
                MenuSwitch(isOn: isOn, isHighlighted: isHighlighted)
            }
            .foregroundStyle(isHighlighted ? Palette.menuSelectedText : Palette.primaryText)
            .opacity(isEnabled ? 1 : Palette.disabledDim)
            .padding(.horizontal, Layout.menuRowInset)
            .frame(minHeight: detail == nil ? Layout.menuRow : Layout.menuTallRow)
            .background {
                RoundedRectangle(cornerRadius: Radius.small)
                    .fill(isHighlighted ? Palette.menuSelection : .clear)
                    .padding(.horizontal, Layout.menuSelectionInset)
            }
            .accessibilityRepresentation {
                Toggle(title, isOn: Binding(get: { isOn }, set: { set($0) }))
                    .disabled(!isEnabled)
                    .accessibilityHint(detail ?? "")
            }
        }
    }

    /// The system switch, drawn: AppKit's own turns grey in a menu, which is never the key window.
    private struct MenuSwitch: View {
        let isOn: Bool
        let isHighlighted: Bool

        var body: some View {
            Capsule()
                .fill(track)
                .frame(width: Layout.menuSwitch.width, height: Layout.menuSwitch.height)
                .overlay(alignment: isOn ? .trailing : .leading) {
                    Capsule()
                        .fill(Palette.menuSwitchKnob)
                        .frame(width: Layout.menuSwitchKnob.width, height: Layout.menuSwitchKnob.height)
                        .padding((Layout.menuSwitch.height - Layout.menuSwitchKnob.height) / 2)
                }
        }

        private var track: Color {
            if isHighlighted { return isOn ? Palette.menuSwitchSelectedOn : Palette.menuSwitchSelectedOff }
            return isOn ? Palette.accent : Palette.menuSwitchOff
        }
    }
#endif
