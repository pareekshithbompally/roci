import AppIntents

/// Opens the app's settings.
struct OpenSettingsIntent: AppIntent {
    static let title: LocalizedStringResource = "Open Settings"
    static let description = IntentDescription("Opens the app's settings.")
    static let supportedModes: IntentModes = .foreground

    @Dependency private var session: AppSession

    @MainActor func perform() async throws -> some IntentResult {
        try await session.perform(.settings)
        return .result()
    }
}
