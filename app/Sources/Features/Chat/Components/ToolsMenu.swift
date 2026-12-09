import Client
import SwiftUI
import UI

/// The composer's Tools menu (the old app's): the built-in tools, each MCP server's tools, whether MCP tools ask first.
struct ToolsMenu: View {
    let composer: ComposerViewModel
    let openSettings: (SettingsPane) -> Void

    /// An MCP server's tile, as its tool calls show it.
    private static let serverSymbol = ToolCallTitle.mcpSymbol

    @Environment(\.widthClass) private var widthClass

    var body: some View {
        Menu {
            if let menu = composer.tools { items(menu) }
        } label: {
            if widthClass == .compact {
                Label(String(localized: "Tools"), systemImage: "slider.horizontal.3").labelStyle(.iconOnly)
            } else {
                Label(String(localized: "Tools"), systemImage: "slider.horizontal.3")
            }
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .help(String(localized: "Tools"))
        .accessibilityValue(composer.tools.map { String(localized: "\($0.toolsOn) on") } ?? "")
    }

    @ViewBuilder private func items(_ menu: ChatToolsMenu) -> some View {
        if !menu.takesTools {
            MenuOption(
                String(localized: "\(menu.model ?? String(localized: "This model")) can’t use tools"),
                detail: String(localized: "Pick a model with tool calling"), image: SymbolTile.menuImage("info.circle"))
        }
        Section(String(localized: "Built-in")) {
            toggle(
                String(localized: "Web Search"), "globe", menu.webSearch, .webSearch,
                detail: menu.webSearch.source.map { String(localized: "via \($0)") }
                    ?? String(localized: "Not available for this model"))
            if menu.takesTools {
                if let model = menu.imageGeneration.source {
                    toggle(
                        String(localized: "Image Generation"), "photo", menu.imageGeneration, .imageGeneration,
                        detail: String(localized: "via \(model)"))
                } else {
                    link(
                        String(localized: "Choose an Image Model…"), "photo",
                        detail: String(localized: "Image Generation"), pane: .defaultModels)
                }
                toggle(
                    String(localized: "Charts & Tables"), "chart.bar", menu.resultViews, .resultViews,
                    detail: String(localized: "Figures drawn in the chat"))
                toggle(
                    String(localized: "Meetings & Chats"), SessionSymbol.meeting, menu.meetings, .meetingTools,
                    detail: String(localized: "\(menu.meetings.toolCount) tools"))
            }
        }
        if menu.takesTools {
            Section(String(localized: "MCP Servers")) {
                if menu.servers.isEmpty {
                    link(
                        String(localized: "Add MCP Server…"), Self.serverSymbol,
                        detail: String(localized: "Files, browsers, APIs"), pane: .mcp)
                }
                ForEach(menu.servers) { server($0) }
            }
        }
        Divider()
        Toggle(isOn: binding(menu.askBeforeRunning) { await composer.setAskBeforeRunning($0) }) {
            MenuOption(String(localized: "Ask Before Running MCP Tools"), image: SymbolTile.menuImage("hand.raised"))
        }
        link(String(localized: "Manage MCP Servers…"), "gearshape", detail: nil, pane: .mcp)
    }

    private func toggle(
        _ title: String, _ symbol: String, _ tool: ChatToolsMenu.BuiltIn, _ kind: ChatTool, detail: String
    ) -> some View {
        Toggle(isOn: binding(tool.on) { await composer.set(kind, on: $0) }) {
            MenuOption(title, detail: detail, image: SymbolTile.menuImage(symbol))
        }
        .disabled(!tool.available)
    }

    /// A row that opens a Settings pane.
    private func link(_ title: String, _ symbol: String, detail: String?, pane: SettingsPane) -> some View {
        Button {
            openSettings(pane)
        } label: {
            MenuOption(title, detail: detail, image: SymbolTile.menuImage(symbol))
        }
    }

    /// A connected server opens its tools; one that isn't says why and opens Settings › MCP.
    @ViewBuilder private func server(_ server: ChatToolsMenu.Server) -> some View {
        let on = server.tools.count { $0.on }
        if server.status == .connected {
            Menu {
                Toggle(
                    isOn: binding(on == server.tools.count) {
                        await composer.setMcpTools(server.tools.map(\.key), on: $0)
                    }
                ) {
                    MenuOption(
                        String(localized: "All Tools"),
                        detail: String(localized: "≈\(server.tools.reduce(0) { $0 + $1.tokens }) tokens each message"))
                }
                Divider()
                ForEach(server.tools) { tool in
                    Toggle(isOn: binding(tool.on) { await composer.setMcpTools([tool.key], on: $0) }) {
                        MenuOption(tool.name, detail: tool.writes ? String(localized: "Writes") : nil)
                    }
                }
            } label: {
                MenuOption(
                    server.name, detail: String(localized: "\(on) of \(server.tools.count) on"),
                    image: SymbolTile.menuImage(Self.serverSymbol))
            }
        } else {
            link(server.name, Self.serverSymbol, detail: McpWords.status(server.status), pane: .mcp)
        }
    }

    /// A switch that writes through the menu's model; the menu re-reads Rust's state after each write.
    private func binding(_ value: Bool, set: @escaping (Bool) async -> Void) -> Binding<Bool> {
        Binding(get: { value }, set: { on in Task { await set(on) } })
    }
}
