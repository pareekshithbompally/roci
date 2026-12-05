import SwiftUI

/// A list the user edits (saved prompts, memories, vocabulary, an MCP server's arguments): a search field once it has
/// rows, its rows (click selects, double-click or Return opens), an empty line, and + / − under them, as macOS lists
/// put them (docs/design-system.md §5). Rows are the caller's (`SettingsRow` with a muted detail); adding and editing
/// open the caller's sheet.
public struct EditableList<Item: Identifiable, Row: View>: View where Item.ID: Hashable & Sendable {
    private let title: String?
    private let footer: String?
    private let items: [Item]
    private let searchPrompt: String?
    private let emptyText: String
    private let addHelp: String
    private let removeHelp: String
    private let matches: (Item, String) -> Bool
    private let onAdd: () -> Void
    private let onRemove: (Item) -> Void
    private let onOpen: (Item) -> Void
    private let row: (Item) -> Row
    @State private var selection: Item.ID?
    @State private var query = ""

    /// `searchPrompt`: nil for a list without search. `matches`: whether a row matches the typed query.
    public init(
        _ title: String? = nil, footer: String? = nil, items: [Item], searchPrompt: String? = nil, emptyText: String,
        addHelp: String, removeHelp: String, matches: @escaping (Item, String) -> Bool = { _, _ in true },
        onAdd: @escaping () -> Void, onRemove: @escaping (Item) -> Void, onOpen: @escaping (Item) -> Void,
        @ViewBuilder row: @escaping (Item) -> Row
    ) {
        self.title = title
        self.footer = footer
        self.items = items
        self.searchPrompt = searchPrompt
        self.emptyText = emptyText
        self.addHelp = addHelp
        self.removeHelp = removeHelp
        self.matches = matches
        self.onAdd = onAdd
        self.onRemove = onRemove
        self.onOpen = onOpen
        self.row = row
    }

    private var shown: [Item] {
        let typed = query.trimmingCharacters(in: .whitespaces)
        return typed.isEmpty ? items : items.filter { matches($0, typed) }
    }

    private var selected: Item? { items.first { $0.id == selection } }

    public var body: some View {
        SettingsSection(title, footer: footer) {
            if let searchPrompt, !items.isEmpty {
                TextField(searchPrompt, text: $query)
                    .textFieldStyle(.roundedBorder)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.vertical, Spacing.small)
            }
            if shown.isEmpty {
                Text(items.isEmpty ? emptyText : String(localized: "No matches"))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .frame(maxWidth: .infinity, minHeight: Control.settingsRow)
            }
            ForEach(shown) { item in
                row(item)
                    .background(item.id == selection ? Palette.pressed : .clear)
                    .contentShape(.rect)
                    .onTapGesture(count: 2) { onOpen(item) }
                    .onTapGesture { selection = item.id }
                    .accessibilityAddTraits(item.id == selection ? .isSelected : [])
                    .accessibilityAction { onOpen(item) }
            }
            HStack(spacing: Spacing.hairline) {
                IconButton("plus", help: addHelp, action: onAdd)
                IconButton("minus", help: removeHelp) {
                    guard let item = selected else { return }
                    selection = nil
                    onRemove(item)
                }
                .disabled(selected == nil)
                Spacer()
            }
            .padding(.horizontal, Spacing.small)
            .padding(.vertical, Spacing.xSmall)
        }
        .onKeyPress(.return) {
            guard let item = selected else { return .ignored }
            onOpen(item)
            return .handled
        }
        .onKeyPress(.delete) {
            guard let item = selected else { return .ignored }
            selection = nil
            onRemove(item)
            return .handled
        }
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
            addHelp: "Add Prompt", removeHelp: "Delete Prompt", onAdd: {}, onRemove: { _ in }, onOpen: { _ in }
        ) { item in
            SettingsRow(item.name, detail: item.detail)
        }
        EditableList(
            "Custom Vocabulary", items: [EditableListSample](), emptyText: "No terms yet. Click + to add one.",
            addHelp: "Add Term", removeHelp: "Remove Term", onAdd: {}, onRemove: { _ in }, onOpen: { _ in }
        ) { item in
            SettingsRow(item.name)
        }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
