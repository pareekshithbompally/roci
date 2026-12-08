import Client
import SwiftUI
import UI

/// The ⌘K palette: a floating panel with its field on top, the rows in their groups, and the keys at its foot. ↑ and ↓
/// move, Return opens, Esc closes (docs/design-system.md §7).
public struct SearchView: View {
    @Bindable private var model: SearchViewModel
    private let onChoose: (PaletteItem) -> Void
    private let onClose: () -> Void
    @FocusState private var focused: Bool

    public init(model: SearchViewModel, onChoose: @escaping (PaletteItem) -> Void, onClose: @escaping () -> Void) {
        self.model = model
        self.onChoose = onChoose
        self.onClose = onClose
    }

    public var body: some View {
        VStack(spacing: 0) {
            field
            Divider().overlay(Palette.hairline)
            rows
            Divider().overlay(Palette.hairline)
            footer
        }
        .frame(width: Layout.paletteWidth)
        .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
        .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.shadowRing))
        .shadow(color: Palette.shadow, radius: Spacing.xLarge, y: Spacing.small)
        .onAppear { focused = true }
    }

    private var field: some View {
        HStack(spacing: Spacing.small) {
            Image(systemName: "magnifyingglass").fontWeight(SymbolWeight.line).foregroundStyle(Palette.secondaryText)
            TextField(String(localized: "Search meetings and chats, or type a command…"), text: $model.query)
                .textFieldStyle(.plain)
                .font(Typography.prose)
                .focused($focused)
                .onKeyPress(.downArrow) {
                    model.move(1)
                    return .handled
                }
                .onKeyPress(.upArrow) {
                    model.move(-1)
                    return .handled
                }
                .onKeyPress(.escape) {
                    onClose()
                    return .handled
                }
                .onSubmit { if let item = model.selected { onChoose(item) } }
            if model.isSearching { ProgressView().controlSize(.small) }
        }
        .padding(.horizontal, Spacing.large)
        .frame(height: Layout.paletteField)
    }

    @ViewBuilder private var rows: some View {
        if model.items.isEmpty {
            EmptyState(
                model.failure?.text ?? String(localized: "No results for “\(model.query)”"),
                systemImage: "magnifyingglass"
            )
            .frame(height: Layout.paletteEmptyHeight)
        } else {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(model.groups) { group in
                        Text(group.title)
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .padding(.horizontal, Spacing.snug)
                            .padding(.top, Spacing.small)
                            .padding(.bottom, Spacing.xSmall)
                        ForEach(group.items) { item in
                            Button {
                                onChoose(item)
                            } label: {
                                Row(
                                    item.title, systemImage: item.systemImage, isSelected: item.id == model.selected?.id
                                ) {
                                    if !item.keys.isEmpty { KeyCaps(item.keys) }
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(Spacing.small)
            }
            .frame(maxHeight: Layout.paletteHeight)
            .fixedSize(horizontal: false, vertical: true)
            .scrollEdgeFade()
        }
    }

    private var footer: some View {
        HStack(spacing: Spacing.large) {
            hint(["↑", "↓"], String(localized: "Navigate"))
            hint(["↩"], String(localized: "Open"))
            hint(["esc"], String(localized: "Close"))
            Spacer()
        }
        .padding(.horizontal, Spacing.large)
        .frame(height: Control.medium)
    }

    private func hint(_ keys: [String], _ title: String) -> some View {
        HStack(spacing: Spacing.xSmall) {
            KeyCaps(keys)
            Text(title).font(Typography.caption).foregroundStyle(Palette.tertiaryText)
        }
    }
}

#Preview("Palette: before typing") {
    SearchView(
        model: SearchViewModel(
            client: MockClient.demo(), recents: [],
            commands: [
                PaletteItem(
                    id: "n", title: "New Chat", systemImage: "square.and.pencil", keys: ["⌘", "N"], action: .newChat),
                PaletteItem(id: "t", title: "To-dos", systemImage: "checklist", action: .open(.todos)),
            ]), onChoose: { _ in }, onClose: {}
    )
    .padding(Spacing.xLarge)
    .background(Palette.page)
}

#Preview("Palette: no results") {
    let model = SearchViewModel(client: MockClient.demo(), recents: [], commands: [])
    model.query = "zzz"
    return SearchView(model: model, onChoose: { _ in }, onClose: {})
        .padding(Spacing.xLarge)
        .background(Palette.page)
}
