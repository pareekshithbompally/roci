import Foundation

/// Every word the first-run setup shows.
enum OnboardingCopy {
    static let later = String(localized: "Set Up Later")
    static let back = String(localized: "Back")
    static let `continue` = String(localized: "Continue")
    static let setUpModels = String(localized: "Set Up Models…")

    static func welcomeTitle(_ appName: String) -> String { String(localized: "Welcome to \(appName)") }
    static let welcome = String(
        localized:
            "Record meetings and get their notes, dictate into any app, and chat with your meetings and files. Speech is turned into text on this Mac."
    )

    static let permissionsTitle = String(localized: "Permissions")
    static let required = String(localized: "Needed to record")
    static let optional = String(localized: "Optional")
    static let microphone = String(localized: "Microphone")
    static let microphoneDetail = String(localized: "Your voice in meetings and dictation.")
    static let systemAudio = String(localized: "System Audio")
    static let systemAudioDetail = String(
        localized: "The other people on a call. macOS asks the first time you record.")
    static let calendar = String(localized: "Calendar")
    static let calendarDetail = String(localized: "Upcoming meetings, with a reminder and Record.")
    static let notifications = String(localized: "Notifications")
    static let notificationsDetail = String(localized: "Meeting reminders, and when a recording is ready.")

    static let modelsTitle = String(localized: "Choose Your Models")
    static let models = String(
        localized:
            "Summaries and chat need a model. Pick one or more in Settings › Providers; you can change them anytime.")

    /// Where models come from, as Settings › Providers offers them.
    static let sources: [(title: String, detail: String, symbol: String)] = [
        (
            String(localized: "Apple Intelligence"), String(localized: "Built into macOS, private and free."),
            "apple.intelligence"
        ),
        (String(localized: "On This Mac"), String(localized: "Download models that run offline."), "laptopcomputer"),
        (
            String(localized: "Your Server"), String(localized: "Ollama, LM Studio or any OpenAI-compatible server."),
            "server.rack"
        ),
        (
            String(localized: "Online Provider"),
            String(localized: "OpenAI, Anthropic, Gemini and more, with your key."), "cloud"
        ),
    ]
}
