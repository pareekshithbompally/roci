import SwiftUI

extension View {
    /// Content whose data hasn't arrived: drawn in its real layout as Apple's placeholder redaction, not interactive, and
    /// hidden from VoiceOver. When it arrives the real content fades in place (`Motion.standard`, instant under Reduce
    /// Motion), so nothing jumps (docs/design-system.md §6).
    public func loading(_ isLoading: Bool) -> some View {
        modifier(LoadingModifier(isLoading: isLoading))
    }
}

private struct LoadingModifier: ViewModifier {
    let isLoading: Bool

    func body(content: Content) -> some View {
        content
            .redacted(reason: isLoading ? .placeholder : [])
            .disabled(isLoading)
            .accessibilityHidden(isLoading)
            .motion(Motion.standard, value: isLoading)
    }
}

/// Settings rows standing in for a list that is loading (providers, servers): the shape of a row, redacted.
public struct SettingsPlaceholderRows: View {
    private let count: Int

    public init(count: Int = 2) {
        self.count = count
    }

    public var body: some View {
        ForEach(0..<count, id: \.self) { _ in
            SettingsRow(Self.sample, glyph: .symbol("circle")) { Text(Self.sample) }
        }
        .redacted(reason: .placeholder)
        .accessibilityLabel(Text("Loading"))
    }

    /// The text the bars take their shape from; never shown.
    private static let sample = "Placeholder"
}

#Preview("Loading", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack(spacing: Spacing.large) {
        SettingsSection("Loading") {
            SettingsRow("Show tool activity") { Toggle("", isOn: .constant(true)).settingsSwitch() }
        }
        .loading(true)
        SettingsSection("A list loading") { SettingsPlaceholderRows() }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
