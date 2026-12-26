#if os(iOS)
    import SwiftUI

    /// A button that opens iOS's own menu from the kit's `MenuEntry` rows; a switch in it keeps it open.
    public struct MenuButton<Label: View>: View {
        private let entries: () -> [MenuEntry]
        private let label: Label

        public init(entries: @escaping () -> [MenuEntry], @ViewBuilder label: () -> Label) {
            self.entries = entries
            self.label = label()
        }

        public var body: some View {
            Menu {
                MenuEntryRows(entries: entries)
            } label: {
                label
            }
            .menuStyle(.button)
        }
    }

    /// The rows, in their groups; read here, so an open menu follows what they read.
    private struct MenuEntryRows: View {
        let entries: () -> [MenuEntry]

        var body: some View {
            ForEach(Array(MenuGroup.split(entries()).enumerated()), id: \.offset) { _, group in
                Section {
                    ForEach(Array(group.entries.enumerated()), id: \.offset) { _, entry in MenuEntryRow(entry: entry) }
                } header: {
                    if let title = group.title { Text(title) }
                }
            }
        }
    }

    private struct MenuEntryRow: View {
        let entry: MenuEntry

        var body: some View {
            switch entry {
            case .action(let title, let detail, let icon, true, let run):
                Toggle(isOn: Binding(get: { true }, set: { _ in run() })) {
                    MenuOption(title, detail: detail, image: icon?.picture)
                }
            case .action(let title, let detail, let icon, false, let run):
                Button(action: run) { MenuOption(title, detail: detail, image: icon?.picture) }
            case .toggle(let title, let detail, let icon, let isOn, let isEnabled, let set):
                Toggle(isOn: Binding(get: { isOn }, set: { set($0) })) {
                    MenuOption(title, detail: detail, image: icon?.picture)
                }
                .disabled(!isEnabled)
                .menuActionDismissBehavior(.disabled)
            case .submenu(let title, let detail, let icon, let entries):
                Menu {
                    AnyView(MenuEntryRows { entries })
                } label: {
                    MenuOption(title, detail: detail, image: icon?.picture)
                }
            case .facts(let sections): MenuFacts(sections: sections)
            // `MenuGroup` has taken these out.
            case .section, .divider: EmptyView()
            }
        }
    }

    /// Read-only figures as a menu's rows: each named, its value under it.
    private struct MenuFacts: View {
        let sections: [FactSection]

        var body: some View {
            ForEach(Array(sections.enumerated()), id: \.offset) { _, section in
                Section {
                    ForEach(section.facts, id: \.self) { fact in
                        Button {
                        } label: {
                            MenuOption(fact.label, detail: fact.value)
                        }
                        .disabled(true)
                    }
                } header: {
                    if let title = section.title { Text(title) }
                }
            }
        }
    }

    extension MenuIcon {
        fileprivate var picture: Image {
            switch self {
            case .symbol(let name): .menuSymbol(name)
            case .image(let image): Image(platform: image)
            }
        }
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
