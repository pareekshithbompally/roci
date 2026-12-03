import SwiftUI
import UI

/// A composer control that opens a popover: an icon, an optional title and a chevron, quiet until hovered.
struct ComposerChip<Popover: View>: View {
    let title: String?
    let systemImage: String?
    var help: String = ""
    @ViewBuilder let popover: (_ close: @escaping () -> Void) -> Popover
    @State private var isOpen = false
    @State private var isHovered = false

    var body: some View {
        Button {
            isOpen.toggle()
        } label: {
            HStack(spacing: Spacing.xSmall) {
                if let systemImage { Image(systemName: systemImage) }
                if let title {
                    Text(title).lineLimit(1)
                    Image(systemName: "chevron.down").font(Typography.caption.weight(.semibold))
                }
            }
            .font(Typography.body)
            .foregroundStyle(Palette.secondaryText)
            .padding(.horizontal, Spacing.small)
            .frame(height: Layout.composerControl)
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
