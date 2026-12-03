import Foundation

/// What `MockClient` holds: an in-memory backend that tests and previews read and change.
public struct MockState: Sendable {
    public var capabilities = Capabilities(
        appleOnDeviceModel: true, appleSpeech: true, documentReader: true, calendar: true, notifications: true,
        callDetection: true, llamaServer: true, localEmbeddingModel: true, systemAudio: true, mcp: true)
    public var meetings: [String: MeetingDetail] = [:]
    public var chats: [String: Chat] = [:]
    public var todos: [String: TodoItem] = [:]
    public var notes: [String: (meetingId: String, note: Note)] = [:]
    public var memories: [String: Memory] = [:]
    public var memoryEntities: [MemoryEntity] = []
    public var knowledgeGraph = KnowledgeGraph(nodes: [], edges: [])
    public var entities: [String: EntityDetail] = [:]
    public var dictations: [String: Dictation] = [:]
    public var assets: [String: Asset] = [:]
    public var settings: [String: String] = [:]
    public var providers: [String: Provider] = [:]
    public var apiKeys: [String: String] = [:]
    public var localModels: [LocalModel] = []
    public var modelChoices: [ModelJob: ModelChoices] = [:]
    public var speechModels: [SpeechModelOption] = []
    public var mcpConfig = #"{"mcpServers":{}}"#
    public var mcpServers: [McpServer] = []
    public var mcpTools: [McpTool] = []
    public var codingAgents: [CodingAgent] = []
    public var calendarEvents: [CalendarEvent] = []
    public var recorder: RecorderState = .idle
    public var permissions: [PermissionKind: PermissionState] = [.microphone: .ready, .systemAudio: .ready]
    public var notificationStatus: NotificationStatus = .authorized
    public var liveDraft = LiveDraft(meetingId: nil, entries: [], live: false, reason: "", partial: [])
    /// The events of the next chat reply, before its `finished`; nil echoes the prompt.
    public var chatScript: [ChatEvent]?
    /// Methods that throw once, by name (`"streamChat"`), on their next call.
    public var failures: [String: ClientError] = [:]
    /// Every method called, by name, in order.
    public var calls: [String] = []

    public init() {}
}
