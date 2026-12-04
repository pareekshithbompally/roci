import Client
import SwiftUI
import UI

/// Settings › Shortcuts: the keys Roci answers to, in the app and anywhere on the Mac (view only, as in the old app).
struct ShortcutsSettingsView: View {
    let header: PaneHeader

    var body: some View {
        SettingsPage(header: header) {
            section(
                .inApp, title: String(localized: "In Roci"),
                footer: String(localized: "These work while a Roci window is in front."))
            section(
                .anywhere, title: String(localized: "Anywhere on Your Mac"),
                footer: String(localized: "These work from any app. Changing shortcuts comes in a later version."))
        }
    }

    private func section(_ scope: AppShortcut.Scope, title: String, footer: String) -> some View {
        SettingsSection(title, footer: footer) {
            ForEach(AppShortcut.all.filter { $0.scope == scope }) { shortcut in
                SettingsRow(shortcut.title, glyph: .symbol(shortcut.symbol)) { KeyCaps(shortcut.keyCaps) }
            }
        }
    }
}

#Preview("Shortcuts", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    ShortcutsSettingsView(header: SettingsPane.shortcuts.header(appName: "App"))
}
