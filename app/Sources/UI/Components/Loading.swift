import SwiftUI

extension View {
    /// Content whose data may not have arrived: the loading indicator until it has, then the content fading in once.
    public func loading(_ isLoading: Bool) -> some View {
        modifier(LoadingModifier(isLoading: isLoading))
    }
}

private struct LoadingModifier: ViewModifier {
    let isLoading: Bool

    func body(content: Content) -> some View {
        ZStack {
            if isLoading {
                // As tall as the scroll view it loads in, so the spinner sits in the middle of what shows.
                LoadingIndicator().containerRelativeFrame(.vertical).transition(.opacity)
            } else {
                VStack(alignment: .leading, spacing: 0) { content }.transition(.opacity)
            }
        }
        .motion(Motion.standard, value: isLoading)
    }
}

/// What a first load shows: nothing for `Motion.loadingDelay`, then a small spinner in the middle of its space.
public struct LoadingIndicator: View {
    @State private var isShown = false

    public init() {}

    public var body: some View {
        ZStack {
            if isShown { ProgressView().controlSize(.small).transition(.opacity) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .motion(Motion.standard, value: isShown)
        .task {
            try? await Task.sleep(for: Motion.loadingDelay)
            isShown = true
        }
        .accessibilityLabel(Text("Loading"))
    }
}

/// A settings list that is loading (providers, servers): one row's height holding the loading indicator.
public struct SettingsLoadingRow: View {
    public init() {}

    public var body: some View {
        LoadingIndicator().frame(minHeight: Control.settingsRow)
    }
}

#Preview("Loading", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack(spacing: Spacing.large) {
        SettingsSection("Loading") {
            SettingsRow("Show tool activity") { Toggle("", isOn: .constant(true)).settingsSwitch() }
        }
        .loading(true)
        SettingsSection("A list loading") { SettingsLoadingRow() }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
