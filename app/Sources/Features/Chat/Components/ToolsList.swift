import Client
import SwiftUI
import UI

/// The composer's Tools, in a popover from +: each group of tools the next reply may use opens its switches beside it.
struct ToolsList: View {
    let composer: ComposerViewModel
    let openSettings: (SettingsPane) -> Void
    /// The group whose switches show, one at a time.
    @State private var openGroup: ToolGroup.ID?

    var body: some View {
        if let menu = composer.tools { rows(menu) }
    }

    @ViewBuilder private func rows(_ menu: ChatToolsMenu) -> some View {
        row(ToolRow(webSearch: menu.webSearch), systemImage: "globe")
        if menu.takesTools {
            ForEach(ToolGroup.builtIn(menu)) { group($0) }
            let servers = ToolGroup.servers(menu)
            if !servers.isEmpty {
                SidebarSectionLabel(String(localized: "MCP Servers"))
                ForEach(servers) { group($0) }
            }
        } else {
            Row(
                String(localized: "\(menu.model ?? String(localized: "This model")) can’t use tools"),
                detail: HighlightedText(text: String(localized: "Pick a model with tool calling")),
                systemImage: "info.circle", hovers: false
            ) { EmptyView() }
        }
        Divider().padding(.vertical, Spacing.xSmall)
        SwitchRow(
            String(localized: "Ask Before Running MCP Tools"), systemImage: "hand.raised",
            isOn: .saving(menu.askBeforeRunning) { await composer.set([.askBeforeRunning], on: $0) })
        link(
            menu.servers.isEmpty ? String(localized: "Add MCP Server…") : String(localized: "Manage MCP Servers…"),
            systemImage: "gearshape", pane: .mcp)
    }

    private func group(_ group: ToolGroup) -> some View {
        SubmenuRow(group.name, detail: group.state, systemImage: group.symbol, isOpen: isOpen(group.id)) {
            SwitchRow(
                String(localized: "All Tools"),
                isOn: .saving(group.isOn) { await composer.set(group.usable.map(\.change), on: $0) }
            )
            .disabled(group.usable.isEmpty)
            Divider().padding(.vertical, Spacing.xSmall)
            ForEach(group.tools) { row($0) }
        }
    }

    /// Closing a group that another has already replaced changes nothing.
    private func isOpen(_ id: ToolGroup.ID) -> Binding<Bool> {
        Binding(
            get: { openGroup == id },
            set: { if $0 { openGroup = id } else if openGroup == id { openGroup = nil } })
    }

    /// One tool's switch; one that needs setting up opens the Settings pane that does it.
    @ViewBuilder private func row(_ tool: ToolRow, systemImage: String? = nil) -> some View {
        if let fix = tool.fix {
            link(tool.name, detail: tool.detail, systemImage: systemImage, pane: fix)
        } else {
            SwitchRow(
                tool.name, detail: tool.detail, systemImage: systemImage,
                isOn: .saving(tool.isOn) { await composer.set([tool.change], on: $0) }
            )
            .disabled(!tool.isUsable)
        }
    }

    private func link(_ title: String, detail: String? = nil, systemImage: String?, pane: SettingsPane) -> some View {
        Button {
            openSettings(pane)
        } label: {
            Row(
                title, detail: detail.map { HighlightedText(text: $0) }, systemImage: systemImage
            ) { EmptyView() }
        }
        .buttonStyle(.plain)
    }
}

/// One tool in Tools.
private struct ToolRow: Identifiable {
    let name: String
    let change: ToolSwitch
    let isOn: Bool
    var isUsable = true
    /// Why it can't be used, or that it writes.
    var detail: String?
    /// The Settings pane that sets it up, while it needs that.
    var fix: SettingsPane?
    var id: ToolSwitch { change }

    init(_ name: String, _ change: ToolSwitch, _ tool: ChatToolsMenu.BuiltIn) {
        self.name = name
        self.change = change
        isOn = tool.on && tool.available
        isUsable = tool.available
        detail = tool.available ? nil : String(localized: "Not available for this model")
    }

    init(webSearch: ChatToolsMenu.BuiltIn) {
        self.init(String(localized: "Web Search"), .builtIn(.webSearch), webSearch)
    }

    /// Images, which need an image model chosen first.
    init(images: ChatToolsMenu.BuiltIn) {
        self.init(String(localized: "Images"), .builtIn(.imageGeneration), images)
        guard images.source == nil else { return }
        isUsable = false
        detail = String(localized: "Choose an image model")
        fix = .defaultModels
    }

    init(_ tool: ChatToolsMenu.McpTool) {
        name = tool.name
        change = .mcp(key: tool.key)
        isOn = tool.on
        detail = tool.writes ? String(localized: "Writes") : nil
    }
}

/// Tools switched together: some of Roci's own, or a connected MCP server's.
private struct ToolGroup: Identifiable {
    let id: String
    let name: String
    let symbol: String
    let tools: [ToolRow]

    var usable: [ToolRow] { tools.filter(\.isUsable) }
    /// On while any of its tools is.
    var isOn: Bool { tools.contains { $0.isUsable && $0.isOn } }

    var state: String {
        let on = usable.count(where: \.isOn)
        return on == 0 ? String(localized: "Off") : String(localized: "\(on) of \(tools.count) on")
    }

    /// Roci's own, by what they do.
    static func builtIn(_ menu: ChatToolsMenu) -> [ToolGroup] {
        [
            ToolGroup(
                id: "roci", name: "Roci", symbol: "square.grid.2x2",
                tools: [
                    ToolRow(String(localized: "Meetings & Chats"), .builtIn(.meetingTools), menu.meetings),
                    ToolRow(String(localized: "To-dos"), .builtIn(.todos), menu.todos),
                    ToolRow(String(localized: "Memory"), .memory, menu.memory),
                    ToolRow(String(localized: "Settings"), .builtIn(.settings), menu.settings),
                ]),
            ToolGroup(
                id: "create", name: String(localized: "Create"), symbol: "wand.and.stars",
                tools: [
                    ToolRow(images: menu.imageGeneration),
                    ToolRow(String(localized: "Audio"), .builtIn(.audioGeneration), menu.audioGeneration),
                    ToolRow(String(localized: "Charts & Tables"), .builtIn(.resultViews), menu.resultViews),
                ]),
            ToolGroup(
                id: "apple", name: String(localized: "Apple Apps"), symbol: "apple.logo",
                tools: [
                    ToolRow(String(localized: "Notes"), .builtIn(.appleNotes), menu.appleNotes),
                    ToolRow(String(localized: "Calendar"), .builtIn(.appleCalendar), menu.appleCalendar),
                ]),
        ]
    }

    /// The connected MCP servers; the others are set up in Settings.
    static func servers(_ menu: ChatToolsMenu) -> [ToolGroup] {
        menu.servers.filter { $0.status == .connected && !$0.tools.isEmpty }.map { server in
            ToolGroup(
                id: "mcp:" + server.name, name: server.name, symbol: ToolCallTitle.mcpSymbol,
                tools: server.tools.map { ToolRow($0) })
        }
    }
}
