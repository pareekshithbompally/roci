import Bindings
import Client

extension SettingKey {
    init(_ value: Bindings.SettingKey) {
        self =
            switch value {
            case .chatModel: .chatModel
            case .analyzeModel: .analyzeModel
            case .transcriptionProvider: .transcriptionProvider
            case .transcriptionModel: .transcriptionModel
            case .imageProvider: .imageProvider
            case .imageModel: .imageModel
            case .readAloudEngine: .readAloudEngine
            case .readAloudVoice: .readAloudVoice
            case .readAloudWordTimings: .readAloudWordTimings
            case .chatTitles: .chatTitles
            case .followUps: .followUps
            case .refineSearch: .refineSearch
            case .chatTools: .chatTools
            case .hideToolCalls: .hideToolCalls
            case .showModelAvatars: .showModelAvatars
            case .defaultAudioSource: .defaultAudioSource
            case .liveTranscription: .liveTranscription
            case .autoTranscribe: .autoTranscribe
            case .jobProcessing: .jobProcessing
            case .modelIdleMinutes: .modelIdleMinutes
            case .onDeviceEngine: .onDeviceEngine
            case .modelDirectory: .modelDirectory
            case .appleIntelligenceIntegration: .appleIntelligenceIntegration
            case .calendarIntegration: .calendarIntegration
            case .remindersIntegration: .remindersIntegration
            case .appleNotesIntegration: .appleNotesIntegration
            case .spotlightIntegration: .spotlightIntegration
            case .hexIntegration: .hexIntegration
            case .notifications: .notifications
            case .personalization: .personalization
            case .storageRetention: .storageRetention
            case .onboarding: .onboarding
            case .haptics: .haptics
            case .silenceCheckMinutes: .silenceCheckMinutes
            case .routines: .routines
            case .pdfMarkup: .pdfMarkup
            case .pairing: .pairing
            case .micSessionMinutes: .micSessionMinutes
            case .hideStartCards: .hideStartCards
            }
    }
}
