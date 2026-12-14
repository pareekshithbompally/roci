import Client
import Testing

@testable import Features

@MainActor @Suite struct MenuBarEntryTests {
    // M1: the menu reads as the old tray did: Stop with its clock (paused said), the next meeting's minutes, a task's
    // percent, and the selected speech model checked and not picked again.
    @Test func itemsReadAsTheOldTray() {
        #expect(
            MenuBarEntry.stopRecording(paused: true).title(appName: "Roci", clock: "1:05")
                == "Stop Recording · 1:05 (paused)")
        #expect(MenuBarEntry.nextMeeting(title: "Weekly", minutes: 0).title(appName: "Roci") == "Next: Weekly · now")
        #expect(
            MenuBarEntry.nextMeeting(title: "Weekly", minutes: 12).title(appName: "Roci") == "Next: Weekly · in 12 min")
        let task = ActivityItem(
            id: "model:w", subjectId: "w", kind: .download, status: .active, stage: .downloading, title: "Whisper",
            percent: 42)
        #expect(MenuBarEntry.activity(task).title(appName: "Roci") == "Whisper · 42%")
        let chosen = MenuBarEntry.speechChoice(
            model: ModelRef(provider: "local", model: "p"), name: "Parakeet", selected: true)
        #expect(chosen.isChecked && chosen.isInert)
        #expect(MenuBarEntry.quit.title(appName: "Roci") == "Quit Roci")
    }
}
