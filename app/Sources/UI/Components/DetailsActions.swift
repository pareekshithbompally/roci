import SwiftUI

/// A details popover's actions in one line: the first in words, the rest as symbols, so they fit however many there are.
struct DetailsActions<Actions: View>: View {
    @ViewBuilder let actions: Actions

    var body: some View {
        // Styled before they are split: a button keeps the style it had when it was read.
        Group(subviews: styled) { buttons in
            if let main = buttons.first {
                HStack(spacing: Spacing.xSmall) {
                    main.labelStyle(MainActionLabelStyle()).fixedSize()
                    Spacer(minLength: Spacing.small)
                    ForEach(buttons.dropFirst()) { $0 }.labelStyle(GlyphActionLabelStyle())
                }
            }
        }
    }

    private var styled: some View {
        actions
            .menuStyle(.button)
            .menuIndicator(.hidden)
            .buttonStyle(DetailsActionStyle())
    }
}

/// The main action: its symbol and words on a filled ground.
private struct MainActionLabelStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: Spacing.xSmall) {
            configuration.icon
            configuration.title
        }
        .padding(.horizontal, Spacing.small)
        .frame(height: Control.small)
        .background(Palette.fill, in: .rect(cornerRadius: Radius.small))
    }
}

/// A further action: its symbol alone, every one in the same square; its words stay for VoiceOver.
private struct GlyphActionLabelStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.icon
            .frame(width: Control.small, height: Control.small)
            .accessibilityRepresentation { configuration.title }
    }
}

/// An action's ground while hovered, and its dimming while pressed.
private struct DetailsActionStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        DetailsActionButton(configuration: configuration)
    }
}

private struct DetailsActionButton: View {
    let configuration: ButtonStyleConfiguration
    @State private var isHovered = false

    var body: some View {
        configuration.label
            .font(Typography.body)
            .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
            .opacity(configuration.isPressed ? Palette.hoverDim : 1)
            .contentShape(.rect)
            .onHover { isHovered = $0 }
    }
}

#Preview("Details actions", traits: .fixedLayout(width: Layout.detailsPopoverWidth, height: Layout.previewShort)) {
    DetailsActions {
        ItemAction("Mark as Done", systemImage: "checkmark.circle") {}
        ItemAction("Edit…", systemImage: "pencil") {}
        ItemAction("Delete…", systemImage: "trash", role: .destructive) {}
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
