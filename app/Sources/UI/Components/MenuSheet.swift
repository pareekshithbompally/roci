#if os(iOS)
    import SwiftUI

    /// A button that opens the kit's `MenuEntry` rows in a bottom sheet: a submenu is a page of its own, a switch stays put.
    public struct MenuSheetButton<Label: View>: View {
        private let title: String
        private let entries: () -> [MenuEntry]
        private let label: Label
        @State private var isOpen = false
        /// What was chosen: it runs once the sheet is gone, so what it opens can show.
        @State private var chosen: (@MainActor () -> Void)?

        public init(_ title: String, entries: @escaping () -> [MenuEntry], @ViewBuilder label: () -> Label) {
            self.title = title
            self.entries = entries
            self.label = label()
        }

        public var body: some View {
            Button {
                isOpen = true
            } label: {
                label
            }
            .haptic(Haptic.opened, trigger: isOpen) { $1 }
            .bottomSheet(title, height: .half, isPresented: $isOpen, onDismiss: runChosen) {
                MenuSheetRows(entries: entries, place: [], choose: choose)
                    .navigationDestination(for: [String].self) { place in
                        Page(title: place.last ?? title) {
                            MenuSheetRows(entries: entries, place: place, choose: choose)
                        }
                    }
            }
        }

        private func choose(_ run: @escaping @MainActor () -> Void) {
            chosen = run
            isOpen = false
        }

        private func runChosen() {
            chosen?()
            chosen = nil
        }
    }

    /// The rows at `place` (the submenus' titles down to it), read as they draw, so a switch flipped shows at once.
    private struct MenuSheetRows: View {
        let entries: () -> [MenuEntry]
        let place: [String]
        let choose: (@escaping @MainActor () -> Void) -> Void

        private var shown: [MenuEntry] {
            place.reduce(entries()) { entries, title in
                for case .submenu(title, _, _, let inner) in entries { return inner }
                return []
            }
        }

        var body: some View {
            List {
                ForEach(Array(MenuGroup.split(shown).enumerated()), id: \.offset) { _, group in
                    Section {
                        ForEach(Array(group.entries.enumerated()), id: \.offset) { _, entry in row(entry) }
                    } header: {
                        if let title = group.title { Text(title) }
                    }
                }
            }
            .groupedCards()
        }

        @ViewBuilder private func row(_ entry: MenuEntry) -> some View {
            switch entry {
            case .action(let title, let detail, let icon, let isChosen, let run):
                Button {
                    choose(run)
                } label: {
                    HStack {
                        label(title, detail: detail, icon: icon)
                        Spacer(minLength: Spacing.small)
                        if isChosen { Image(systemName: "checkmark") }
                    }
                }
            case .toggle(let title, let detail, let icon, let isOn, let isEnabled, let set):
                Toggle(isOn: Binding(get: { isOn }, set: { set($0) })) { label(title, detail: detail, icon: icon) }
                    .tint(Palette.accent)
                    .disabled(!isEnabled)
            case .submenu(let title, let detail, let icon, _):
                NavigationLink(value: place + [title]) { label(title, detail: detail, icon: icon) }
            case .facts(let sections): FactListRows(sections: sections)
            // `MenuGroup` has taken these out.
            case .section, .divider: EmptyView()
            }
        }

        private func label(_ title: String, detail: String?, icon: MenuIcon?) -> some View {
            HStack(spacing: Spacing.medium) {
                if let icon {
                    icon.picture.foregroundStyle(Palette.primaryText).glyphColumn(IconSize.large)
                }
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(title).foregroundStyle(Palette.primaryText)
                    if let detail { Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText) }
                }
            }
        }
    }

    /// Read-only figures as a list's rows: each named, its value on the right.
    public struct FactListRows: View {
        private let sections: [FactSection]

        public init(sections: [FactSection]) {
            self.sections = sections
        }

        public var body: some View {
            ForEach(Array(sections.enumerated()), id: \.offset) { _, section in
                Section {
                    ForEach(section.facts, id: \.self) { fact in LabeledContent(fact.label, value: fact.value) }
                } header: {
                    if let title = section.title { Text(title) }
                }
            }
        }
    }

    #Preview("Menu sheet") {
        MenuSheetButton("Add") {
            [
                .action("Photos", icon: .symbol("photo.on.rectangle")) {},
                .divider,
                .submenu(
                    "Create", detail: "1 of 2 on", icon: .symbol("wand.and.sparkles"),
                    entries: [.toggle("Images", isOn: true) { _ in }, .toggle("Audio", isOn: false) { _ in }]),
            ]
        } label: {
            Label("Add", systemImage: "plus")
        }
    }
#endif
