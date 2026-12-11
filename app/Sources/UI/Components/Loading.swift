import SwiftUI

extension View {
    /// Content whose data may not have arrived (docs/design-system.md §6): the `Skeleton` while loading, then the
    /// content crossfading in once; later reloads change values in place with no animation.
    public func loading(_ isLoading: Bool) -> some View {
        modifier(LoadingModifier(isLoading: isLoading))
    }
}

/// The loading swap: one crossfade (`Motion.standard`, instant under Reduce Motion), scoped to this view alone.
private struct LoadingModifier: ViewModifier {
    let isLoading: Bool

    func body(content: Content) -> some View {
        ZStack(alignment: .topLeading) {
            if isLoading {
                Skeleton().transition(.opacity)
            } else {
                VStack(alignment: .leading, spacing: 0) { content }.transition(.opacity)
            }
        }
        .motion(Motion.standard, value: isLoading)
    }
}

#Preview("Loading", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    ScrollView {
        SettingsSection("Loading") {
            SettingsRow("Show tool activity") { Toggle("", isOn: .constant(true)).settingsSwitch() }
        }
        .loading(true)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
