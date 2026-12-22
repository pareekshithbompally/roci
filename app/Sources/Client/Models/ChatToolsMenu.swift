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

        public init(on: Bool, available: Bool, source: String? = nil) {
            self.on = on
            self.available = available
            self.source = source
        }
    }

    /// One MCP tool's switch.
    public struct McpTool: Sendable, Hashable, Identifiable {
        /// The key it is switched by (`DefaultModelsChange.setMcpTools`).
        public var key: String
        public var name: String
        public var writes: Bool
        public var on: Bool
        public var id: String { key }

        public init(key: String, name: String, writes: Bool = false, on: Bool) {
            self.key = key
            self.name = name
            self.writes = writes
            self.on = on
        }
    }

    /// An MCP server and its tools.
    public struct Server: Sendable, Hashable, Identifiable {
        public var name: String
        public var status: McpServerStatus
        public var tools: [McpTool]
        public var id: String { name }

        public init(name: String, status: McpServerStatus, tools: [McpTool]) {
            self.name = name
            self.status = status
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
    public var artifacts: BuiltIn
    public var meetings: BuiltIn
    public var todos: BuiltIn
    /// Its switch is Personalization's Memory.
    public var memory: BuiltIn
    public var settings: BuiltIn
    public var skills: BuiltIn
    public var appleNotes: BuiltIn
    public var appleCalendar: BuiltIn
    public var servers: [Server]
    public var askBeforeRunning: Bool
    public var tokensEachMessage: Int

    public init(
        model: String?, takesTools: Bool, webSearch: BuiltIn, imageGeneration: BuiltIn, audioGeneration: BuiltIn,
        resultViews: BuiltIn, artifacts: BuiltIn, meetings: BuiltIn, todos: BuiltIn, memory: BuiltIn,
        settings: BuiltIn, skills: BuiltIn, appleNotes: BuiltIn, appleCalendar: BuiltIn, servers: [Server],
        askBeforeRunning: Bool, tokensEachMessage: Int
    ) {
        self.model = model
        self.takesTools = takesTools
        self.webSearch = webSearch
        self.imageGeneration = imageGeneration
        self.audioGeneration = audioGeneration
        self.resultViews = resultViews
        self.artifacts = artifacts
        self.meetings = meetings
        self.todos = todos
        self.memory = memory
        self.settings = settings
        self.skills = skills
        self.appleNotes = appleNotes
        self.appleCalendar = appleCalendar
        self.servers = servers
        self.askBeforeRunning = askBeforeRunning
        self.tokensEachMessage = tokensEachMessage
    }
}
