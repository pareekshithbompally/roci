import SwiftUI

/// One of an item's actions: its symbol and words in a menu; in a details popover, the symbol with its words as a tooltip.
public struct ItemAction: View {
    private let title: String
    private let systemImage: String
    private let role: ButtonRole?
    private let action: () -> Void

    public init(_ title: String, systemImage: String, role: ButtonRole? = nil, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.role = role
        self.action = action
    }

    public var body: some View {
        Button(role: role, action: action) {
            Label(title, systemImage: systemImage)
                .foregroundStyle(color)
        }
        // In a menu macOS colours the icon; elsewhere the style above does.
        .systemIcons()
        .help(title)
    }

    private var color: Color { role == .destructive ? Palette.failure : Palette.primaryText }
}

#Preview("Item actions") {
    HStack {
        ItemAction("Edit…", systemImage: "pencil") {}
        ItemAction("Delete…", systemImage: "trash", role: .destructive) {}
    }
    .labelStyle(.iconOnly)
    .padding(Spacing.large)
    .background(Palette.page)
}
