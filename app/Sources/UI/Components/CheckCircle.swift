import SwiftUI

/// A to-do's tick, as Reminders draws it: an open circle, or filled with a check once done; a click toggles it.
public struct CheckCircle: View {
    private let isOn: Bool
    private let label: String
    private let action: () -> Void

    public init(isOn: Bool, label: String, action: @escaping () -> Void) {
        self.isOn = isOn
        self.label = label
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: isOn ? "checkmark.circle.fill" : "circle")
                .font(.system(size: IconSize.small))
                .foregroundStyle(isOn ? Palette.copper : Palette.tertiaryText)
                .frame(width: IconSize.rowGlyph, height: IconSize.rowGlyph)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(label))
        .accessibilityAddTraits(.isToggle)
        .accessibilityValue(isOn ? Text("On") : Text("Off"))
    }
}

#Preview("Check circles", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    HStack(spacing: Spacing.large) {
        CheckCircle(isOn: false, label: "Done") {}
        CheckCircle(isOn: true, label: "Done") {}
    }
    .padding(Layout.sectionGap)
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    .background(Palette.page)
}
