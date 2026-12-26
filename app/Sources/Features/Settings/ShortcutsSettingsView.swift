#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Shortcuts: the keys the app answers to, in the app and anywhere on the Mac (view only, as in the old app).
    struct ShortcutsSettingsView: View {
        let appName: String
        let header: PaneHeader

        var body: some View {
            SettingsPage(header: header) {
                section(
                    .inApp, title: String(localized: "In \(appName)"),
                    footer: String(localized: "These work while a \(appName) window is in front."))
                section(
                    .anywhere, title: String(localized: "Anywhere on Your Mac"),
                    footer: String(localized: "These work from any app. Changing shortcuts comes in a later version."))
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
    }

    #Preview("Shortcuts", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        ShortcutsSettingsView(
            appName: "App", header: SettingsPane.shortcuts.header(appName: "App"))
    }
#endif
