/// The keys of the app's settings, as the database stores them (ADR 0015: their JSON keeps its shape).
public enum SettingKey: String, Sendable, Hashable, CaseIterable {
    case onboarding
    case transcriptionProvider
    case transcriptionModel
    case showModelAvatars
    case modelIdleMinutes
    case modelDirectory
    case onDeviceEngine
    case hideToolCalls
    case haptics
    case liveTranscription
    case chatModel
    case chatTitles
    case followUps
    case analyzeModel
    case imageProvider
    case imageModel
    case defaultAudioSource
    case autoTranscribe
    case jobProcessing
    case chatTools
    case notifications
    case storageRetention
    case readAloudEngine
    case readAloudVoice
    case personalization
    case calendarIntegration
    case remindersIntegration
    case appleNotesIntegration
    case spotlightIntegration
    case hexIntegration
    case appleIntelligenceIntegration
}
