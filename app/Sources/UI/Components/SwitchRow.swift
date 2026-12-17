import SwiftUI

/// A popover's row with a switch: a click anywhere on it flips it, and the popover stays open.
public struct SwitchRow: View {
    private let title: String
    private let detail: String?
    private let systemImage: String?
    private let isOn: Binding<Bool>
    @Environment(\.isEnabled) private var isEnabled

    /// `detail` is a quieter line under the title: what it does, or why it can't be used.
    public init(_ title: String, detail: String? = nil, systemImage: String? = nil, isOn: Binding<Bool>) {
        self.title = title
        self.detail = detail
        self.systemImage = systemImage
        self.isOn = isOn
    }

    public var body: some View {
        Row(title, detail: detail.map { HighlightedText(text: $0) }, systemImage: systemImage) {
            Toggle(title, isOn: isOn).settingsSwitch().accessibilityHint(detail ?? "")
        }
        .opacity(isEnabled ? 1 : Palette.disabledDim)
        .onTapGesture { isOn.wrappedValue.toggle() }
        .help(title)
    }
}

#Preview("Switch rows") {
    VStack(spacing: .zero) {
        SwitchRow("Web Search", detail: "Not available for this model", systemImage: "globe", isOn: .constant(false))
            .disabled(true)
        SwitchRow("Audio", isOn: .constant(true))
        SwitchRow("Images", isOn: .constant(false))
    }
    .frame(width: Layout.menuMaxWidth)
    .padding(Spacing.small)
    .background(Palette.raised)
}
