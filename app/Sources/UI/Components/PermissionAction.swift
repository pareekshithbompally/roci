import SwiftUI

/// Where a macOS permission stands, at a row's end: "Allowed" with a check, an "Allow" button that asks, or an "Open
/// Settings" button once macOS won't ask again (docs/design-system.md §5).
public struct PermissionAction: View {
    public enum State: Sendable, Equatable {
        /// Not known yet, or not offered on this Mac: nothing shows.
        case unknown
        case allowed
        case askable
        case deniedInSettings
    }

    private let state: State
    private let onAsk: () -> Void
    private let onOpenSettings: () -> Void

    public init(_ state: State, onAsk: @escaping () -> Void, onOpenSettings: @escaping () -> Void) {
        self.state = state
        self.onAsk = onAsk
        self.onOpenSettings = onOpenSettings
    }

    public var body: some View {
        switch state {
        case .unknown:
            EmptyView()
        case .allowed:
            Label(String(localized: "Allowed"), systemImage: "checkmark")
                .font(Typography.body)
                .foregroundStyle(Palette.success)
        case .askable:
            Button(String(localized: "Allow"), action: onAsk)
        case .deniedInSettings:
            Button(String(localized: "Open Settings"), action: onOpenSettings)
        }
    }
}

#Preview("Permission actions") {
    SettingsSection {
        SettingsRow("Allowed") { PermissionAction(.allowed, onAsk: {}, onOpenSettings: {}) }
        SettingsRow("Not asked yet") { PermissionAction(.askable, onAsk: {}, onOpenSettings: {}) }
        SettingsRow("Turned off") { PermissionAction(.deniedInSettings, onAsk: {}, onOpenSettings: {}) }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
