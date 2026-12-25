import Foundation

public struct Capabilities: Sendable, Hashable {
    public var appleOnDeviceModel: Bool
    public var appleSpeech: Bool
    /// Voice conversations: sound both ways, with Roci taken out of the microphone.
    public var voiceConversation: Bool
    public var documentReader: Bool
    public var calendar: Bool
    public var notifications: Bool
    public var callDetection: Bool
    public var llamaServer: Bool
    public var localEmbeddingModel: Bool
    public var systemAudio: Bool
    public var mcp: Bool

    public init(
        appleOnDeviceModel: Bool,
        appleSpeech: Bool,
        voiceConversation: Bool,
        documentReader: Bool,
        calendar: Bool,
        notifications: Bool,
        callDetection: Bool,
        llamaServer: Bool,
        localEmbeddingModel: Bool,
        systemAudio: Bool,
        mcp: Bool
    ) {
        self.appleOnDeviceModel = appleOnDeviceModel
        self.appleSpeech = appleSpeech
        self.voiceConversation = voiceConversation
        self.documentReader = documentReader
        self.calendar = calendar
        self.notifications = notifications
        self.callDetection = callDetection
        self.llamaServer = llamaServer
        self.localEmbeddingModel = localEmbeddingModel
        self.systemAudio = systemAudio
        self.mcp = mcp
    }
}
