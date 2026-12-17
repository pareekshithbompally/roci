import SwiftUI

/// A popover's row that opens more rows beside it, as a submenu does: when the pointer rests on it, or on a click.
public struct SubmenuRow<Content: View>: View {
    private let title: String
    private let detail: String
    private let systemImage: String
    @Binding private var isOpen: Bool
    private let content: () -> Content
    @State private var isHovered = false

    public init(
        _ title: String, detail: String, systemImage: String, isOpen: Binding<Bool>,
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.title = title
        self.detail = detail
        self.systemImage = systemImage
        _isOpen = isOpen
        self.content = content
    }

    public var body: some View {
        Button {
            isOpen = true
        } label: {
            Row(
                title, detail: HighlightedText(text: detail), systemImage: systemImage, isSelected: isOpen
            ) {
                Image(systemName: "chevron.right")
                    .font(Typography.caption)
                    .fontWeight(SymbolWeight.control)
                    .foregroundStyle(Palette.tertiaryText)
            }
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        // A pointer crossing it on its way to an open submenu doesn't take that submenu's place.
        .task(id: isHovered) {
            guard isHovered else { return }
            try? await Task.sleep(for: .seconds(Motion.submenuRest))
            if !Task.isCancelled { isOpen = true }
        }
        .menuPopover(isPresented: $isOpen, arrowEdge: .trailing, width: Layout.menuMinWidth, rows: content)
    }
}

#Preview("Submenu rows") {
    VStack(spacing: .zero) {
        SubmenuRow("Create", detail: "1 of 3 on", systemImage: "wand.and.stars", isOpen: .constant(false)) {}
        SubmenuRow("Apple Apps", detail: "Off", systemImage: "apple.logo", isOpen: .constant(false)) {}
    }
    .frame(width: Layout.menuMaxWidth)
    .padding(Spacing.small)
    .background(Palette.raised)
}
