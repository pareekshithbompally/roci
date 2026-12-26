#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Integrations: macOS's apps, Hex, coding agents and the app's links, as the old app grouped them.
    struct IntegrationsSettingsView: View {
        let model: IntegrationsViewModel
        let system: any SystemServices
        let header: PaneHeader
        @Environment(\.scenePhase) private var scenePhase

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                ForEach(Array(IntegrationsViewModel.systemKinds.enumerated()), id: \.element) { index, kind in
                    systemSection(kind, title: index == 0 ? String(localized: "macOS") : nil)
                }
                hexSection
                agentsSection
                linksSection
            }
            .task { await model.load() }
            .onChange(of: scenePhase) { _, phase in
                if phase == .active { Task { await model.refreshAccess() } }
            }
        }

        // MARK: macOS

        private func systemSection(_ kind: IntegrationKind, title: String?) -> some View {
            let setting = model.setting(kind)
            let permission = IntegrationApps.permission(kind)
            let access = permission.flatMap { model.access[$0] } ?? .unknown
            let denied = access == .deniedInSettings
            return SettingsSection(title, footer: IntegrationsWords.footer(kind, denied: denied, app: model.appName)) {
                switchRow(kind)
                if let permission, setting.enabled || access != .allowed {
                    SettingsRow(String(localized: "macOS access")) {
                        PermissionAction(
                            access, onAsk: { Task { await model.requestAccess(permission) } },
                            onOpenSettings: { model.openSettings(permission) })
                    }
                }
                if kind == .reminders, setting.enabled, access == .allowed, !model.reminderLists.isEmpty {
                    SettingsRow(String(localized: "List")) {
                        Picker(
                            String(localized: "Reminders list"),
                            selection: .saving(setting.listId ?? "") { await model.setReminderList($0) }
                        ) {
                            ForEach(model.reminderLists) { Text($0.title).tag($0.id) }
                        }
                        .settingsMenu()
                    }
                }
            }
        }

        /// An integration's own row: its app's icon, its name, its switch.
        private func switchRow(_ kind: IntegrationKind) -> some View {
            let title = IntegrationsWords.title(kind)
            return SettingsRow(title, glyph: glyph(kind)) {
                Toggle(
                    String(localized: "Use \(title)"),
                    isOn: .saving(model.setting(kind).enabled) { await model.setEnabled(kind, $0) }
                )
                .settingsSwitch()
            }
        }

        private func glyph(_ kind: IntegrationKind) -> Glyph {
            if let image = IntegrationApps.bundleId(kind).flatMap(system.icon(bundleId:)) { return .art(image) }
            return .symbol(IntegrationsWords.symbol(kind))
        }

        // MARK: Hex

        private var hexSection: some View {
            SettingsSection(
                String(localized: "Apps"), footer: IntegrationsWords.footer(.hex, denied: false, app: model.appName)
            ) {
                switchRow(.hex)
                if model.setting(.hex).enabled {
                    SettingsRow(String(localized: "Hex app")) {
                        if model.hexRunning {
                            SettingsValue(String(localized: "Running"))
                        } else {
                            Button(String(localized: "Open Hex"), action: model.openHex)
                        }
                    }
                    SettingsRow(String(localized: "New meetings")) {
                        SettingsValue(IntegrationsWords.watch(model.hexSync.watch))
                    }
                    SettingsRow(String(localized: "Meetings"), detail: IntegrationsWords.sync(model.hexSync)) {
                        Button(model.hexSync.syncing ? String(localized: "Syncing…") : String(localized: "Sync now")) {
                            Task { await model.syncHex() }
                        }
                        .disabled(model.hexSync.syncing)
                    }
                }
            }
        }

        // MARK: Coding agents

        private var agentsSection: some View {
            SettingsSection(
                String(localized: "Coding agents"),
                footer: String(localized: "Coding agents get \(model.appName)’s MCP Server.")
            ) {
                SettingsRow(
                    String(localized: "\(model.appName) MCP server"), detail: IntegrationsWords.server(model.host),
                    glyph: .symbol("server.rack"))
                SettingsRow(
                    String(localized: "Add \(model.appName) to available agents"),
                    detail: IntegrationsWords.agents(model, app: model.appName)
                ) {
                    if model.agentsOutdated {
                        Button(String(localized: "Update")) { Task { await model.setAgents(true) } }
                    }
                    Toggle(
                        String(localized: "Add \(model.appName) to available agents"),
                        isOn: .saving(model.agentsOn) { await model.setAgents($0) }
                    )
                    .settingsSwitch()
                    .disabled(model.availableAgents.isEmpty || model.changingAgents)
                }
                if let launch = model.host?.launch {
                    let command = launch.shellLine
                    SettingsRow(
                        String(localized: "Other agents"),
                        detail: String(localized: "Add a local (stdio) MCP server named “\(launch.name)” that runs:")
                            + "\n" + command
                    ) {
                        CopyButton(command, help: String(localized: "Copy command"))
                    }
                }
            }
        }

        // MARK: Links

        private var linksSection: some View {
            SettingsSection(
                String(localized: "URL actions"),
                footer: String(
                    localized:
                        "Links that control \(model.appName) from other apps. Open one from Shortcuts, Raycast, Alfred, a note or a browser, and \(model.appName) does it without you switching to it. Click the copy button beside a link, then paste it wherever that app asks for a URL."
                )
            ) {
                ForEach(model.links) { link in
                    SettingsRow(link.link, detail: IntegrationsWords.link(link.kind, app: model.appName)) {
                        CopyButton(link.link, help: String(localized: "Copy link"))
                    }
                }
            }
        }
    }

    /// The words of Settings › Integrations (Rust sends the facts).
    enum IntegrationsWords {
        static func title(_ kind: IntegrationKind) -> String {
            switch kind {
            case .calendar: String(localized: "Calendar")
            case .reminders: String(localized: "Reminders")
            case .appleNotes: String(localized: "Notes")
            case .spotlight: String(localized: "Spotlight")
            case .hex: String(localized: "Hex")
            case .appleIntelligence: String(localized: "Apple Intelligence")
            }
        }

        /// The symbol a row shows when its app's icon isn't on this Mac.
        static func symbol(_ kind: IntegrationKind) -> String {
            switch kind {
            case .calendar: "calendar"
            case .reminders: "checklist"
            case .appleNotes: "note.text"
            case .spotlight: "magnifyingglass"
            case .hex, .appleIntelligence: "waveform"
            }
        }

        /// What it does, and where to turn it back on when macOS refused.
        static func footer(_ kind: IntegrationKind, denied: Bool, app: String) -> String {
            let description =
                switch kind {
                case .calendar: String(localized: "Get notified before meetings and record them.")
                case .reminders: String(localized: "Action items in Reminders, kept in sync.")
                case .appleNotes: String(localized: "Save meetings to the “\(app)” folder.")
                case .spotlight: String(localized: "Find meetings from Spotlight (⌘Space).")
                case .hex:
                    String(
                        localized: "Hex’s speech models and meetings in \(app). Deleting in Hex keeps \(app)’s copy.")
                case .appleIntelligence: ""
                }
            guard denied else { return description }
            let hint =
                switch kind {
                case .calendar: String(localized: "\(app) is off in System Settings › Privacy & Security › Calendars.")
                case .reminders: String(localized: "\(app) is off in System Settings › Privacy & Security › Reminders.")
                case .appleNotes:
                    String(localized: "\(app) is off in System Settings › Privacy & Security › Automation › Notes.")
                default: ""
                }
            return description + " " + hint
        }

        static func watch(_ state: HexWatchState?) -> String {
            switch state {
            case .live: String(localized: "Arrive as they finish")
            case .labsOff: String(localized: "Turn on Labs › Meeting finished event in Hex")
            case .waiting, nil: String(localized: "Waiting for Hex")
            }
        }

        /// The last catch-up: why it didn't run, what it couldn't import, or when it ran.
        static func sync(_ state: HexSyncState) -> String? {
            if let error = state.error { return error }
            if state.failed > 0 {
                return String(localized: "\(state.failed) meetings couldn’t be imported. Sync now to try again.")
            }
            return state.lastSyncedAt.map {
                String(localized: "Synced \($0.formatted(.relative(presentation: .named)))")
            }
        }

        static func server(_ host: McpHostStatus?) -> String {
            guard let host else { return String(localized: "Starting") }
            if let error = host.error { return error }
            guard host.listening else { return String(localized: "Starting") }
            return host.clients > 0
                ? String(localized: "\(host.clients) agents connected") : String(localized: "Ready")
        }

        /// What the agents switch does for the agents found, or that none is here.
        @MainActor static func agents(_ model: IntegrationsViewModel, app: String) -> String {
            let names = model.availableAgents.map { agent(agent: $0.id) }
            guard !names.isEmpty else {
                let supported = CodingAgentKind.allCases.map { agent(agent: $0) }.formatted(.list(type: .or))
                return String(localized: "No supported agent on this Mac: \(supported).")
            }
            let list = names.formatted(.list(type: .and))
            if model.agentsOutdated {
                return String(localized: "Added for a copy of \(app) that has moved. Update to fix.")
            }
            return model.agentsOn
                ? String(localized: "Added to \(list). Start a new session to use \(app)’s tools.")
                : String(localized: "Adds \(app)’s MCP server to \(list).")
        }

        static func agent(agent: CodingAgentKind) -> String {
            switch agent {
            case .claudeCode: "Claude Code"
            case .codex: "Codex"
            case .opencode: "OpenCode"
            }
        }

        static func link(_ kind: UrlActionKind, app: String) -> String {
            switch kind {
            case .record: String(localized: "Start recording. The menu bar icon turns red.")
            case .stop: String(localized: "Stop recording and transcribe.")
            case .ask: String(localized: "Ask in a new chat. Put the question after q=.")
            case .meeting: String(localized: "Open a meeting by its ID.")
            case .show: String(localized: "Bring up \(app).")
            case .settings: String(localized: "Open Settings.")
            }
        }
    }
#endif
