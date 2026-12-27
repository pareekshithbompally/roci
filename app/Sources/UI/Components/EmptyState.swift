import SwiftUI

/// The one empty state (docs/design-system.md §5): the system's `ContentUnavailableView` in the app's type, centred.
public struct EmptyState: View {
    private let title: String
    private let glyph: Glyph
    private let message: String?
    private let action: PageAction?
    private let tint: Color

    /// `action`: the one way out it offers (Open Settings, Try Again); `tint`: the symbol's colour (recording's red).
    public init(
        _ title: String, glyph: Glyph, message: String? = nil, action: PageAction? = nil,
        tint: Color = Palette.secondaryText
    ) {
        self.title = title
        self.glyph = glyph
        self.message = message
        self.action = action
        self.tint = tint
    }

    /// An empty state led by an SF Symbol.
    public init(
        _ title: String, systemImage: String, message: String? = nil, action: PageAction? = nil,
        tint: Color = Palette.secondaryText
    ) {
        self.init(title, glyph: .symbol(systemImage), message: message, action: action, tint: tint)
    }

    public var body: some View {
        ContentUnavailableView {
            Label {
                Text(title).font(Typography.title3).foregroundStyle(Palette.secondaryText)
            } icon: {
                icon
            }
        } description: {
            if let message { Text(message).font(Typography.body).foregroundStyle(Palette.secondaryText) }
        } actions: {
            if let action { Button(action.title, action: action.action).action(.primary) }
        }
        .frame(maxWidth: .infinity)
    }

    /// A symbol at the size the system gives it here; any other glyph as large as a page's badge.
    @ViewBuilder private var icon: some View {
        if case .symbol(let name) = glyph {
            Image(systemName: name).fontWeight(SymbolWeight.line).foregroundStyle(tint)
        } else {
            glyph.view(style: .line, tint: tint, size: IconSize.banner)
        }
    }
}

#Preview("Empty state with an action") {
    EmptyState(
        "Calendar access is off", systemImage: "calendar", message: "Allow access in System Settings.",
        action: PageAction("Open System Settings", systemImage: "gear") {}
    )
    .frame(width: Layout.paletteWidth, height: Layout.menuMaxHeight)
    .background(Palette.page)
}

#Preview("Empty state") {
    EmptyState("No results", systemImage: "magnifyingglass", message: "Try other words.")
        .frame(width: Layout.paletteWidth, height: Layout.menuMaxHeight)
        .background(Palette.page)
}
