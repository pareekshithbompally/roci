import Bindings
import Foundation

extension ChatToolsMenu {
    init(_ value: Bindings.ChatToolsMenu) {
        self.init(
            model: value.model, takesTools: value.takesTools, webSearch: BuiltIn(value.webSearch),
            imageGeneration: BuiltIn(value.imageGeneration), audioGeneration: BuiltIn(value.audioGeneration),
            resultViews: BuiltIn(value.resultViews),
            meetings: BuiltIn(value.meetings), todos: BuiltIn(value.todos), memory: BuiltIn(value.memory),
            settings: BuiltIn(value.settings), appleNotes: BuiltIn(value.appleNotes),
            appleCalendar: BuiltIn(value.appleCalendar), servers: value.servers.map(Server.init),
            askBeforeRunning: value.askBeforeRunning, toolsOn: Int(value.toolsOn),
            tokensEachMessage: Int(value.tokensEachMessage))
    }
}

extension ChatToolsMenu.BuiltIn {
    init(_ value: Bindings.BuiltInTool) {
        self.init(
            on: value.on, available: value.available, source: value.source, toolCount: Int(value.toolCount),
            tokens: Int(value.tokens))
    }
}

extension ChatToolsMenu.Server {
    init(_ value: Bindings.McpServerTools) {
        self.init(
            name: value.name, status: McpServerStatus(value.status), icon: value.icon, iconDark: value.iconDark,
            tools: value.tools.map {
                ChatToolsMenu.McpTool(
                    key: $0.key, name: $0.name, description: $0.description, writes: $0.writes, on: $0.on,
                    tokens: Int($0.tokens))
            })
    }
}
