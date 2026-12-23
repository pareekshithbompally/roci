import AppIntents

/// The actions Spotlight and Shortcuts offer without any setup, with the phrases that find them.
struct AppActions: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: StartRecordingIntent(),
            phrases: ["Start recording in \(.applicationName)", "Record a meeting in \(.applicationName)"],
            shortTitle: "Start Recording", systemImageName: "record.circle")
        AppShortcut(
            intent: StopRecordingIntent(), phrases: ["Stop recording in \(.applicationName)"],
            shortTitle: "Stop Recording", systemImageName: "stop.circle")
        AppShortcut(
            intent: AskQuestionIntent(),
            phrases: ["Ask \(.applicationName)", "Ask \(.applicationName) a question"],
            shortTitle: "Ask a Question", systemImageName: "bubble.left.and.text.bubble.right")
        AppShortcut(
            intent: AddTodoIntent(),
            phrases: ["Add a to-do in \(.applicationName)", "Add a to-do to \(.applicationName)"],
            shortTitle: "Add To-Do", systemImageName: "checklist")
        AppShortcut(
            intent: OpenSettingsIntent(), phrases: ["Open \(.applicationName) settings"],
            shortTitle: "Open Settings", systemImageName: "gearshape")
    }
}
