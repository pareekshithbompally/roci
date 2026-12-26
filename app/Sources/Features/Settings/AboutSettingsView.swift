#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › About: the app, its version and source, the projects it builds on, and the trademarks it names.
    struct AboutSettingsView: View {
        let system: any SystemServices
        let pane: SettingsPane
        /// Shows the first-run setup again (General's onboarded setting).
        let runSetupAgain: () async -> Void

        /// The pages About opens.
        enum Page: Hashable {
            case acknowledgements
            case item(Acknowledgements.Item)
        }

        private var identity: AppIdentity { system.identity }
        private let acknowledgements = Acknowledgements.bundled

        var body: some View {
            SettingsPage(header: header) {
                SettingsSection {
                    SettingsRow(String(localized: "Version")) { SettingsValue(identity.version) }
                    SettingsAction(String(localized: "Check for Updates…"), action: system.checkForUpdates)
                        .disabled(!system.canCheckForUpdates)
                    SettingsAction(String(localized: "Run Setup Again…")) { Task { await runSetupAgain() } }
                    SettingsLink(String(localized: "Acknowledgements"), value: Page.acknowledgements)
                }
                SettingsProse(String(localized: "Trademarks"), paragraphs: acknowledgements.trademarks)
            }
            .navigationDestination(for: Page.self) { page in
                switch page {
                case .acknowledgements: acknowledgementsPage
                case .item(let item): itemPage(item)
                }
            }
        }

        private var header: PaneHeader {
            PaneHeader(
                art: pane.art, title: identity.displayName,
                description: pane.description(appName: identity.displayName),
                caption: String(localized: "Version \(identity.version)"),
                link: identity.repository.map {
                    PaneHeader.HeaderLink(
                        String(localized: "\(identity.displayName) on GitHub"), url: $0, icon: Art.mark("github"))
                },
                footnote: identity.copyright.isEmpty ? nil : identity.copyright)
        }

        private var acknowledgementsPage: some View {
            SettingsPage(String(localized: "Acknowledgements")) {
                ForEach(acknowledgements.groups) { group in
                    SettingsSection(group.title, footer: group.description) {
                        ForEach(group.items) { item in
                            SettingsLink(item.name, value: Page.item(item)) { SettingsValue(item.license) }
                        }
                    }
                }
            }
        }

        private func itemPage(_ item: Acknowledgements.Item) -> some View {
            SettingsPage(item.name) {
                let notice = [item.copyright, item.notice].compactMap(\.self)
                if !notice.isEmpty { SettingsProse(paragraphs: [notice.joined(separator: "\n")]) }
                if let text = item.licenseText {
                    SettingsProse(String(localized: "Licence"), paragraphs: [text], monospaced: true)
                } else {
                    SettingsSection(String(localized: "Licence")) { SettingsRow(item.license) }
                }
                SettingsSection {
                    SettingsAction(String(localized: "Open Website")) { system.open(item.url) }
                }
            }
        }
    }

    #Preview("About", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        NavigationStack {
            AboutSettingsView(system: PreviewSystemServices(), pane: .about, runSetupAgain: {})
        }
    }
#endif
