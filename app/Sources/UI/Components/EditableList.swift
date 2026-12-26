#if os(macOS)
    import SwiftUI

    /// A list the user edits, as a native macOS table with + and − under it, a search field once it has rows.
    public struct EditableList<Item: Identifiable, Columns: TableColumnContent, RowMenu: View>: View
    where Item.ID: Hashable & Sendable, Columns.TableRowValue == Item, Columns.TableColumnSortComparator == Never {
        private let title: String?
        private let footer: String?
        private let items: [Item]
        private let searchPrompt: String?
        private let addHelp: String
        private let removeHelp: String
        private let maxRows: Int
        private let matches: (Item, String) -> Bool
        private let canRemove: (Item) -> Bool
        private let action: PageAction?
        private let onAdd: () -> Void
        private let onRemove: (Item) -> Void
        private let onOpen: ((Item) -> Void)?
        private let menu: (Item) -> RowMenu
        private let columns: Columns
        @State private var selection: Item.ID?
        @State private var query = ""

        /// `searchPrompt`: nil for a list without search. `canRemove`: whether − takes this row. `action`: a button at the
        /// end of the + − bar. `menu`: a row's right-click menu. Where a saved thing goes, `onRemove` asks first.
        public init(
            _ title: String? = nil, footer: String? = nil, items: [Item], searchPrompt: String? = nil,
            addHelp: String, removeHelp: String, maxRows: Int = Layout.tablePageRows,
            matches: @escaping (Item, String) -> Bool = { _, _ in true },
            canRemove: @escaping (Item) -> Bool = { _ in true }, action: PageAction? = nil, onAdd: @escaping () -> Void,
            onRemove: @escaping (Item) -> Void, onOpen: ((Item) -> Void)? = nil,
            @ViewBuilder menu: @escaping (Item) -> RowMenu,
            @TableColumnBuilder<Item, Never> columns: () -> Columns
        ) {
            self.title = title
            self.footer = footer
            self.items = items
            self.searchPrompt = searchPrompt
            self.addHelp = addHelp
            self.removeHelp = removeHelp
            self.maxRows = maxRows
            self.matches = matches
            self.canRemove = canRemove
            self.action = action
            self.onAdd = onAdd
            self.onRemove = onRemove
            self.onOpen = onOpen
            self.menu = menu
            self.columns = columns()
        }

        private var shown: [Item] {
            let typed = query.trimmingCharacters(in: .whitespaces)
            return typed.isEmpty ? items : items.filter { matches($0, typed) }
        }

        /// The selected row, only while the search shows it: − and Delete never remove a row out of sight.
        private var selected: Item? { shown.first { $0.id == selection } }

        private var removable: Item? { selected.flatMap { canRemove($0) ? $0 : nil } }

        public var body: some View {
            SettingsSection(title, footer: footer) {
                VStack(spacing: 0) {
                    SettingsTable(
                        count: shown.count, maxRows: maxRows, searchPrompt: items.isEmpty ? nil : searchPrompt,
                        query: $query,
                        note: items.isEmpty ? nil : String(localized: "No matches")
                    ) {
                        Table(shown, selection: $selection) { columns }
                            .contextMenu(forSelectionType: Item.ID.self) { ids in
                                if let item = shown.first(where: { ids.contains($0.id) }) { menu(item) }
                            } primaryAction: { ids in
                                if let onOpen, let item = shown.first(where: { ids.contains($0.id) }) { onOpen(item) }
                            }
                            .onDeleteCommand(perform: removeSelected)
                    }
                    // Under the rows; an empty table ends at its headers' own line.
                    if !items.isEmpty { Divider().overlay(Palette.hairline) }
                    HStack(spacing: Spacing.hairline) {
                        IconButton("plus", help: addHelp, action: onAdd)
                        Divider().frame(height: IconSize.small)
                        IconButton("minus", help: removeHelp, action: removeSelected)
                            .disabled(removable == nil)
                        Spacer()
                        if let action { Button(action.title, action: action.action) }
                    }
                    .padding(.horizontal, Spacing.small)
                    .padding(.vertical, Spacing.xSmall)
                }
            }
        }

        private func removeSelected() {
            if let removable { onRemove(removable) }
        }
    }

    extension EditableList where RowMenu == EmptyView {
        /// A list whose rows have no right-click menu.
        public init(
            _ title: String? = nil, footer: String? = nil, items: [Item], searchPrompt: String? = nil,
            addHelp: String, removeHelp: String, maxRows: Int = Layout.tablePageRows,
            matches: @escaping (Item, String) -> Bool = { _, _ in true },
            canRemove: @escaping (Item) -> Bool = { _ in true }, action: PageAction? = nil, onAdd: @escaping () -> Void,
            onRemove: @escaping (Item) -> Void, onOpen: ((Item) -> Void)? = nil,
            @TableColumnBuilder<Item, Never> columns: () -> Columns
        ) {
            self.init(
                title, footer: footer, items: items, searchPrompt: searchPrompt, addHelp: addHelp,
                removeHelp: removeHelp,
                maxRows: maxRows, matches: matches, canRemove: canRemove, action: action, onAdd: onAdd,
                onRemove: onRemove,
                onOpen: onOpen, menu: { _ in EmptyView() }, columns: columns)
        }
    }

    /// A row for the previews.
    struct EditableListSample: Identifiable {
        let id: Int
        let name: String
        let detail: String
    }

    #Preview("Editable list", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        VStack(spacing: Layout.sectionGap) {
            EditableList(
                "Skills", footer: "Type / in the chat box to use one.",
                items: [
                    EditableListSample(id: 1, name: "Weekly update", detail: "Write my weekly status update…"),
                    EditableListSample(id: 2, name: "Summarise", detail: "Summarise this meeting in five bullets"),
                ], searchPrompt: "Search Skills",
                addHelp: "Add Skill", removeHelp: "Delete Skill", action: PageAction("Import…") {}, onAdd: {},
                onRemove: { _ in }, onOpen: { _ in }
            ) {
                TableColumn("Name", value: \.name)
                TableColumn("When to Use It", value: \.detail)
            }
            EditableList(
                "Custom Vocabulary", items: [EditableListSample](),
                addHelp: "Add Term", removeHelp: "Remove Term", onAdd: {},
                onRemove: { _ in }
            ) {
                TableColumn("Term", value: \.name)
                TableColumn("Sounds Like", value: \.detail)
            }
        }
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
        .background(Palette.page)
    }
#endif
