import AppIntents
import Client

/// Stops the meeting being recorded, leaving the window where it is.
struct StopRecordingIntent: AppIntent {
    static let title: LocalizedStringResource = "Stop Recording"
    static let description = IntentDescription("Stops the meeting being recorded and saves it.")
    static let supportedModes: IntentModes = .background

    @Dependency private var session: AppSession

    @MainActor func perform() async throws -> some IntentResult & ProvidesDialog {
        let shell = try await session.readyShell()
        guard shell.isRecording else { return .result(dialog: "Nothing is being recorded.") }
        try await session.perform(.stop)
        if shell.isRecording {
            throw shell.notice ?? ClientError(code: .internal, detail: "the recording didn't stop")
        }
        return .result(dialog: "Recording stopped.")
    }
}
