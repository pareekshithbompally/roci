import SwiftUI

/// The one empty state (docs/design-system.md §5): a symbol, a title and an optional line, sized for the space it
/// fills, quiet. Wraps the system's `ContentUnavailableView` in the app's type.
public struct EmptyState: View {
    private let title: String
    private let systemImage: String
    private let message: String?

    public init(_ title: String, systemImage: String, message: String? = nil) {
        self.title = title
        self.systemImage = systemImage
        self.message = message
    }

    public var body: some View {
        ContentUnavailableView {
            Label {
                Text(title).font(Typography.title3)
            } icon: {
                Image(systemName: systemImage).fontWeight(SymbolWeight.line)
            }
        } description: {
            if let message { Text(message).font(Typography.body) }
        }
        .foregroundStyle(Palette.secondaryText)
    }
}

#Preview("Empty state") {
    EmptyState("No results", systemImage: "magnifyingglass", message: "Try other words.")
        .frame(width: Layout.paletteWidth, height: Layout.menuMaxHeight)
        .background(Palette.page)
}
