import SwiftUI

/// Where a permission stands, at a row's end.
public struct PermissionAction: View {
    public enum State: Sendable, Equatable {
        /// Not known yet, or not offered on this device: nothing shows.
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
        case .allowed: allowed
        case .askable:
            Button(Self.ask, action: onAsk).rowAction()
        case .deniedInSettings:
            Button(String(localized: "Open Settings"), action: onOpenSettings).rowAction()
        }
    }

    /// Opens the system's own question; the App Store wants no "Allow" before it (guideline 5.1.1).
    private static var ask: String {
        #if os(iOS)
            String(localized: "Continue")
        #else
            String(localized: "Allow")
        #endif
    }

    @ViewBuilder private var allowed: some View {
        #if os(iOS)
            DoneMark(String(localized: "Allowed"))
        #else
            Label(String(localized: "Allowed"), systemImage: "checkmark")
                .font(Typography.body)
                .foregroundStyle(Palette.success)
        #endif
    }
}

extension View {
    /// A row's button as each system has it.
    fileprivate func rowAction() -> some View {
        #if os(iOS)
            buttonStyle(.pill)
        #else
            self
        #endif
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
