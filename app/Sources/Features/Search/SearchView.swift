import AppKit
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
    /// Where the pointer last was, so rows scrolling under a still pointer never take the selection.
    @State private var pointer: CGPoint?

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

    /// The groups, paged as they scroll; placeholders while the first hits load, the note when nothing matches.
    private var rows: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                PhasedList(model.phase, empty: noMatch, noMatch: noMatch) {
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
                                    item.title, ranges: item.titleRanges,
                                    detail: item.detail.map { HighlightedText(text: $0, ranges: item.detailRanges) },
                                    systemImage: item.systemImage, isSelected: item.id == model.selected?.id,
                                    hovers: false
                                ) {
                                    if !item.keys.isEmpty { KeyCaps(item.keys) }
                                }
                            }
                            .buttonStyle(.plain)
                            // One highlight: a moving pointer moves the selection, as the arrow keys do.
                            .onContinuousHover { phase in
                                guard case .active = phase, NSEvent.mouseLocation != pointer else { return }
                                pointer = NSEvent.mouseLocation
                                model.selection = item.id
                            }
                        }
                    }
                }
            }
            .padding(Spacing.small)
        }
        .frame(maxHeight: Layout.paletteHeight)
        .fixedSize(horizontal: false, vertical: true)
        .loadsMore(model.phase.paging(hasMore: model.hasMore) { Task { await model.loadMore() } })
        .scrollEdgeFade()
    }

    private var noMatch: ListNote {
        ListNote(String(localized: "No results for “\(model.query)”"), systemImage: "magnifyingglass")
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
