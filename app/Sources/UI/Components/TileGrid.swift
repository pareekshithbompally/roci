import SwiftUI

/// A group's tiles in rows: as many as fit at `Layout.tileMinWidth`, three a row when the width is compact.
public struct TileGrid<Content: View>: View {
    private let content: Content
    @Environment(\.widthClass) private var widthClass

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        LazyVGrid(columns: columns, spacing: Spacing.small) { content }
    }

    private var columns: [GridItem] {
        guard widthClass == .regular else {
            return Array(
                repeating: GridItem(.flexible(), spacing: Spacing.small), count: Layout.tileCompactColumns)
        }
        return [GridItem(.adaptive(minimum: Layout.tileMinWidth), spacing: Spacing.small)]
    }
}

#Preview("Tile grid", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Gallery") {
        ListPage(
            phase: .loaded, empty: ListNote("No images", systemImage: "photo.on.rectangle"),
            noMatch: ListNote("No images match", systemImage: "magnifyingglass"), placeholder: .tiles
        ) {
            PageGroup("Today") {
                TileGrid {
                    ForEach(0..<9, id: \.self) { index in
                        ImageTile(url: nil, label: "Image \(index)", isSelected: index == 2)
                    }
                }
            }
        }
    }
}
