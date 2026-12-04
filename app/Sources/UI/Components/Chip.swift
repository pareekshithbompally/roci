import SwiftUI

/// A control that opens a popover: optional icon, title and chevron, 28 high, quiet until hovered
/// (docs/design-system.md §5).
public struct Chip<Popover: View>: View {
    private let title: String?
    private let systemImage: String?
    private let help: String
    private let popover: (_ close: @escaping () -> Void) -> Popover
    @State private var isOpen = false
    @State private var isHovered = false

    public init(
        title: String?, systemImage: String? = nil, help: String = "",
        @ViewBuilder popover: @escaping (_ close: @escaping () -> Void) -> Popover
    ) {
        self.title = title
        self.systemImage = systemImage
        self.help = help
        self.popover = popover
    }

    public var body: some View {
        Button {
            isOpen.toggle()
        } label: {
            HStack(spacing: Spacing.xSmall) {
                if let systemImage {
                    Image(systemName: systemImage).fontWeight(.light).font(.system(size: IconSize.xSmall))
                }
                if let title {
                    Text(title).lineLimit(1)
                    Image(systemName: "chevron.down").font(.system(size: IconSize.xSmall * 0.7, weight: .semibold))
                }
            }
            .font(Typography.body)
            .foregroundStyle(isHovered || isOpen ? Palette.primaryText : Palette.secondaryText)
            .padding(.horizontal, Spacing.small)
            .frame(minWidth: Control.small, minHeight: Control.small)
            .background(isHovered || isOpen ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(help)
        .onHover { isHovered = $0 }
        .popover(isPresented: $isOpen, arrowEdge: .bottom) {
            popover { isOpen = false }
        }
    }
}
