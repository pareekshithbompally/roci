import Client
import SwiftUI
import UI

/// The + menu's Tools: each group of tools the next reply may use opens its switches beside it.
@MainActor struct ToolsMenu {
    let composer: ComposerViewModel
    let openSettings: (SettingsPane) -> Void

    var entries: [MenuEntry] {
        guard let menu = composer.tools else { return [] }
        return [entry(ToolRow(webSearch: menu.webSearch), icon: .symbol("globe"))] + groups(menu) + [.divider]
            + mcpSettings(menu)
    }

    private func groups(_ menu: ChatToolsMenu) -> [MenuEntry] {
        guard menu.takesTools else {
            let model = menu.model ?? String(localized: "This model")
            return [.section(String(localized: "\(model) can’t use tools. Pick a model with tool calling."))]
        }
        let servers = ToolGroup.servers(menu).map(entry)
        let titled = servers.isEmpty ? [] : [.divider, .section(String(localized: "MCP Servers"))] + servers
        return ToolGroup.builtIn(menu).map(entry) + titled
    }

    private func mcpSettings(_ menu: ChatToolsMenu) -> [MenuEntry] {
        [
            .toggle(
                String(localized: "Ask Before Running MCP Tools"), icon: .symbol("hand.raised"),
                isOn: menu.askBeforeRunning
            ) {
                set([.askBeforeRunning], on: $0)
            },
            .action(
                menu.servers.isEmpty ? String(localized: "Add MCP Server…") : String(localized: "Manage MCP Servers…"),
                icon: .symbol("gearshape")
            ) { openSettings(.mcp) },
        ]
    }

    /// A group, with its state under its name and All Tools leading its switches.
    private func entry(_ group: ToolGroup) -> MenuEntry {
        let all = MenuEntry.toggle(
            String(localized: "All Tools"), isOn: group.isOn, isEnabled: !group.usable.isEmpty
        ) { set(group.usable.map(\.change), on: $0) }
        return .submenu(
            group.name, detail: group.state, icon: .symbol(group.symbol),
            entries: [all, .divider] + group.tools.map { entry($0) })
    }

    /// One tool's switch; one that needs setting up opens the Settings pane that does it.
    private func entry(_ tool: ToolRow, icon: MenuIcon? = nil) -> MenuEntry {
        if let pane = tool.fix { return .action(tool.name, detail: tool.detail, icon: icon) { openSettings(pane) } }
        return .toggle(tool.name, detail: tool.detail, icon: icon, isOn: tool.isOn, isEnabled: tool.isUsable) {
            set([tool.change], on: $0)
        }
    }

    private func set(_ switches: [ToolSwitch], on: Bool) {
        Task { await composer.set(switches, on: on) }
    }
}

/// One tool in Tools.
private struct ToolRow {
    let name: String
    let change: ToolSwitch
    let isOn: Bool
    var isUsable = true
    /// Why it can't be used, or that it writes.
    var detail: String?
    /// The Settings pane that sets it up, while it needs that.
    var fix: SettingsPane?

    init(_ name: String, _ change: ToolSwitch, _ tool: ChatToolsMenu.BuiltIn) {
        self.name = name
        self.change = change
        isOn = tool.on && tool.available
        isUsable = tool.available
        detail = tool.available ? nil : String(localized: "Not available for this model")
    }

    init(webSearch: ChatToolsMenu.BuiltIn) {
        self.init(ToolWords.name("web_search"), .builtIn(.webSearch), webSearch)
    }

    /// Images, which need an image model chosen first.
    init(images: ChatToolsMenu.BuiltIn) {
        self.init(ToolWords.name("roci_image"), .builtIn(.imageGeneration), images)
        guard images.source == nil else { return }
        isUsable = false
        detail = String(localized: "Choose an image model")
        fix = .defaultModels
    }

    init(_ tool: ChatToolsMenu.McpTool) {
        name = tool.name
        change = .mcp(key: tool.key)
        isOn = tool.on
        detail = tool.writes ? ToolWords.writes : nil
    }
}

/// Tools switched together: some of Roci's own, or a connected MCP server's.
private struct ToolGroup {
    let name: String
    let symbol: String
    let tools: [ToolRow]

    init(name: String, symbol: String, tools: [ToolRow]) {
        self.name = name
        self.symbol = symbol
        self.tools = tools
    }

    init(_ family: ToolFamily, tools: [ToolRow]) {
        self.init(name: family.name, symbol: family.symbol, tools: tools)
    }

    var usable: [ToolRow] { tools.filter(\.isUsable) }
    /// On while any of its tools is.
    var isOn: Bool { tools.contains { $0.isUsable && $0.isOn } }

    var state: String {
        ToolWords.state(on: usable.count(where: \.isOn), of: tools.count)
    }

    /// Roci's own, by what they do.
    static func builtIn(_ menu: ChatToolsMenu) -> [ToolGroup] {
        [
            ToolGroup(
                .roci,
                tools: [
                    ToolRow(ToolWords.name("roci_knowledge"), .builtIn(.meetingTools), menu.meetings),
                    ToolRow(ToolWords.name("roci_todo"), .builtIn(.todos), menu.todos),
                    ToolRow(ToolWords.name("roci_memory"), .memory, menu.memory),
                    ToolRow(ToolWords.name("roci_settings"), .builtIn(.settings), menu.settings),
                    ToolRow(ToolWords.name("roci_skill"), .builtIn(.skills), menu.skills),
                ]),
            ToolGroup(
                .create,
                tools: [
                    ToolRow(images: menu.imageGeneration),
                    ToolRow(ToolWords.name("roci_audio"), .builtIn(.audioGeneration), menu.audioGeneration),
                    ToolRow(ToolWords.name("roci_chart"), .builtIn(.resultViews), menu.resultViews),
                    ToolRow(ToolWords.name("roci_artifact"), .builtIn(.artifacts), menu.artifacts),
                ]),
            ToolGroup(
                .apple,
                tools: [
                    ToolRow(ToolWords.name("apple_notes"), .builtIn(.appleNotes), menu.appleNotes),
                    ToolRow(ToolWords.name("apple_calendar"), .builtIn(.appleCalendar), menu.appleCalendar),
                ]),
        ]
    }

    /// The connected MCP servers; the others are set up in Settings.
    static func servers(_ menu: ChatToolsMenu) -> [ToolGroup] {
        menu.servers.filter { $0.status == .connected && !$0.tools.isEmpty }.map { server in
            ToolGroup(
                name: server.name, symbol: ToolCallTitle.mcpSymbol,
                tools: server.tools.map { ToolRow($0) })
        }
    }
}
