import Bindings
import Client
import Foundation

extension ChatToolsMenu {
    init(_ value: Bindings.ChatToolsMenu) {
        self.init(
            model: value.model, takesTools: value.takesTools, webSearch: BuiltIn(value.webSearch),
            imageGeneration: BuiltIn(value.imageGeneration), audioGeneration: BuiltIn(value.audioGeneration),
            resultViews: BuiltIn(value.resultViews), artifacts: BuiltIn(value.artifacts),
            meetings: BuiltIn(value.meetings), todos: BuiltIn(value.todos), memory: BuiltIn(value.memory),
            settings: BuiltIn(value.settings), skills: BuiltIn(value.skills), appleNotes: BuiltIn(value.appleNotes),
            appleCalendar: BuiltIn(value.appleCalendar), servers: value.servers.map(Server.init),
            askBeforeRunning: value.askBeforeRunning,
            tokensEachMessage: Int(value.tokensEachMessage))
    }
}

extension ChatToolsMenu.BuiltIn {
    init(_ value: Bindings.BuiltInTool) {
        self.init(
            on: value.on, available: value.available, source: value.source)
    }
}

extension ChatToolsMenu.Server {
    init(_ value: Bindings.McpServerTools) {
        self.init(
            name: value.name, status: McpServerStatus(value.status),
            tools: value.tools.map {
                ChatToolsMenu.McpTool(
                    key: $0.key, name: $0.name, writes: $0.writes, on: $0.on)
            })
    }
}
