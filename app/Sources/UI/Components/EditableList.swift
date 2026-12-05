import SwiftUI

/// A list the user edits (saved prompts, memories, vocabulary, an MCP server's arguments), as a native macOS table: a
/// search field once it has rows, the table with its column headers (click selects, double-click or Return opens,
/// Delete removes), its empty line, and + / − under it (docs/design-system.md §5). Columns are the caller's; adding and
/// editing open the caller's sheet, or edit in place in the cells.
public struct EditableList<Item: Identifiable, Columns: TableColumnContent>: View
where Item.ID: Hashable & Sendable, Columns.TableRowValue == Item, Columns.TableColumnSortComparator == Never {
    private let title: String?
    private let footer: String?
    private let items: [Item]
    private let searchPrompt: String?
    private let emptyText: String
    private let addHelp: String
    private let removeHelp: String
    private let height: CGFloat
    private let matches: (Item, String) -> Bool
    private let onAdd: () -> Void
    private let onRemove: (Item) -> Void
    private let onOpen: ((Item) -> Void)?
    private let columns: Columns
    @State private var selection: Item.ID?
    @State private var query = ""

    /// `searchPrompt`: nil for a list without search. `matches`: whether a row matches the typed query. `onOpen`: nil
    /// for a table edited in its cells.
    public init(
        _ title: String? = nil, footer: String? = nil, items: [Item], searchPrompt: String? = nil, emptyText: String,
        addHelp: String, removeHelp: String, height: CGFloat = Layout.pageTableHeight,
        matches: @escaping (Item, String) -> Bool = { _, _ in true }, onAdd: @escaping () -> Void,
        onRemove: @escaping (Item) -> Void, onOpen: ((Item) -> Void)? = nil,
        @TableColumnBuilder<Item, Never> columns: () -> Columns
    ) {
        self.title = title
        self.footer = footer
        self.items = items
        self.searchPrompt = searchPrompt
        self.emptyText = emptyText
        self.addHelp = addHelp
        self.removeHelp = removeHelp
        self.height = height
        self.matches = matches
        self.onAdd = onAdd
        self.onRemove = onRemove
        self.onOpen = onOpen
        self.columns = columns()
    }

    private var shown: [Item] {
        let typed = query.trimmingCharacters(in: .whitespaces)
        return typed.isEmpty ? items : items.filter { matches($0, typed) }
    }

    /// The selected row, only while the search shows it: − and Delete never remove a row out of sight.
    private var selected: Item? { shown.first { $0.id == selection } }

    public var body: some View {
        SettingsSection(title, footer: footer) {
            if let searchPrompt, !items.isEmpty {
                TextField(searchPrompt, text: $query)
                    .textFieldStyle(.roundedBorder)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.vertical, Spacing.small)
            }
            Table(shown, selection: $selection) { columns }
                .tableStyle(.inset(alternatesRowBackgrounds: true))
                .scrollContentBackground(.hidden)
                .contextMenu(forSelectionType: Item.ID.self) { _ in
                } primaryAction: { ids in
                    if let onOpen, let item = shown.first(where: { ids.contains($0.id) }) { onOpen(item) }
                }
                .onDeleteCommand(perform: removeSelected)
                .overlay {
                    if shown.isEmpty {
                        Text(items.isEmpty ? emptyText : String(localized: "No matches"))
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                    }
                }
                .frame(height: height)
            HStack(spacing: Spacing.hairline) {
                IconButton("plus", help: addHelp, action: onAdd)
                IconButton("minus", help: removeHelp, action: removeSelected)
                    .disabled(selected == nil)
                Spacer()
            }
            .padding(.horizontal, Spacing.small)
            .padding(.vertical, Spacing.xSmall)
        }
    }

    private func removeSelected() {
        guard let item = selected else { return }
        selection = nil
        onRemove(item)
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
            "Saved Prompts", footer: "Type / in the chat box to use one.",
            items: [
                EditableListSample(id: 1, name: "Weekly update", detail: "Write my weekly status update…"),
                EditableListSample(id: 2, name: "Summarise", detail: "Summarise this meeting in five bullets"),
            ], searchPrompt: "Search Prompts", emptyText: "No saved prompts yet. Click + to add one.",
            addHelp: "Add Prompt", removeHelp: "Delete Prompt", height: Layout.sheetTableHeight, onAdd: {},
            onRemove: { _ in }, onOpen: { _ in }
        ) {
            TableColumn("Name", value: \.name)
            TableColumn("Prompt", value: \.detail)
        }
        EditableList(
            "Custom Vocabulary", items: [EditableListSample](), emptyText: "No terms yet. Click + to add one.",
            addHelp: "Add Term", removeHelp: "Remove Term", height: Layout.sheetTableHeight, onAdd: {},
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
