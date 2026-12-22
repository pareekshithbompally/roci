/// A setting, as `AppEvent.settingChanged` names it: re-read its area. (Rust owns the stored names.)
public enum SettingKey: Sendable, Hashable {
    case chatModel
    case analyzeModel
    case transcriptionProvider
    case transcriptionModel
    case imageProvider
    case imageModel
    case readAloudEngine
    case readAloudVoice
    case readAloudWordTimings
    case chatTitles
    case followUps
    case refineSearch
    case chatTools
    case hideToolCalls
    case showModelAvatars
    case defaultAudioSource
    case liveTranscription
    case autoTranscribe
    case jobProcessing
    case modelIdleMinutes
    case onDeviceEngine
    case modelDirectory
    case appleIntelligenceIntegration
    case calendarIntegration
    case remindersIntegration
    case appleNotesIntegration
    case spotlightIntegration
    case hexIntegration
    case notifications
    case personalization
    case storageRetention
    case onboarding
    case haptics
    case silenceCheckMinutes
    case routines
}
