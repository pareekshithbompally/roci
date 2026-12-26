import AppIntents

/// What the Action Button, Siri and Shortcuts offer without any setting up.
struct DictationShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: DictateIntent(),
            phrases: ["Dictate with \(.applicationName)", "Start \(.applicationName) dictation"],
            shortTitle: "Dictate", systemImageName: "mic")
    }
}
