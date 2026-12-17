import Foundation

/// The Tools menu for a chat's next reply, as Rust decides it.
public struct ChatToolsMenu: Sendable, Hashable {
    /// A built-in tool, or the meeting tools as one group.
    public struct BuiltIn: Sendable, Hashable {
        public var on: Bool
        /// The chat's model can use it now.
        public var available: Bool
        /// What runs it: the web search's provider, the image model.
        public var source: String?
        public var toolCount: Int
        public var tokens: Int

        public init(on: Bool, available: Bool, source: String? = nil, toolCount: Int = 1, tokens: Int = 0) {
            self.on = on
            self.available = available
            self.source = source
            self.toolCount = toolCount
            self.tokens = tokens
        }
    }

    /// One MCP tool's switch.
    public struct McpTool: Sendable, Hashable, Identifiable {
        /// The key it is switched by (`DefaultModelsChange.setMcpTools`).
        public var key: String
        public var name: String
        public var description: String?
        public var writes: Bool
        public var on: Bool
        public var tokens: Int
        public var id: String { key }

        public init(
            key: String, name: String, description: String? = nil, writes: Bool = false, on: Bool, tokens: Int = 0
        ) {
            self.key = key
            self.name = name
            self.description = description
            self.writes = writes
            self.on = on
            self.tokens = tokens
        }
    }

    /// An MCP server and its tools.
    public struct Server: Sendable, Hashable, Identifiable {
        public var name: String
        public var status: McpServerStatus
        public var icon: String?
        public var iconDark: String?
        public var tools: [McpTool]
        public var id: String { name }

        public init(
            name: String, status: McpServerStatus, icon: String? = nil, iconDark: String? = nil, tools: [McpTool]
        ) {
            self.name = name
            self.status = status
            self.icon = icon
            self.iconDark = iconDark
            self.tools = tools
        }
    }

    /// The model the reply runs on; nil when no model is set up.
    public var model: String?
    public var takesTools: Bool
    public var webSearch: BuiltIn
    public var imageGeneration: BuiltIn
    public var audioGeneration: BuiltIn
    public var resultViews: BuiltIn
    public var meetings: BuiltIn
    public var todos: BuiltIn
    /// Its switch is Personalization's Memory.
    public var memory: BuiltIn
    public var settings: BuiltIn
    public var appleNotes: BuiltIn
    public var appleCalendar: BuiltIn
    public var servers: [Server]
    public var askBeforeRunning: Bool
    public var toolsOn: Int
    public var tokensEachMessage: Int

    public init(
        model: String?, takesTools: Bool, webSearch: BuiltIn, imageGeneration: BuiltIn, audioGeneration: BuiltIn,
        resultViews: BuiltIn, meetings: BuiltIn, todos: BuiltIn, memory: BuiltIn, settings: BuiltIn,
        appleNotes: BuiltIn, appleCalendar: BuiltIn, servers: [Server], askBeforeRunning: Bool, toolsOn: Int,
        tokensEachMessage: Int
    ) {
        self.model = model
        self.takesTools = takesTools
        self.webSearch = webSearch
        self.imageGeneration = imageGeneration
        self.audioGeneration = audioGeneration
        self.resultViews = resultViews
        self.meetings = meetings
        self.todos = todos
        self.memory = memory
        self.settings = settings
        self.appleNotes = appleNotes
        self.appleCalendar = appleCalendar
        self.servers = servers
        self.askBeforeRunning = askBeforeRunning
        self.toolsOn = toolsOn
        self.tokensEachMessage = tokensEachMessage
    }
}
