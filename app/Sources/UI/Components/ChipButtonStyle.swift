import SwiftUI

/// The look of a quiet control in a bar (the composer's model and thinking menus, +): 28 high, body type, secondary
/// until hovered or pressed (docs/design-system.md §5). Native menus take it with `.menuStyle(.button)`.
public struct ChipButtonStyle: ButtonStyle {
    public init() {}

    public func makeBody(configuration: Configuration) -> some View {
        ChipLabel(label: configuration.label, isPressed: configuration.isPressed)
    }

    private struct ChipLabel<Label: View>: View {
        let label: Label
        let isPressed: Bool
        @State private var isHovered = false

        var body: some View {
            label
                .font(Typography.body)
                .foregroundStyle(isHovered || isPressed ? Palette.primaryText : Palette.secondaryText)
                .padding(.horizontal, Spacing.small)
                .frame(minWidth: Control.small, minHeight: Control.small)
                .background(
                    isPressed ? Palette.pressed : isHovered ? Palette.fill : .clear,
                    in: .rect(cornerRadius: Radius.small)
                )
                .contentShape(.rect)
                .onHover { isHovered = $0 }
        }
    }
}

extension ButtonStyle where Self == ChipButtonStyle {
    public static var chip: ChipButtonStyle { ChipButtonStyle() }
}

#Preview("Chip") {
    HStack {
        Button {
        } label: {
            Label("Add", systemImage: "plus").labelStyle(.iconOnly)
        }
        Menu {
            Button("One") {}
        } label: {
            HStack(spacing: Spacing.xSmall) {
                LogoTile("openai", size: IconSize.small)
                Text("GPT-4.1 mini")
            }
        }
        .menuStyle(.button)
        .menuIndicator(.visible)
        .fixedSize()
    }
    .buttonStyle(.chip)
    .padding(Spacing.large)
    .background(Palette.page)
}
