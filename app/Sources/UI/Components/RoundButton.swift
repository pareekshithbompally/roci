import SwiftUI

/// A round button (Send ⇄ Stop, the voice pill's ✕, jump to the end): its role sets its look, greyed while disabled.
public struct RoundButton: View {
    public enum Role: Sendable {
        /// The one forward action: filled copper (Send).
        case primary
        /// Ends what is running, keeping its work: outlined (Stop).
        case secondary
        /// Throws the work away: a quiet red ground (the voice pill's ✕).
        case cancel
        /// Starts a meeting recording: the red dot, bare.
        case record
        /// Over content: Liquid Glass, the glyph in the text colour (jump to the end).
        case overlay
        /// The iPhone's main button: the app's copper, white on it (Dictate, Done).
        case copper
        /// The iPhone's way out of something, on a grey ground.
        case quiet
    }

    public enum Size: Sendable {
        /// 28, or 36 on the iPhone.
        case regular
        #if os(iOS)
            /// At the thumb: 48.
            case bar
        #endif
    }

    private let systemImage: String
    private let role: Role
    private let help: String
    private let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled
    @ScaledSize private var side: CGFloat
    @ScaledSize private var type: CGFloat

    public init(
        systemImage: String, role: Role, size: Size = .regular, help: String, action: @escaping () -> Void
    ) {
        self.systemImage = systemImage
        self.role = role
        self.help = help
        self.action = action
        let measures = size.measures
        _side = ScaledSize(wrappedValue: measures.side, limit: Layout.controlGrowth)
        _type = ScaledSize(wrappedValue: measures.type, limit: Layout.controlGrowth)
    }

    public var body: some View {
        Button(action: action) {
            surface(
                Image(systemName: systemImage)
                    .font(.system(size: type, weight: SymbolWeight.control))
                    .foregroundStyle(glyph)
                    .contentTransition(.symbolEffect(.replace))
                    .frame(width: side, height: side)
            )
            .overlay {
                if role == .secondary { Circle().strokeBorder(Palette.strongHairline) }
            }
            .touchTarget(.circle)
        }
        // One button changing what it does in place (Send ⇄ Stop ⇄ Record): the glyph swaps, the fill blends.
        .motion(Motion.quick, value: systemImage)
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
    }

    /// Its ground: native glass over content (`overlay`), else the role's fill.
    @ViewBuilder private func surface(_ label: some View) -> some View {
        switch role {
        case .overlay: label.glassEffect(.regular.interactive(), in: .circle)
        case .copper where isEnabled: label.background(Palette.copper, in: .circle)
        default: label.background(ground, in: .circle)
        }
    }

    private var glyph: Color {
        guard isEnabled else { return Palette.tertiaryText }
        return switch role {
        case .primary: Palette.page
        case .secondary, .overlay: Palette.primaryText
        case .cancel, .record: Palette.failure
        case .copper: Palette.onAccent
        case .quiet: Palette.primaryText
        }
    }

    private var ground: Color {
        guard isEnabled else { return Palette.fill }
        return switch role {
        case .primary: Palette.accent
        case .cancel: Palette.failureTint
        case .quiet: Palette.pressed
        case .secondary, .record, .overlay, .copper: .clear
        }
    }
}

extension RoundButton.Size {
    fileprivate var measures: (side: CGFloat, type: CGFloat) {
        switch self {
        case .regular: (Control.small, IconSize.xSmall)
        #if os(iOS)
            case .bar: (Control.bar, IconSize.small)
        #endif
        }
    }
}

#Preview("Round buttons") {
    HStack(spacing: Spacing.small) {
        RoundButton(systemImage: "xmark", role: .cancel, help: "Cancel") {}
        RoundButton(systemImage: "stop.fill", role: .secondary, help: "Stop") {}
        RoundButton(systemImage: "arrow.up", role: .primary, help: "Send") {}
        RoundButton(systemImage: "circle.fill", role: .record, help: "Record") {}
        RoundButton(systemImage: "arrow.down", role: .overlay, help: "Scroll to bottom") {}
        RoundButton(systemImage: "mic", role: .copper, help: "Dictate") {}
        RoundButton(systemImage: "xmark", role: .quiet, help: "Close") {}
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
