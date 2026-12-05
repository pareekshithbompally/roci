import SwiftUI

extension View {
    /// Content whose data may not have arrived (docs/design-system.md §6, Loading):
    /// - loading: its real layout as Apple's placeholder redaction, no control values, not interactive;
    /// - loaded: the content, built with its data, crossfading over the placeholders once (`Motion.standard`, instant
    ///   under Reduce Motion). The two are separate layers, so nothing inside the content animates from a default to
    ///   its value;
    /// - reloaded later: the content stays and its values change in place with no animation.
    public func loading(_ isLoading: Bool) -> some View {
        modifier(LoadingModifier(isLoading: isLoading))
    }
}

private struct LoadingModifier: ViewModifier {
    let isLoading: Bool

    func body(content: Content) -> some View {
        // Each layer is one view (its own stack), so content of several rows never draws them on top of each other.
        ZStack(alignment: .topLeading) {
            if isLoading {
                layer(content)
                    .redacted(reason: .placeholder)
                    .disabled(true)
                    .accessibilityHidden(true)
                    .transition(.opacity)
            } else {
                layer(content).transition(.opacity)
            }
        }
        .motion(Motion.standard, value: isLoading)
    }

    private func layer(_ content: Content) -> some View {
        VStack(alignment: .leading, spacing: 0) { content }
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
