import AppIntents

/// Starts recording a meeting; one already being recorded goes on.
struct StartRecordingIntent: AppIntent {
    static let title: LocalizedStringResource = "Start Recording"
    static let description = IntentDescription("Records a meeting.")
    // macOS may ask for a permission, so the app is in front.
    static let supportedModes: IntentModes = .foreground

    @Dependency private var session: AppSession

    @MainActor func perform() async throws -> some IntentResult {
        try await session.perform(.record)
        return .result()
    }
}
