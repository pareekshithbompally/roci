import SwiftUI

/// A 28 round button (Send ⇄ Stop, the voice pill's ✕, jump to the end): its role sets its look, greyed while disabled.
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
        /// Over content: filled in the text colour (jump to the end).
        case overlay
    }

    private let systemImage: String
    private let role: Role
    private let help: String
    private let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled

    public init(systemImage: String, role: Role, help: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.role = role
        self.help = help
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: IconSize.xSmall, weight: SymbolWeight.control))
                .foregroundStyle(glyph)
                .contentTransition(.symbolEffect(.replace))
                .frame(width: Control.small, height: Control.small)
                .background(ground, in: .circle)
                .overlay {
                    if role == .secondary { Circle().strokeBorder(Palette.strongHairline) }
                }
                .contentShape(.circle)
        }
        // One button changing what it does in place (Send ⇄ Stop ⇄ Record): the glyph swaps, the fill blends.
        .motion(Motion.quick, value: systemImage)
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
    }

    private var glyph: Color {
        guard isEnabled else { return Palette.tertiaryText }
        return switch role {
        case .primary, .overlay: Palette.page
        case .secondary: Palette.primaryText
        case .cancel, .record: Palette.failure
        }
    }

    private var ground: Color {
        guard isEnabled else { return Palette.fill }
        return switch role {
        case .primary: Palette.copper
        case .overlay: Palette.primaryText
        case .cancel: Palette.failureTint
        case .secondary, .record: .clear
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
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
