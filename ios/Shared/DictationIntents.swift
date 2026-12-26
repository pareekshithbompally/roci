import AppIntents

/// What iOS's own buttons ask of the app, which says how at launch.
@MainActor
final class DictationActions {
    private let onToggle: () async throws -> String
    private let onCloseMicrophone: () -> Void

    init(onToggle: @escaping () async throws -> String, onCloseMicrophone: @escaping () -> Void) {
        self.onToggle = onToggle
        self.onCloseMicrophone = onCloseMicrophone
    }

    func toggle() async throws -> String { try await onToggle() }
    func closeMicrophone() { onCloseMicrophone() }
}

/// Starts a dictation without opening the app, or ends the one running: its words are copied and returned.
struct DictateIntent: AudioRecordingIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "Dictate"
    static let description = IntentDescription("Run once to start, and again to stop. Your words are copied.")
    @Dependency private var actions: DictationActions

    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        .result(value: try await actions.toggle())
    }
}

/// Closes the microphone the keyboard keeps open.
struct CloseMicrophoneIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "Turn Off Microphone"
    static let isDiscoverable = false
    @Dependency private var actions: DictationActions

    func perform() async throws -> some IntentResult {
        await actions.closeMicrophone()
        return .result()
    }
}
