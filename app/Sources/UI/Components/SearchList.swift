import SwiftUI

/// A sheet's searchable list: the search field over a fixed-height card of rows with dividers between, a note when none
/// match, a spinner while `items` is nil. The caller filters `items` by `query`.
public struct SearchList<Item: Identifiable, Row: View>: View {
    @Binding private var query: String
    private let prompt: String
    private let items: [Item]?
    private let empty: String
    private let loading: String
    private let row: (Item) -> Row

    public init(
        _ prompt: String, query: Binding<String>, items: [Item]?, empty: String, loading: String,
        @ViewBuilder row: @escaping (Item) -> Row
    ) {
        _query = query
        self.prompt = prompt
        self.items = items
        self.empty = empty
        self.loading = loading
        self.row = row
    }

    public var body: some View {
        SearchField(prompt, text: $query)
        if let items {
            ContentCard {
                if items.isEmpty {
                    Text(empty)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: Spacing.small) {
                            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                                if index > 0 { Divider() }
                                row(item)
                            }
                        }
                    }
                }
            }
            .frame(height: Layout.sheetListHeight)
        } else {
            ProgressView(loading)
                .controlSize(.small)
                .frame(maxWidth: .infinity)
                .frame(height: Layout.sheetListHeight)
        }
    }
}

private struct PreviewItem: Identifiable {
    let id: String
}

#Preview("Search list", traits: .fixedLayout(width: Layout.paletteWidth, height: Layout.previewTall)) {
    @Previewable @State var query = ""
    VStack(spacing: Spacing.medium) {
        SearchList(
            "Search models", query: $query, items: ["gpt-6-luna", "gpt-image-2"].map(PreviewItem.init),
            empty: "No models found", loading: "Loading models…"
        ) { Text($0.id) }
        SearchList(
            "Search models", query: $query, items: [PreviewItem](), empty: "No models found",
            loading: "Loading models…"
        ) { Text($0.id) }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
