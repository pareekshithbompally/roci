#if os(iOS)
    import SwiftUI

    extension ButtonStyle where Self == PillButtonStyle {
        /// The button at a row's end (Get, Allow, Set Up): one height and weight everywhere.
        public static var pill: PillButtonStyle { PillButtonStyle() }
    }

    public struct PillButtonStyle: ButtonStyle {
        public func makeBody(configuration: Configuration) -> some View { PillFace(configuration: configuration) }
    }

    private struct PillFace: View {
        let configuration: ButtonStyleConfiguration
        @ScaledSize(limit: Layout.controlGrowth) private var height = Control.pill
        @Environment(\.isEnabled) private var isEnabled

        var body: some View {
            configuration.label
                .font(Typography.callout.weight(Typography.strongWeight))
                .foregroundStyle(isEnabled ? Palette.primaryText : Palette.tertiaryText)
                .lineLimit(1)
                .padding(.horizontal, Spacing.large)
                .frame(minHeight: height)
                .background(Palette.pressed, in: .capsule)
                .opacity(configuration.isPressed ? Palette.hoverDim : 1)
                .touchTarget(.capsule)
        }
    }

    #Preview("Pill buttons") {
        VStack(spacing: Spacing.large) {
            Button("Get") {}
            Button("Turn Off") {}
            Button("Set Up") {}.disabled(true)
            DoneMark("Ready")
        }
        .buttonStyle(.pill)
        .padding(Spacing.large)
        .background(Palette.raised)
    }
#endif
