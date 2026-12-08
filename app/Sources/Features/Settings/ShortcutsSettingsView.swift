import Client
import SwiftUI
import UI

/// Settings › Shortcuts: the keys the app answers to, in the app and anywhere on the Mac (view only, as in the old app),
/// and the access dictating into other apps needs.
struct ShortcutsSettingsView: View {
    let appName: String
    let system: any SystemServices
    let header: PaneHeader
    @State private var access: [SystemPermission: PermissionAction.State] = [:]
    @Environment(\.scenePhase) private var scenePhase

    /// What pasting into other apps needs; posting keys shows only where macOS asks for it apart (27.3 and later).
    private static let dictationPermissions: [SystemPermission] = [.accessibility, .postEvents]

    var body: some View {
        SettingsPage(header: header) {
            section(
                .inApp, title: String(localized: "In \(appName)"),
                footer: String(localized: "These work while a \(appName) window is in front."))
            section(
                .anywhere, title: String(localized: "Anywhere on Your Mac"),
                footer: String(localized: "These work from any app. Changing shortcuts comes in a later version."))
            SettingsSection(
                String(localized: "Dictating into Other Apps"),
                footer: String(
                    localized:
                        "\(appName) pastes your words where your cursor is. When it can’t, they stay on the clipboard and in Dictations."
                )
            ) {
                ForEach(Self.dictationPermissions, id: \.self) { permission in
                    let state = access[permission] ?? .unknown
                    if state != .unknown {
                        SettingsRow(Self.title(permission)) {
                            PermissionAction(
                                state,
                                onAsk: { Task { await request(permission) } },
                                onOpenSettings: { system.openSettings(permission.settingsPane) })
                        }
                    }
                }
            }
        }
        .task { await refresh() }
        // Coming back from System Settings shows what was turned on there.
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await refresh() } }
        }
    }

    private func section(_ scope: AppShortcut.Scope, title: String, footer: String) -> some View {
        SettingsSection(title, footer: footer) {
            ForEach(AppShortcut.all.filter { $0.scope == scope }) { shortcut in
                SettingsRow(shortcut.title(appName: appName), glyph: .symbol(shortcut.symbol)) {
                    KeyCaps(shortcut.keyCaps)
                }
            }
        }
    }

    private static func title(_ permission: SystemPermission) -> String {
        switch permission {
        case .postEvents: String(localized: "Paste into other apps")
        default: String(localized: "Accessibility")
        }
    }

    private func refresh() async {
        for permission in Self.dictationPermissions {
            access[permission] = await system.access(permission)
        }
    }

    private func request(_ permission: SystemPermission) async {
        access[permission] = await system.requestAccess(permission)
    }
}

#Preview("Shortcuts", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    ShortcutsSettingsView(
        appName: "App", system: PreviewSystemServices(), header: SettingsPane.shortcuts.header(appName: "App"))
}
