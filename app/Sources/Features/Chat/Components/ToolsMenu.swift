import Client
import SwiftUI
import UI

/// The + menu's Tools submenu: every tool set in one list, built-in or MCP alike, on first, then off, then unusable.
struct ToolsMenu: View {
    let composer: ComposerViewModel
    let openSettings: (SettingsPane) -> Void

    var body: some View {
        Menu {
            if let menu = composer.tools { items(menu) }
        } label: {
            MenuOption(
                String(localized: "Tools"), detail: summary, systemImage: "wrench.and.screwdriver")
        }
        .accessibilityValue(summary ?? "")
    }

    /// "N of M on", counting tool sets as the list shows them.
    private var summary: String? {
        guard let menu = composer.tools else { return nil }
        let sets = sets(menu)
        return String(localized: "\(sets.count { $0.isOn }) of \(sets.count) on")
    }

    @ViewBuilder private func items(_ menu: ChatToolsMenu) -> some View {
        if !menu.takesTools {
            MenuOption(
                String(localized: "\(menu.model ?? String(localized: "This model")) can’t use tools"),
                detail: String(localized: "Pick a model with tool calling"), systemImage: "info.circle")
            Divider()
        }
        ForEach(sets(menu).sorted { $0.rank < $1.rank }) { row($0) }
        if menu.takesTools && menu.servers.isEmpty {
            link(
                String(localized: "Add MCP Server…"), ToolCallTitle.mcpSymbol,
                detail: String(localized: "Files, browsers, APIs"), pane: .mcp)
        }
        Text("What these find is sent to the chat’s model.")
        Divider()
        Toggle(isOn: binding(menu.askBeforeRunning) { await composer.setAskBeforeRunning($0) }) {
            MenuOption(String(localized: "Ask Before Running MCP Tools"), systemImage: "hand.raised")
        }
        link(String(localized: "Manage Tools…"), "gearshape", detail: nil, pane: .mcp)
    }

    /// Every tool set the chat could use, one shape whatever its source.
    private func sets(_ menu: ChatToolsMenu) -> [ToolSet] {
        var sets = [
            ToolSet(
                id: "web", name: String(localized: "Web Search"), symbol: "globe", kind: .builtIn(.webSearch),
                tool: menu.webSearch)
        ]
        guard menu.takesTools else { return sets }
        sets += [
            ToolSet(
                id: "image", name: String(localized: "Image Generation"), symbol: "photo",
                kind: .builtIn(.imageGeneration),
                tool: menu.imageGeneration,
                unusable: menu.imageGeneration.source == nil ? String(localized: "Choose an image model") : nil,
                fix: .defaultModels),
            ToolSet(
                id: "audio", name: String(localized: "Audio Generation"), symbol: "waveform",
                kind: .builtIn(.audioGeneration), tool: menu.audioGeneration),
            ToolSet(
                id: "views", name: String(localized: "Charts & Tables"), symbol: "chart.bar",
                kind: .builtIn(.resultViews),
                tool: menu.resultViews),
            ToolSet(
                id: "meetings", name: String(localized: "Meetings & Chats"), symbol: SessionSymbol.meeting,
                kind: .builtIn(.meetingTools), tool: menu.meetings),
            ToolSet(
                id: "notes", name: String(localized: "Apple Notes"), symbol: AppleApp.notes.symbol,
                kind: .builtIn(.appleNotes), tool: menu.appleNotes),
            ToolSet(
                id: "calendar", name: String(localized: "Apple Calendar"), symbol: AppleApp.calendar.symbol,
                kind: .builtIn(.appleCalendar), tool: menu.appleCalendar),
        ]
        sets += menu.servers.map { server in
            ToolSet(
                id: "mcp:" + server.name, name: server.name, symbol: ToolCallTitle.mcpSymbol, kind: .server(server),
                on: server.tools.count { $0.on }, of: server.tools.count,
                unusable: server.status == .connected ? nil : McpWords.status(server.status), fix: .mcp)
        }
        return sets
    }

    /// One row: a switch, a submenu of switches tool by tool, or a link to its fix when it can't be used.
    @ViewBuilder private func row(_ set: ToolSet) -> some View {
        if let reason = set.unusable {
            if let pane = set.fix {
                link(set.name, set.symbol, detail: reason, pane: pane)
            } else {
                MenuOption(set.name, detail: reason, systemImage: set.symbol).disabled(true)
            }
        } else {
            switch set.kind {
            case .builtIn(let kind):
                Toggle(isOn: binding(set.isOn) { await composer.set(kind, on: $0) }) {
                    MenuOption(set.name, detail: set.count, systemImage: set.symbol)
                }
            case .server(let server):
                Menu {
                    Toggle(
                        isOn: binding(set.on == set.of) { await composer.setMcpTools(server.tools.map(\.key), on: $0) }
                    ) {
                        MenuOption(
                            String(localized: "All Tools"),
                            detail: String(
                                localized: "≈\(server.tools.reduce(0) { $0 + $1.tokens }) tokens each message"))
                    }
                    Divider()
                    ForEach(server.tools) { tool in
                        Toggle(isOn: binding(tool.on) { await composer.setMcpTools([tool.key], on: $0) }) {
                            MenuOption(tool.name, detail: tool.writes ? String(localized: "Writes") : nil)
                        }
                    }
                } label: {
                    MenuOption(set.name, detail: set.count, systemImage: set.symbol)
                }
            }
        }
    }

    /// A row that opens a Settings pane.
    private func link(_ title: String, _ symbol: String, detail: String?, pane: SettingsPane) -> some View {
        Button {
            openSettings(pane)
        } label: {
            MenuOption(title, detail: detail, systemImage: symbol)
        }
    }

    /// A switch that writes through the menu's model; the menu re-reads Rust's state after each write.
    private func binding(_ value: Bool, set: @escaping (Bool) async -> Void) -> Binding<Bool> {
        Binding(get: { value }, set: { on in Task { await set(on) } })
    }
}

/// One row of the Tools list: a built-in set or an MCP server, with how many of its tools are on.
private struct ToolSet: Identifiable {
    enum Kind {
        case builtIn(ChatTool)
        case server(ChatToolsMenu.Server)
    }

    let id: String
    let name: String
    let symbol: String
    let kind: Kind
    let on: Int
    let of: Int
    /// Why it can't be used now; nil when it can.
    let unusable: String?
    /// The Settings pane that fixes it.
    let fix: SettingsPane?

    init(
        id: String, name: String, symbol: String, kind: Kind, tool: ChatToolsMenu.BuiltIn, unusable: String? = nil,
        fix: SettingsPane? = nil
    ) {
        self.init(
            id: id, name: name, symbol: symbol, kind: kind, on: tool.on ? tool.toolCount : 0, of: tool.toolCount,
            unusable: unusable ?? (tool.available ? nil : String(localized: "Not available for this model")), fix: fix)
    }

    init(
        id: String, name: String, symbol: String, kind: Kind, on: Int, of: Int, unusable: String?, fix: SettingsPane?
    ) {
        self.id = id
        self.name = name
        self.symbol = symbol
        self.kind = kind
        self.on = on
        self.of = of
        self.unusable = unusable
        self.fix = fix
    }

    var isOn: Bool { unusable == nil && on > 0 }

    /// On first, then off, then those that can't be used.
    var rank: Int { unusable != nil ? 2 : isOn ? 0 : 1 }

    /// "N tools", or "N of M tools" while only some are on.
    var count: String {
        if on > 0 && on < of { return String(localized: "\(on) of \(of) tools") }
        return of == 1 ? String(localized: "1 tool") : String(localized: "\(of) tools")
    }
}
